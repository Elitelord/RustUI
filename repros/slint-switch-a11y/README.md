# slint-switch-a11y

Minimal repro for: **Slint `Switch` is not keyboard-focusable via accessibility.**

A window with a Button, CheckBox, Switch, ComboBox and LineEdit. On Windows, every one is marked keyboard-focusable in the UI Automation tree **except the Switch** — even though it has a `FocusScope` and toggles fine with the mouse.

```powershell
cargo run --release
```

Inspect with **Accessibility Insights for Windows** (or Tab through / NVDA), or dump the tree:

```powershell
..\..\bench\a11y.ps1 -Exe .\target\release\slint-switch-a11y.exe -Label "slint-switch-a11y repro"
```

**Observed:**

```
Button "Button"      [focusable]
CheckBox "CheckBox"  [focusable]
Button "Switch"      (NOT focusable)
ComboBox ""          [focusable]
Edit ""              [focusable]
```

**Cause:** `internal/backends/winit/accesskit.rs` adds `Action::Focus` (the keyboard-focusable marker) only for an allowlist of roles that includes `Role::CheckBox` but **not `Role::Switch`** (nor `Role::RadioButton`). The `Switch` and `CheckBox` widgets are otherwise identical for a11y (both `forward-focus: focus-scope`); the only difference is the role. Fix: add `Role::Switch` to that list. See `drafts/slint-switch-focus-issue.md`.

Note: AccessKit only builds its tree on a repaint, so this repro adds a tiny periodic repaint (the lab app gets that from its telemetry tick) — otherwise a fully static window reports an empty tree.

Found while porting a Settings page to Slint in the RustUI lab, where the "Always on top" `Switch` couldn't be reached by keyboard.
