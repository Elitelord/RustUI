# slint-table-a11y

Minimal repro for: **Slint tables expose no row / cell / column-header roles to accessibility.**

A built-in `StandardTableView` with three columns and three rows. On Windows its UI Automation tree is a flat list of text — no `Row`, `Cell` or `ColumnHeader` nodes — so a screen reader can't tell which value belongs to which column or navigate the grid row by row.

```powershell
cargo run --release
```

Then inspect the window with **Accessibility Insights for Windows** (or Narrator / NVDA), or dump the UIA tree with the lab's script:

```powershell
..\..\bench\a11y.ps1 -Exe .\target\release\slint-table-a11y.exe -Label "slint-table-a11y repro"
```

**Observed:** the tree under the window has only a `List`/`Table` container and `Text` elements — no row, cell or column-header roles, and the rows aren't individually focusable.

**Cause:** `AccessibleRole` (in `i-slint-common/enums.rs`) has `Table`, `List`, `Text`, `ListItem`, but no `TableRow`, `TableCell` or `ColumnHeader`, so neither `StandardTableView` nor a custom table can mark up grid structure. AccessKit's `Role` already has `Row` / `Cell` / `ColumnHeader`.

**Fix sketch:** add the three variants to `AccessibleRole`, map them in `i-slint-backend-winit/accesskit.rs`, and have `StandardTableView` apply them (and make rows focusable). See `drafts/slint-table-a11y-issue.md`.

Found while porting a process table to Slint in the RustUI lab; the same gap shows up there as `Text ×204, Edit, Button, List` with nothing else.
