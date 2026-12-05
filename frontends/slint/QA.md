# Slint port — interactive QA runbook

The benchmark (`bench/measure.ps1`) and a11y (`bench/a11y.ps1`) cover startup, idle CPU, memory and the UIA tree. They do **not** exercise clicks, typing or keyboard, so this runbook covers the interactive behavior. Run it after any UI change.

```powershell
# build + launch
cargo run --release --manifest-path frontends/slint/Cargo.toml
# or a specific page / pre-filled filter:
$env:TMP_LAB_PAGE="processes"; $env:TMP_LAB_FILTER="chrome"; cargo run --release --manifest-path frontends/slint/Cargo.toml
```

Tick with the default 1 s refresh. "Over a few ticks" = watch for ~5 s. Tick each box; note anything that differs from **Expect**.

## Processes

- [ ] **Filter — live.** Type `chrome` in the filter box. Expect: table narrows to matching groups as you type; the `N apps · M processes` count updates (apps = filtered groups, processes = total, unchanged). Clear it → full list returns.
- [ ] **Sort — new column.** Click the **Memory** header. Expect: a ▼ arrow appears on Memory, rows reorder by memory descending. Click **Name** → ▲ (ascending), alphabetical.
- [ ] **Sort — toggle direction.** Click the active column again. Expect: arrow flips ▲/▼ and order reverses.
- [ ] **Default sort.** On load the table is sorted by **CPU ▼** (highest first).
- [ ] **Expand / collapse.** Find a group with a `(N)` count (e.g. a browser). Click its ▶ chevron. Expect: chevron → ▼, indented child rows appear labeled `Role — title` (e.g. `Tab — …`). Click again → collapses.
- [ ] **Selection highlight.** Click a row. Expect: row gets the selection background; the **End task** button enables.
- [ ] **Selection survives re-sort.** Select a mid-table row, then watch over a few ticks as rows reorder. Expect: the highlight stays on the *same process* as it moves, not on a fixed position. If that process disappears, the selection clears and End task disables.
- [ ] **End task (button).** With a row selected, click **End task**. Expect: a red banner `Lab build: End task is disabled. It would end N process(es): [pids]`. Click **Dismiss** → banner goes.
- [ ] **End task (all N).** Select a multi-process **group** row, End task. Expect: the banner lists *all* the group's PIDs.
- [ ] **Right-click context menu.** Right-click a row. Expect: a menu with the process name and an **End task** (or **End task (all N)**) item; choosing it shows the same banner. *(This is the slint#12354 workaround — the first thing to confirm, since it's untested.)*
- [ ] **Keyboard.** Tab into the filter box and type; Tab to End task. (Note: the table rows are not keyboard-focusable — a known Slint gap, not a regression.)

## Performance

- [ ] **Cards render.** CPU, Memory, GPU, Disk, Network cards; **NPU** card present (synthetic machine has an NPU).
- [ ] **Sparklines fill width + move.** Each card's sparkline spans the full card width and a new column appears each tick (watch the right edge grow, then scroll, over ~2 min).
- [ ] **Per-core grid.** Below CPU details, a row of vertical bars, one per logical processor, colored green/amber/red by load, updating each tick.
- [ ] **Memory composition bar.** A stacked In use / Modified / Cached / Free bar with a matching legend; proportions track the numbers.
- [ ] **Values update** each tick and match the header strip (CPU/Memory/GPU/Disk/Net).

## Battery

- [ ] **Charge headline** shows `NN%` colored by level + `Charging` / `On battery`, and a charge bar.
- [ ] **Power flow.** Input / Output / Net rows, each a bar + watts; Net is green when charging, red when discharging.
- [ ] **Health bar** present with a `%`.
- [ ] **Details** column: time left / charge rate / draw / capacities / cycle count / voltage (only the meaningful ones).

## Settings (each change persists to `%LOCALAPPDATA%\RustUI-lab\lite-settings.json`)

- [ ] **Refresh rate.** Change to `0.5 s`. Expect: the header stats and graphs update visibly faster. Change to `5 s` → slower.
- [ ] **Default page.** Set to `Performance`, close, relaunch (no `TMP_LAB_PAGE`). Expect: opens on Performance.
- [ ] **Always on top — live.** Toggle on. Expect: the window stays above other windows *immediately* (click another window; the lab stays on top). Toggle off → normal.
- [ ] **Persistence.** After changing settings, relaunch. Expect: refresh rate and always-on-top are remembered.
- [ ] **Controls are named** (screen-reader): with NVDA/Narrator, the two dropdowns read "Refresh rate" / "Default page" and the toggle reads "Always on top".

## Window / theme

- [ ] **Resize.** Drag the window wider/narrower. Expect: layout reflows, sparklines still span the cards, no clipping; can't shrink below ~720×480.
- [ ] **Dark theme** throughout, including the std-widgets (dropdowns, buttons).
- [ ] **Nav** switches pages; active item is highlighted with its icon.

## Known gaps (not regressions — don't file as bugs)

- Table rows are not keyboard-focusable; no row/cell/column-header a11y roles (slint#15291).
- The `Switch` is named but not keyboard-focusable (candidate issue, not yet filed).
- No Mica backdrop (slint#13572).
