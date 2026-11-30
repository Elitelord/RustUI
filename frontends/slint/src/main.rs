// GUI subsystem: no console window when launched from Explorer or a shortcut.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! TaskManager+ Lite's UI ported to Slint, on `tmp-model`.
//!
//! THE GATE (see `tmp_model::model`): the poll thread wakes the UI once per
//! sample via `invoke_from_event_loop`, and the UI otherwise sleeps. Slint is
//! retained-mode and only re-renders when a property changes, so nothing
//! repaints between ticks. `bench/measure.ps1` proves idle CPU stays low.

mod build;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use slint::{ComponentHandle, SharedString, VecModel};

use tmp_model::groups::{Selection, Sort, SortKey};
use tmp_model::settings::{LiteSettings, REFRESH_CHOICES};
use tmp_model::{SharedModel, Synthetic, spawn_poller};

slint::include_modules!();

/// View state shared between the UI callbacks and the poll-tick closure. Both
/// run on the UI thread (callbacks directly, the tick via
/// `invoke_from_event_loop`), so the mutex is effectively uncontended; it is
/// here only to make the state `Send` for the poll-thread closure.
struct ViewState {
    filter: String,
    sort: Sort,
    expanded: HashSet<String>,
    selection: Option<Selection>,
    /// Parallel to the current rows, so a row click maps back to a selection.
    row_selections: Vec<Selection>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn page_index(key: &str) -> i32 {
    match key {
        "performance" => 1,
        "battery" => 2,
        "settings" => 3,
        _ => 0,
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let saved = LiteSettings::load();
    let ui = MainWindow::new()?;

    // Lab only: TMP_LAB_PAGE opens a page directly, TMP_LAB_FILTER pre-fills the
    // filter, for screenshots and audits.
    let page_key = std::env::var("TMP_LAB_PAGE").unwrap_or_else(|_| saved.default_page.clone());
    ui.set_current_page(page_index(&page_key));
    let initial_filter = std::env::var("TMP_LAB_FILTER").unwrap_or_default();
    ui.set_filter(initial_filter.clone().into());

    let model = SharedModel::default();
    let view = Arc::new(Mutex::new(ViewState {
        filter: initial_filter,
        sort: Sort::default(),
        expanded: HashSet::new(),
        selection: None,
        row_selections: Vec::new(),
    }));

    set_sort_props(&ui, Sort::default());

    // Settings state, shared with the Settings-page callbacks.
    let settings = Rc::new(RefCell::new(saved.clone()));
    ui.set_refresh_choices(
        Rc::new(VecModel::from(
            REFRESH_CHOICES
                .iter()
                .map(|(l, _)| SharedString::from(*l))
                .collect::<Vec<_>>(),
        ))
        .into(),
    );
    ui.set_refresh_index(
        REFRESH_CHOICES
            .iter()
            .position(|(_, ms)| *ms == saved.refresh_ms)
            .unwrap_or(1) as i32,
    );
    ui.set_page_choices(
        Rc::new(VecModel::from(
            ["Processes", "Performance", "Battery"]
                .iter()
                .map(|s| SharedString::from(*s))
                .collect::<Vec<_>>(),
        ))
        .into(),
    );
    ui.set_page_index(match saved.default_page.as_str() {
        "performance" => 1,
        "battery" => 2,
        _ => 0,
    });
    ui.set_keep_on_top(saved.always_on_top);

    // Poll bridge: the poll thread posts each update onto the UI thread via
    // invoke_from_event_loop. The returned Poller is kept alive (and shared
    // with the Settings page, which retimes it); dropping it stops the thread.
    let poller = Rc::new({
        let w = ui.as_weak();
        let model = model.clone();
        let view = view.clone();
        spawn_poller(Synthetic::default(), model.clone(), saved.refresh_ms, move || {
            let w = w.clone();
            let model = model.clone();
            let view = view.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = w.upgrade() {
                    on_tick(&ui, &model, &view);
                }
            });
        })
    });

    // --- Callbacks ---
    {
        let w = ui.as_weak();
        ui.on_nav(move |ix| {
            if let Some(ui) = w.upgrade() {
                ui.set_current_page(ix);
            }
        });
    }
    {
        let w = ui.as_weak();
        let model = model.clone();
        let view = view.clone();
        ui.on_sort_by(move |ix| {
            let sort = {
                let mut v = lock(&view);
                v.sort.click(SortKey::COLUMNS[ix as usize]);
                v.sort
            };
            if let Some(ui) = w.upgrade() {
                set_sort_props(&ui, sort);
                rebuild_processes(&ui, &model, &view);
            }
        });
    }
    {
        let w = ui.as_weak();
        let model = model.clone();
        let view = view.clone();
        ui.on_toggle_group(move |name| {
            {
                let mut v = lock(&view);
                let name = name.to_string();
                if !v.expanded.remove(&name) {
                    v.expanded.insert(name);
                }
            }
            if let Some(ui) = w.upgrade() {
                rebuild_processes(&ui, &model, &view);
            }
        });
    }
    {
        let w = ui.as_weak();
        let view = view.clone();
        ui.on_row_clicked(move |ix| {
            let sel = {
                let mut v = lock(&view);
                let sel = v.row_selections.get(ix as usize).cloned();
                v.selection = sel.clone();
                sel
            };
            if let Some(ui) = w.upgrade() {
                ui.set_selected_index(ix);
                ui.set_has_selection(sel.is_some());
            }
        });
    }
    {
        let w = ui.as_weak();
        let model = model.clone();
        let view = view.clone();
        ui.on_filter_changed(move |text| {
            {
                let mut v = lock(&view);
                v.filter = text.to_string();
            }
            if let Some(ui) = w.upgrade() {
                rebuild_processes(&ui, &model, &view);
            }
        });
    }
    {
        let w = ui.as_weak();
        let model = model.clone();
        let view = view.clone();
        ui.on_end_task(move || {
            let procs = lock(&model).procs.clone();
            let v = lock(&view);
            let Some(selection) = v.selection.clone() else {
                return;
            };
            let groups = tmp_model::groups::build_groups(&procs, &v.filter, v.sort);
            let pids = selection.pids(&groups);
            drop(v);
            if let Some(ui) = w.upgrade() {
                ui.set_message(
                    format!(
                        "Lab build: End task is disabled. It would end {} process(es): {:?}",
                        pids.len(),
                        pids
                    )
                    .into(),
                );
            }
        });
    }
    {
        let w = ui.as_weak();
        ui.on_dismiss(move || {
            if let Some(ui) = w.upgrade() {
                ui.set_message(Default::default());
            }
        });
    }
    {
        let settings = settings.clone();
        let poller = poller.clone();
        ui.on_set_refresh(move |ix| {
            let ms = REFRESH_CHOICES
                .get(ix as usize)
                .map(|(_, ms)| *ms)
                .unwrap_or(1000);
            {
                let mut s = settings.borrow_mut();
                s.refresh_ms = ms;
                let _ = s.save();
            }
            poller.set_interval_ms(ms);
        });
    }
    {
        let settings = settings.clone();
        ui.on_set_page(move |ix| {
            let key = match ix {
                1 => "performance",
                2 => "battery",
                _ => "processes",
            };
            let mut s = settings.borrow_mut();
            s.default_page = key.to_string();
            let _ = s.save();
        });
    }
    {
        let settings = settings.clone();
        let w = ui.as_weak();
        ui.on_set_always_on_top(move |on| {
            {
                let mut s = settings.borrow_mut();
                s.always_on_top = on;
                let _ = s.save();
            }
            // Applies live (unlike lite's next-launch note).
            if let Some(ui) = w.upgrade() {
                ui.set_keep_on_top(on);
            }
        });
    }

    ui.run()?;
    drop(poller);
    Ok(())
}

fn set_sort_props(ui: &MainWindow, sort: Sort) {
    ui.set_sort_col(build::col_index(sort.key));
    ui.set_sort_asc(sort.ascending);
}

/// One telemetry tick: copy the new data out of the model and into the UI.
fn on_tick(ui: &MainWindow, model: &SharedModel, view: &Arc<Mutex<ViewState>>) {
    let (has, err, snap) = {
        let m = lock(model);
        (m.snap.is_some(), m.last_error.clone(), m.snap.clone())
    };
    ui.set_poll_error(err.unwrap_or_default().into());
    ui.set_has_data(has);
    if let Some(s) = &snap {
        ui.set_stats(build::build_header(s));
        ui.set_battery(build::build_battery(s));
    }
    if !has {
        return;
    }
    rebuild_processes(ui, model, view);
    rebuild_perf(ui, model);
}

/// Rebuild the table rows from the current data, filter, sort and expansion,
/// then re-map the selection onto the row it moved to (rows re-sort each tick).
fn rebuild_processes(ui: &MainWindow, model: &SharedModel, view: &Arc<Mutex<ViewState>>) {
    let procs = lock(model).procs.clone();
    let total = procs.len();

    let (rows, group_count, sel_index, has_sel) = {
        let mut v = lock(view);
        let (rows, selections, group_count) =
            build::build_rows(&procs, &v.filter, v.sort, &v.expanded);
        v.row_selections = selections;
        let sel_index = match &v.selection {
            Some(sel) => v
                .row_selections
                .iter()
                .position(|s| s == sel)
                .map(|ix| ix as i32)
                .unwrap_or(-1),
            None => -1,
        };
        // The selected process is gone: clear it, as the gpui-kit port does.
        if sel_index < 0 {
            v.selection = None;
        }
        let has_sel = v.selection.is_some();
        (rows, group_count, sel_index, has_sel)
    };

    ui.set_rows(std::rc::Rc::new(VecModel::from(rows)).into());
    ui.set_group_count(group_count as i32);
    ui.set_process_count(total as i32);
    ui.set_selected_index(sel_index);
    ui.set_has_selection(has_sel);
}

fn rebuild_perf(ui: &MainWindow, model: &SharedModel) {
    let (snap, hist, per_core) = {
        let m = lock(model);
        (m.snap.clone(), m.history.clone(), m.per_core.clone())
    };
    if let Some(s) = snap {
        ui.set_perf(build::build_perf(&s, &hist, &per_core));
    }
}
