//! Turns `tmp_model` data into the Slint structs the pages render. All string
//! formatting goes through `tmp_model::fmt` and all level colors through
//! `tmp_model::palette`, so the Slint port's numbers and colors match the
//! other ports exactly.

use slint::{Brush, Color, SharedString};

use tmp_model::derived::{self, Level, MemoryComposition};
use tmp_model::fmt::{self, gb, ghz, kb};
use tmp_model::groups::{self, Row, Selection, Sort, SortKey};
use tmp_model::{CoreCpu, History, Proc, Series, Snapshot};

use crate::{BatteryData, CoreBar, FlowRow, HeaderStats, KvRow, PerfData, RowData};

fn color_of(rgb: tmp_model::palette::Rgb) -> Color {
    Color::from_rgb_u8(rgb.0, rgb.1, rgb.2)
}

fn brush_rgb(rgb: tmp_model::palette::Rgb) -> Brush {
    Brush::SolidColor(color_of(rgb))
}

fn level_brush(level: Level) -> Brush {
    Brush::SolidColor(color_of(tmp_model::palette::level(level)))
}

/// Column index for a sort key, matching `SortKey::COLUMNS`.
pub fn col_index(key: SortKey) -> i32 {
    SortKey::COLUMNS
        .iter()
        .position(|k| *k == key)
        .unwrap_or(1) as i32
}

/// Build the visible table rows, the parallel selection list (for click →
/// selection mapping), and the group count. Mirrors the gpui-kit port's
/// `DisplayRow` logic.
pub fn build_rows(
    procs: &[Proc],
    filter: &str,
    sort: Sort,
    expanded: &std::collections::HashSet<String>,
) -> (Vec<RowData>, Vec<Selection>, usize) {
    let groups = groups::build_groups(procs, filter, sort);
    let flat = groups::flatten(&groups, |name| expanded.contains(name));
    let mut rows = Vec::with_capacity(flat.len());
    let mut selections = Vec::with_capacity(flat.len());

    for row in &flat {
        match row {
            Row::Group(ix) => {
                let g = &groups[*ix];
                let multi = g.is_multi();
                let count = g.procs.len();
                let label = if count > 1 {
                    format!("{}, {count} processes", g.name)
                } else {
                    g.name.to_string()
                };
                rows.push(RowData {
                    is_group: true,
                    has_expander: multi,
                    expanded: expanded.contains(g.name),
                    group_name: g.name.into(),
                    name_text: g.name.into(),
                    count: count as i32,
                    cpu: format!("{:.1}%", g.cpu).into(),
                    cpu_color: level_brush(derived::TABLE_CPU.level(g.cpu)),
                    mem: fmt::mb(g.mem).into(),
                    gpu: pct_blank(g.gpu),
                    gpu_color: level_brush(derived::TABLE_CPU.level(g.gpu)),
                    disk: rate_blank(g.disk),
                    net: rate_blank(g.net),
                    label: label.into(),
                    pid: if multi { -1 } else { g.procs[0].pid as i32 },
                    end_label: if multi {
                        format!("End task (all {count})").into()
                    } else {
                        SharedString::from("End task")
                    },
                });
                selections.push(g.selection());
            }
            Row::Child(p) => {
                let (role, title) = groups::child_label(p);
                let text = match (role, title.is_empty()) {
                    (Some(role), false) => format!("{role} — {title}"),
                    (Some(role), true) => role.to_string(),
                    (None, false) => title.clone(),
                    (None, true) => "Process".to_string(),
                };
                rows.push(RowData {
                    is_group: false,
                    has_expander: false,
                    expanded: false,
                    group_name: SharedString::new(),
                    name_text: text.clone().into(),
                    count: 0,
                    cpu: format!("{:.1}%", p.cpu_percent).into(),
                    cpu_color: level_brush(derived::TABLE_CPU.level(p.cpu_percent)),
                    mem: fmt::mb(p.memory_mb).into(),
                    gpu: pct_blank(p.gpu_percent),
                    gpu_color: level_brush(derived::TABLE_CPU.level(p.gpu_percent)),
                    disk: rate_blank(p.disk_bps),
                    net: rate_blank(p.net_bps),
                    label: text.into(),
                    pid: p.pid as i32,
                    end_label: SharedString::from("End task"),
                });
                selections.push(Selection::Pid(p.pid));
            }
        }
    }
    (rows, selections, groups.len())
}

/// Percentage cell, blank below 0.05 (GPU reads 0 for almost every process).
fn pct_blank(value: f64) -> SharedString {
    if value >= 0.05 {
        format!("{value:.1}%").into()
    } else {
        SharedString::new()
    }
}

/// Bytes/s cell, blank when idle to keep the columns quiet.
fn rate_blank(bps: f64) -> SharedString {
    if bps >= 1.0 {
        fmt::rate(bps).into()
    } else {
        SharedString::new()
    }
}

pub fn build_battery(s: &Snapshot) -> BatteryData {
    use tmp_model::palette::{CRITICAL, NORMAL, WARN};
    if !derived::has_battery(s) {
        return BatteryData {
            has_battery: false,
            ..Default::default()
        };
    }
    let pct = s.battery_percent;
    let charge = tmp_model::palette::level(derived::charge_level(pct));
    let flow = derived::PowerFlow::from_snapshot(s);
    let net_color = if flow.net >= 0.0 { NORMAL } else { CRITICAL };
    let frac = |w: f64| (w.abs() / flow.scale).clamp(0.0, 1.0) as f32;
    let flows = vec![
        FlowRow {
            label: "Input".into(),
            frac: frac(flow.input),
            value: format!("{:.1} W", flow.input).into(),
            color: brush_rgb(NORMAL),
        },
        FlowRow {
            label: "Output".into(),
            frac: frac(flow.output),
            value: format!("{:.1} W", flow.output).into(),
            color: brush_rgb(WARN),
        },
        FlowRow {
            label: "Net".into(),
            frac: frac(flow.net),
            value: format!("{:.1} W", flow.net).into(),
            color: brush_rgb(net_color),
        },
    ];

    let health = derived::battery_health_percent(s);
    let wh = |mwh: u32| format!("{:.1} Wh", mwh as f64 / 1000.0);
    let kv = |k: &str, v: String| KvRow {
        key: k.into(),
        value: v.into(),
    };
    let mut details: Vec<KvRow> = Vec::new();
    if !s.is_charging && s.battery_time_remaining > 0 {
        details.push(kv("Estimated time left", fmt::secs(s.battery_time_remaining)));
    }
    if s.is_charging && s.charge_rate_watts > 0.5 {
        details.push(kv("Charge rate", format!("{:.1} W", s.charge_rate_watts)));
    }
    if s.power_draw_watts > 0.0 {
        details.push(kv("System power draw", format!("{:.1} W", s.power_draw_watts)));
    }
    if s.battery_full_charge_capacity_mwh > 0 {
        details.push(kv("Full charge capacity", wh(s.battery_full_charge_capacity_mwh)));
    }
    if s.battery_design_capacity_mwh > 0 {
        details.push(kv("Design capacity", wh(s.battery_design_capacity_mwh)));
    }
    if s.battery_cycle_count > 0 {
        details.push(kv("Cycle count", s.battery_cycle_count.to_string()));
    }
    if s.battery_voltage > 0.0 {
        details.push(kv("Voltage", format!("{:.2} V", s.battery_voltage)));
    }

    BatteryData {
        has_battery: true,
        pct: format!("{pct:.0}%").into(),
        pct_color: brush_rgb(charge),
        pct_frac: (pct / 100.0) as f32,
        status: if s.is_charging { "Charging" } else { "On battery" }.into(),
        flows: std::rc::Rc::new(slint::VecModel::from(flows)).into(),
        health_present: health.is_some(),
        health: health.map(|h| format!("{h:.0}%")).unwrap_or_default().into(),
        health_color: brush_rgb(tmp_model::palette::level(
            derived::health_level(health.unwrap_or(0.0)),
        )),
        health_frac: health.map(|h| (h / 100.0) as f32).unwrap_or(0.0),
        details: std::rc::Rc::new(slint::VecModel::from(details)).into(),
    }
}

pub fn build_header(s: &Snapshot) -> HeaderStats {
    let mem = s.mem_percent();
    HeaderStats {
        cpu: format!("{:.0}%", s.cpu_usage_percent).into(),
        cpu_color: level_brush(derived::HEADER_LOAD.level(s.cpu_usage_percent)),
        mem: format!("{mem:.0}%").into(),
        mem_color: level_brush(derived::HEADER_MEMORY.level(mem)),
        gpu: format!("{:.0}%", s.gpu_usage_percent).into(),
        gpu_color: level_brush(derived::HEADER_LOAD.level(s.gpu_usage_percent)),
        disk: fmt::rate(s.disk_bps()).into(),
        net: fmt::rate(s.net_bps()).into(),
    }
}

/// Build the two sparkline Path command strings (line, area) for one series in
/// a 0..100 x 0..100 viewbox. Percent series pin to 0..100; rates scale to
/// their own maximum. Fewer than two points yields empty strings.
fn spark(series: &Series, percent: bool) -> (SharedString, SharedString) {
    let pts = &series.points;
    let n = pts.len();
    if n < 2 {
        return (SharedString::new(), SharedString::new());
    }
    let ymax = if percent {
        100.0
    } else {
        pts.iter().copied().fold(0.0_f64, f64::max).max(1.0)
    };
    let x = |i: usize| i as f64 / (n as f64 - 1.0) * 100.0;
    let y = |v: f64| (100.0 - (v / ymax * 100.0)).clamp(0.0, 100.0);

    let mut line = String::new();
    let mut area = format!("M {:.2} {:.2}", x(0), 100.0);
    for (i, v) in pts.iter().enumerate() {
        let (px, py) = (x(i), y(*v));
        line.push_str(&if i == 0 {
            format!("M {px:.2} {py:.2}")
        } else {
            format!(" L {px:.2} {py:.2}")
        });
        area.push_str(&format!(" L {px:.2} {py:.2}"));
    }
    area.push_str(&format!(" L {:.2} {:.2} Z", x(n - 1), 100.0));
    (line.into(), area.into())
}

/// "" when the flag is false, so the Slint `if value != ""` conditionals hide
/// the detail — the analog of lite's `.when(...)`.
fn show(cond: bool, value: impl FnOnce() -> String) -> SharedString {
    if cond {
        value().into()
    } else {
        SharedString::new()
    }
}

pub fn build_perf(s: &Snapshot, hist: &History, per_core: &[CoreCpu]) -> PerfData {
    let (cpu_line, cpu_area) = spark(&hist.cpu, true);
    let (mem_line, mem_area) = spark(&hist.mem, true);
    let (gpu_line, gpu_area) = spark(&hist.gpu, true);
    let (disk_line, disk_area) = spark(&hist.disk, false);
    let (net_line, net_area) = spark(&hist.net, false);
    let (npu_line, npu_area) = spark(&hist.npu, true);

    let m = MemoryComposition::from_snapshot(s);
    let total = m.total.max(1.0);
    let l1 = s.l1d_cache_kb + s.l1i_cache_kb;

    let core_bars: Vec<CoreBar> = per_core
        .iter()
        .map(|c| CoreBar {
            frac: (c.usage_percent / 100.0).clamp(0.0, 1.0) as f32,
            color: level_brush(derived::CORE.level(c.usage_percent)),
        })
        .collect();

    PerfData {
        // CPU
        cpu_value: format!("{:.1}%", s.cpu_usage_percent).into(),
        cpu_name: s.cpu_name.clone().into(),
        cpu_line,
        cpu_area,
        cores: s.core_count.to_string().into(),
        threads: s.thread_count.to_string().into(),
        base: show(s.cpu_base_frequency_mhz > 0.0, || ghz(s.cpu_base_frequency_mhz)),
        current: show(s.cpu_frequency_mhz > 0.0, || ghz(s.cpu_frequency_mhz)),
        max: show(s.cpu_max_frequency_mhz > 0.0, || ghz(s.cpu_max_frequency_mhz)),
        l1: show(l1 > 0, || kb(l1)),
        l2: show(s.l2_cache_kb > 0, || kb(s.l2_cache_kb)),
        l3: show(s.l3_cache_kb > 0, || kb(s.l3_cache_kb)),
        core_bars: std::rc::Rc::new(slint::VecModel::from(core_bars)).into(),
        // Memory
        mem_value: format!(
            "{:.1} / {:.1} GB  ·  {:.0}%",
            gb(s.used_ram_bytes),
            gb(s.total_ram_bytes),
            s.mem_percent()
        )
        .into(),
        mem_line,
        mem_area,
        mem_in_use_frac: (m.in_use / total) as f32,
        mem_modified_frac: (m.modified / total) as f32,
        mem_cached_frac: (m.cached / total) as f32,
        mem_free_frac: (m.free / total) as f32,
        mem_in_use: fmt::bytes(m.in_use).into(),
        mem_modified: fmt::bytes(m.modified).into(),
        mem_cached: fmt::bytes(m.cached).into(),
        mem_free: fmt::bytes(m.free).into(),
        mem_available: fmt::bytes(s.available_ram_bytes as f64).into(),
        mem_committed: show(s.commit_limit_bytes > 0, || {
            format!(
                "{} / {}",
                fmt::bytes(s.committed_bytes as f64),
                fmt::bytes(s.commit_limit_bytes as f64)
            )
        }),
        mem_paged: show(s.paged_pool_bytes > 0, || fmt::bytes(s.paged_pool_bytes as f64)),
        mem_nonpaged: show(s.non_paged_pool_bytes > 0, || {
            fmt::bytes(s.non_paged_pool_bytes as f64)
        }),
        // GPU
        gpu_value: format!("{:.1}%", s.gpu_usage_percent).into(),
        gpu_name: s.gpu_name.clone().into(),
        gpu_line,
        gpu_area,
        gpu_type: if s.gpu_is_integrated {
            "Integrated".into()
        } else {
            SharedString::from("Discrete")
        },
        gpu_vram: show(s.gpu_memory_total > 0, || {
            format!(
                "{} / {}",
                fmt::bytes(s.gpu_memory_used as f64),
                fmt::bytes(s.gpu_memory_total as f64)
            )
        }),
        gpu_shared: show(s.gpu_shared_memory_total > 0, || {
            format!(
                "{} / {}",
                fmt::bytes(s.gpu_shared_memory_used as f64),
                fmt::bytes(s.gpu_shared_memory_total as f64)
            )
        }),
        gpu_temp: show(s.gpu_temperature > 0.0, || format!("{:.0}°C", s.gpu_temperature)),
        gpu_3d: show(s.gpu_usage_3d_percent > 0.0, || {
            format!("{:.0}%", s.gpu_usage_3d_percent)
        }),
        gpu_compute: show(s.gpu_usage_compute_percent > 0.0, || {
            format!("{:.0}%", s.gpu_usage_compute_percent)
        }),
        // Disk
        disk_value: fmt::rate(s.disk_read_per_sec + s.disk_write_per_sec).into(),
        disk_line,
        disk_area,
        disk_read: fmt::rate(s.disk_read_per_sec).into(),
        disk_write: fmt::rate(s.disk_write_per_sec).into(),
        disk_active: format!("{:.0}%", s.disk_active_percent).into(),
        disk_queue: format!("{:.2}", s.disk_queue_length as f64).into(),
        // Network
        net_value: fmt::rate(s.net_send_per_sec + s.net_recv_per_sec).into(),
        net_line,
        net_area,
        net_send: fmt::rate(s.net_send_per_sec).into(),
        net_recv: fmt::rate(s.net_recv_per_sec).into(),
        net_link: show(s.net_link_speed_bps > 0.0, || fmt::rate(s.net_link_speed_bps)),
        // NPU
        npu_present: s.npu_present,
        npu_value: format!("{:.1}%", s.npu_usage_percent).into(),
        npu_name: s.npu_name.clone().into(),
        npu_line,
        npu_area,
        npu_dedicated: show(s.npu_dedicated_total_bytes > 0, || {
            format!(
                "{} / {}",
                fmt::bytes(s.npu_dedicated_used_bytes as f64),
                fmt::bytes(s.npu_dedicated_total_bytes as f64)
            )
        }),
        npu_shared: show(s.npu_shared_total_bytes > 0, || {
            format!(
                "{} / {}",
                fmt::bytes(s.npu_shared_used_bytes as f64),
                fmt::bytes(s.npu_shared_total_bytes as f64)
            )
        }),
    }
}
