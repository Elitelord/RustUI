# frontends/slint

TaskManager+ Lite's UI ported to [Slint](https://github.com/slint-ui/slint) 1.19 (from crates.io), running on `tmp-model`. All four lite pages are ported: Processes, Performance, Battery and Settings.

```bash
cargo run --release
```

The UI is authored as `.slint` markup under `ui/`, compiled by `build.rs`. The Rust side (`src/`) only marshals `tmp-model` data into the generated Slint structs and handles callbacks.

> **Licensing:** this crate links Slint, which is GPL-3 / royalty-free / commercial. It is `publish = false` and part of this open-source lab, so GPL-3 applies here. This does not affect upstream Slint PRs (contributions are MIT-0, no CLA).

## Which Slint piece each part uses

| Part | Slint |
|---|---|
| Page navigation | custom `NavItem` (sidebar) |
| Process table | custom grouped table on `ListView` (`StandardTableView` is flat; see gaps below) |
| Row context menu | `ContextMenuArea` opened from the row's `pointer-event` (right-click) |
| Nav icons | small geometric glyphs drawn with `Rectangle` (placeholder for Fluent System Icons) |
| Filter box | `LineEdit` |
| Buttons | `Button` |
| Performance sparklines | filled columns (`Rectangle` per sample) — Slint has no chart widget, and `Path` preserves its viewbox aspect so a line won't stretch to a wide box |
| Per-core grid / memory & power bars | `Rectangle`s with proportional sizes |
| Settings controls | `ComboBox`, `Switch` |
| Always on top | `Window.always-on-top` (built in) |
| Theme | explicit dark tokens in `ui/theme.slint` (`Palette.color-scheme = dark` for std-widgets) |

## Differences from lite

- **Data** comes from `tmp_model::Synthetic`, not the native DLL. End task only reports which PIDs it would end.
- **Shared logic:** grouping, sorting, selection, formatting and color thresholds all use `tmp-model`, the same code every other port uses.
- **Redraws only on new data.** The poll thread posts each update onto the UI thread with `slint::invoke_from_event_loop`; Slint is retained-mode and repaints only when a property changes, so nothing redraws between ticks.
- **Dark-only**, like lite and the gpui-kit port.
- **Settings** save to `%LOCALAPPDATA%\RustUI-lab\lite-settings.json`; the refresh rate retimes the live `Poller`, and Always on top applies live.
- **Lab-only switches:** `TMP_LAB_FILTER=<text>` pre-fills the filter; `TMP_LAB_PAGE=<processes|performance|battery|settings>` opens a page directly.

## Workarounds and gaps in this port

Each marks a gap in Slint or a Windows-specific rough edge. These are the Phase 3 findings.

| Item | Why | Status |
|---|---|---|
| Custom table instead of `StandardTableView` | `StandardTableView` is flat — no grouped/expandable rows | By design (lite needs grouping) |
| **No row / cell / column-header a11y roles** | Slint's `AccessibleRole` enum has none; the table is one `List` of `text` nodes (measured: `Text ×204, Edit, Button, List`) — a screen reader can't tell which number is which column | **Candidate upstream PR**: add the roles + winit AccessKit mapping (parallels egui #8700/#8806, gpui-kit #3667); repro in `repros/slint-table-a11y/` |
| **Table rows not keyboard-focusable** | Only the filter and End-task button are focus stops (2 of 207); `ListView` rows can't be reached by keyboard or a screen reader's focus | Related to the roles gap; part of the same writeup |
| Context menu opened programmatically | A plain `ContextMenuArea` never opens on a `ListView` row — the row's `TouchArea` eats the right-click | Worked around: the row's `pointer-event` calls `ContextMenuArea.show()` on a right button-down. Underlying bug is [slint-ui/slint#12354](https://github.com/slint-ui/slint/issues/12354) |
| `Switch` / `ComboBox` / `LineEdit` unnamed by default | They don't derive an accessible name from an adjacent label; `ComboBox` exposes only its value | Worked around with explicit `accessible-label` on each. (`Switch` is also not keyboard-focusable — separate finding.) |
| Group rows: expand only, no collapse action for AT | Slint has `accessible-action-expand` but no `accessible-action-collapse` | Candidate upstream issue; the chevron and keyboard still collapse |
| Sparklines / per-core bars / memory & power bars hand-drawn | Slint has no chart widget (they expose no a11y node) | By design (PLAN notes this is the redraw-every-second test — it idles cheap) |
| No Mica backdrop | Transparent window renders black on Skia/DX12 | Upstream [#13572](https://github.com/slint-ui/slint/issues/13572) |

Not hit: the 1.18+ OpenGL-probe startup cost ([#13762](https://github.com/slint-ui/slint/issues/13762)) — startup measured 27.6 ms. Always-on-top needed no workaround: Slint's `Window` has a built-in `always-on-top` property.

## Accessibility

Slint's `Text` elements are exposed to the accessibility tree automatically (role `text`, label = the text), so — unlike the gpui-kit port — no per-string wrapper is needed; visible text is accessible for free. Interactive controls (`ComboBox`, `Switch`, `LineEdit`) don't derive a name from an adjacent label, so the port gives each an explicit `accessible-label`. The structural gap is the table: with no row/cell roles upstream, the grid is a flat `List` of `text`-node rows, and the rows aren't keyboard-focusable.

UIA counts via `bench/a11y.ps1` per page (`TMP_LAB_PAGE`), trees in `bench/a11y-trees/slint-1.19-*-synthetic.txt`:

| Page | Elements | Named | Focusable | What's exposed |
|---|---:|---:|---:|---|
| Processes | 207 | 155 | 2 | A `List` of `Text` rows (one `Text` per visible cell), plus the named filter `Edit` and the End-task `Button` (the only focus stops). No grid/row/cell/column-header roles. Element count varies with the number of visible rows. |
| Performance | 80 | 80 | 0 | Every card's title, value, device name and detail as `Text`. The column sparklines, per-core bars and memory bar expose no node. |
| Battery | 41 | 41 | 0 | The charge headline, power-flow rows, health and every detail as `Text`. Bars expose no node. |
| Settings | 28 | 28 | 2 | The two `ComboBox`es (named), the `Switch` (named, but not focusable), and the labels/descriptions as `Text`. |

## Benchmark

`bench/measure.ps1`, median of 3 runs, 1 s tick, synthetic data:

| Metric | Value |
|---|---|
| Startup to visible window | 27.6 ms |
| Idle CPU (Processes) | 1.34 % of one core |
| Idle CPU (Performance, chart redraw) | ~1.6 % of one core |
| Memory, private working set | 107.7 MB |
| Private bytes | 149.7 MB |
| Processes | 1 |
| Exe | 16.51 MB |

Retained-mode Slint repaints only on the telemetry tick, so idle CPU stays low and the once-a-second sparkline redraw costs essentially nothing. Footprint is about egui's (single process), startup is fast.
