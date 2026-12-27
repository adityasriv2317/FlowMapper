# Flow Mapper — Architecture Decisions

## ADR-001: UI Framework — `windows-reactor` (Native WinUI 3 in Rust)

- **Date:** 2026-12-26 (Supersedes Slint decision from 2026-12-25)
- **Status:** Accepted
- **Decision:** Migrate from Slint to **`windows-reactor` (`0.101.0`)** with optional **`windows-reactor-setup`** self-contained staging.
- **Consequences:**
  - True native Windows 11 WinUI 3 control tree (`NavigationView`, `TitleBar`, `ContentDialog`, `ToggleSwitch`, `ComboBox`, `Slider`, `ProgressBar`, `InfoBar`, `Canvas`, `Mica` backdrop).
  - Pure Rust declarative MVU component architecture — no XAML files or C# host required.
  - Self-contained release builds (`--features self-contained`) bundle the matching Windows App Runtime 2.6.4 beside `flow_mapper.exe` for installer distribution.
  - Trade-off: `windows-reactor` is a preview crate, so minor API updates may be required when upgrading versions.

## ADR-002: Automatic On-Screen Keyboard — UI Automation + `ITipInvocation`

- **Date:** 2026-12-26
- **Status:** Accepted
- **Decision:** Monitor desktop focus changes on a background thread using COM `IUIAutomation` and trigger Windows Touch Keyboard (`TabTip.exe`) via COM `ITipInvocation` (with `ShellExecuteW` fallback), plus support Classic On-Screen Keyboard (`osk.exe`).
- **Safety:** Includes debounce cooldown, read-only filtering (`IUIAutomationValuePattern::CurrentIsReadOnly`), optional auto-hide on blur, optional ignore-self toggle, and instant manual toggle from UI or combo shortcut (`Back + Y`).

## ADR-003: Multi-Button Chords & System Actions

- **Date:** 2026-12-26
- **Status:** Accepted
- **Decision:** Evaluate multi-button `ButtonCombo` chords longest-first before single-button mappings, suppressing single-button actions for controls consumed by an active chord. Support one-shot `KeyCombo` (modifiers + key) and `SystemAction` presets covering shell, window management, editing, browser, mouse, and media shortcuts.

## ADR-004: Controller Backend — XInput First

- **Date:** 2026-12-25
- **Status:** Accepted
- **Decision:** Keep XInput behind `ControllerBackend` trait; unsupported controls (Guide, Touchpad, Gyro) remain honestly labeled as planned/unavailable.

## ADR-005: Input Injection — Win32 `SendInput` with Safe Release Tracking

- **Date:** 2026-12-25
- **Status:** Accepted
- **Decision:** Track all held synthetic inputs and release cleanly on disconnect, pause, config swap, or shutdown. Intentionally does not elevate to Administrator.

## ADR-006: Persistent System Tray Shell & Startup Minimization

- **Date:** 2026-12-27
- **Status:** Accepted
- **Decision:** Host `ControllerService` and shared application state inside a `windows_reactor::Application` root (`FlowMapperShell`) declaring both the reopenable main window and a `NotifyIcon` tray icon with context menu. Register Windows startup with `--minimized` (upgrading legacy Run entries automatically) so sign-in launches go directly to the system tray. Respect `AppSettings::minimize_to_tray_on_close` when the main window is dropped.
- **Consequences:** Closing the window to tray drops the 30 Hz UI tick timer completely (zero UI CPU while backgrounded) while keeping XInput polling, chords, game auto-pause, and OSK active.

## ADR-007: Non-Activating Mouse Draggable & Clickable Controller Keyboard

- **Date:** 2026-12-27
- **Status:** Accepted
- **Decision:** Handle dragging and key clicks manually in `ControllerKeyboardWindow` using `WM_NCHITTEST -> HTCLIENT`, `SetCapture` / `ReleaseCapture`, `GetCursorPos`, and `SetWindowPos(..., SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)` instead of `HTCAPTION`, remembering the user's dragged position clamped to the virtual screen bounds.
- **Consequences:** Dragging works reliably on `WS_EX_NOACTIVATE | WS_POPUP` windows from the header bar, padding, gaps, or after exceeding a 6 px drag threshold on a key; hover/press feedback and a clickable header `✕` close button work smoothly without ever stealing keyboard focus from the target text box.
