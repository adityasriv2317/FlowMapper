# Flow Mapper (v0.4.1)

Native **Windows 11 WinUI 3** controller-to-mouse/keyboard mapping utility built with **Rust**, **`windows-reactor`** (native WinUI 3 controls + Mica backdrop, no XAML), **XInput**, **Windows UI Automation** (automatic on-screen keyboard), **Win32 ToolHelp** (game auto-pause), **WinHTTP** (GitHub update checker), and **Win32 `SendInput`**.

- **Repository:** https://github.com/adityasriv2317/FlowMapper
- **Releases:** https://github.com/adityasriv2317/FlowMapper/releases
- **Issues:** https://github.com/adityasriv2317/FlowMapper/issues

## Key Features

- **Native WinUI 3 Shell (`windows-reactor`):** Persistent `Application` tray shell (`FlowMapperShell`) with system tray icon & context menu (Open, Pause/Resume Mapping, Toggle On-Screen Keyboard, Exit), reopenable WinUI 3 window with collapsible `NavigationView` sidebar, native `TitleBar` with embedded Flow Mapper icon, Mica backdrop, automatic Light/Dark/System theme matching, and native `ContentDialog` modals.
- **System Tray & Startup Behavior:**
  - Launches **automatically minimized to the system tray** when started at Windows sign-in (`--minimized` flag in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Flow Mapper` and installer autostart task). Also supports `--tray` / `--autostart` flags.
  - **Minimize to tray when closed** toggle in Settings keeps Flow Mapper and controller mapping running in the background when you close the window (or exits immediately when turned off).
- **Controller-Navigable On-Screen Keyboard (OSK):** Built-in non-activating floating overlay keyboard that never steals focus from the target text box! Monitors Windows UI Automation focus changes (`IUIAutomation`) to auto-open when a text field is focused (or toggle with `Back + Y`). Works seamlessly with both **controller and mouse**:
  - **Mouse:** Drag anywhere on the header bar (or gaps/borders, or drag past threshold) to reposition with remembered position clamped to screen bounds; hover & click any key directly; clickable `✕` close button in the header.
  - **D-Pad Arrow Keys:** Select / navigate keyboard buttons (hold to repeat)
  - **`A` Button:** Type / press the selected key
  - **`B` Button:** Backspace (hold to repeat)
  - **`LT` (Left Trigger):** Hold for Shift (uppercase & symbols)
  - **`Y` Button:** Enter
  - **`LT + Y`:** Dismiss the keyboard
  - Also still supports optional Windows Touch Keyboard (`TabTip.exe`) and Classic OSK (`osk.exe`) modes in Settings.
- **Check for Updates & About Page:** Checks `https://api.github.com/repos/adityasriv2317/FlowMapper/releases/latest` asynchronously using native Windows `WinHTTP` — available in both **Settings** and **About & Updates**, with direct links to the GitHub repo, releases, installer download, and issue tracker.
- **Modern Compact Live Controls Tab:** Bento-style real-time dashboard designed to fit above the fold at 1280×860: slim 4-tile KPI strip, interactive gamepad stage with live button highlights, trigger fill meters with threshold markers, analog stick displacement, pressed/held/chord readout chips, clickable 2-column control map grid, paired analog axis/trigger bars, Auto-OSK focus monitor, 4×3 quick Windows shortcut launchpad, and compact activity feed.
- **Button Combos & Windows Shortcuts:** Full multi-button chord engine with longest-chord-first matching and automatic suppression of individual button actions while a chord fires. Includes 19 ready-to-use default combos:
  - `LB + RB` — Switch App (`Alt+Tab`)
  - `Back + Start` — Task View (`Win+Tab`)
  - `Back + A` — Start Menu (`Win`)
  - `Back + B` — Close Active App (`Alt+F4`)
  - `Back + X` — Action Center / Quick Settings (`Win+A`)
  - `Back + Y` — Toggle On-Screen Keyboard
  - `Back + D-Pad Up / Down / Left / Right` — Volume Up / Down, Previous / Next Track
  - `Start + A` — Notification Center (`Win+N`)
  - `Start + X / B` — Copy (`Ctrl+C`) / Paste (`Ctrl+V`)
  - `Start + Y` — Screenshot / Snip (`Win+Shift+S`)
  - `Start + D-Pad Left / Right` — Browser Back / Forward (`Alt+Left / Right`)
  - `LB + D-Pad Left` / `RB + D-Pad Right` — Snap Window Left / Right (`Win+Left / Right`)
  - `L3 + R3` — Toggle Mapping Pause / Resume (works even while paused!)
- **Games (Auto-Pause):** Maintain a list of games/apps so Flow Mapper automatically pauses (and releases all held synthetic keys/buttons) whenever a listed game is running, then resumes automatically when the game exits. Includes:
  - Master auto-pause toggle
  - One-click **Scan Installed Games** (Steam & Epic Games manifests)
  - Browse any `.exe` or add process names manually
  - Live `● RUNNING` status indicator per game
- **Run at Windows Startup (Minimized to Tray):** Native Settings toggle that adds/removes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Flow Mapper` with `--minimized` (and automatically upgrades legacy entries without `--minimized`), plus matching autostart task inside the installer.
- **Configure Mappings & Pointer Tuning:** Bind any button or trigger to Single Keys, Custom Key Combos (`Ctrl/Shift/Alt/Win + Key`), Mouse Buttons, Scroll directions, or 55+ built-in Windows/window/editing/browser/media system shortcuts. Includes dual live stick dead-zone visualizers, sensitivity, inner/outer radial dead zones, scroll speed, trigger press threshold, acceleration curve exponent, and X/Y inversion.
- **Profiles & Safety:** Named profiles in `%APPDATA%\FlowMapper\profiles\` (schema v3 with automatic migration from `%APPDATA%\InputBeams` and v1/v2 configs), import/export JSON, emergency Pause/Resume header button & combo, and guaranteed synthetic key/mouse release.
- **Self-Contained Installer & Custom Icon:** Multi-size transparent squircle icon (`assets/app.ico`, `assets/icon.png`) embedded in `flow_mapper.exe` and the TitleBar, plus an Inno Setup 6 installer (`dist/FlowMapper-Setup-0.4.1.exe`) bundling the private Windows App Runtime.

## Build & Run

From a Visual Studio Developer Prompt (or after calling `vcvars64.bat`):

```powershell
# Run unit tests and fast framework-dependent dev build (requires Windows App Runtime 2.x)
cargo test
cargo run

# Build self-contained release binary (stages private Windows App Runtime beside flow_mapper.exe)
cargo build --release --features self-contained

# Build Windows installer (requires Inno Setup 6)
powershell -ExecutionPolicy Bypass -File installer\build_installer.ps1
```

## Known Limitations

- Only XInput controllers are supported; Guide button (standard XInput), Touchpad, and Gyroscope remain unavailable/planned.
- Windows UIPI prevents `SendInput` from controlling elevated (Administrator) windows or secure desktops.
- `windows-reactor` is a Microsoft preview crate; public APIs may evolve in future minor releases.

## License

This project is licensed under the [MIT License](LICENSE).
