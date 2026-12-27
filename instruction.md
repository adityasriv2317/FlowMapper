# Flow Mapper — Agent Instructions & Project Reference

**Project:** Flow Mapper (formerly InputBeams)  
**Crate / Binary:** `flow_mapper` (`flow_mapper.exe`)  
**Current Version:** `0.4.0` (schema version `3`)  
**Platform:** Windows 11 desktop (x64, Rust edition `2024`)  
**UI Framework:** Native WinUI 3 via `windows-reactor` `0.101.0` (pure Rust, no XAML, Mica backdrop)  
**Repository:** https://github.com/adityasriv2317/FlowMapper  

Treat this document as the working source of truth for AI coding agents operating in this repository. Keep it in sync when modules, schemas, versions, or build steps change.

---

## 1. Working Rules

1. **Inspect before changing.** Read the relevant source files, `Cargo.toml`, and `git status` before making edits. Do not recreate or reorganize existing modules without approval.
2. **Work in small, buildable increments.** Make one coherent change at a time, then run `cargo test` and build as appropriate.
3. **Do not fabricate APIs.** `windows-reactor` (`0.101.0`) is a preview crate and `windows` (`0.62`) APIs evolve across versions—verify exact signatures against crate sources/docs before using them.
4. **Preserve user assets.** Do not replace or discard `assets/app.ico` or `assets/icon.png` without permission.
5. **Keep UI separated from low-level I/O.** `src/ui/` must never perform XInput polling, `SendInput` injection, UI Automation polling, WinHTTP requests, or ToolHelp process scanning directly. Route all background work through services/workers with clean cancellation.
6. **Maintain input safety.**
   - Never block the UI thread.
   - Track all held synthetic keys/mouse buttons and release them on button release, chord consumption, controller disconnect, manual pause, game auto-pause, config swap (`Apply`), and shutdown (`Drop`).
   - Keep `ToggleMappingPause` combos (default `L3 + R3`) active even while paused so users can recover with a gamepad.
   - Do not bypass Windows UIPI, elevate to Administrator, or swallow unrelated global input.
7. **Keep configuration changes reversible & atomic.** Edits modify `draft` inside `ApplicationState`; `Apply` validates and activates them; `Save` / `Load` persist or import JSON via atomic temp-file-and-rename writes.
8. **Be honest about capabilities and verification.** Mark unsupported features (Guide button on standard XInput, Touchpad, Gyroscope) clearly. Do not claim runtime/hardware testing that was not performed.
9. **Keep version metadata synchronized.** When bumping the release version, update:
   - `Cargo.toml` (`package.version`)
   - `assets/app.rc` (`FILEVERSION`, `PRODUCTVERSION`, `FileVersion`, `ProductVersion`)
   - `installer/FlowMapper.iss` (`#define AppVersion`)
   - `README.md` (title and installer filename)
   - `docs/ARCHITECTURE.md` and this file
10. **Ask before destructive operations**, new dependencies, licensing changes, or broad refactors.

---

## 2. Architecture & Repository Layout

```text
FlowMapper/
├── Cargo.toml                  # Package metadata (flow_mapper v0.4.0, edition 2024, self-contained feature)
├── Cargo.lock
├── build.rs                    # Compiles assets/app.rc via rc.exe; runs windows_reactor_setup when self-contained
├── README.md                   # User-facing overview and build commands
├── instruction.md              # This agent instruction & reference document
├── .gitignore                  # Ignores /target/, *.pdb, /dist/, OS/IDE noise
├── assets/
│   ├── app.ico                 # Multi-size app icon (exe resource, installer icon, runtime icon)
│   ├── app.rc                  # Win32 ICON + VERSIONINFO resource script
│   └── icon.png                # Embedded into UI via include_bytes!("../../assets/icon.png")
├── docs/
│   ├── ARCHITECTURE.md         # Layering & safety summary
│   └── DECISIONS.md            # ADRs (ADR-001 through ADR-005)
├── installer/
│   ├── build_installer.ps1     # Stages target/release + Windows App Runtime into dist/staging, runs ISCC
│   └── FlowMapper.iss          # Inno Setup 6 script producing dist/FlowMapper-Setup-<ver>.exe
├── dist/                       # Gitignored installer output (keep only current release installer)
├── target/                     # Gitignored Cargo build artifacts
└── src/
    ├── main.rs                 # Entry point; parses --minimized/--tray/--autostart and runs App::run_application::<FlowMapperShell>
    ├── app/mod.rs              # ApplicationState: draft vs active config, undo stack, profiles, settings
    ├── configuration/mod.rs    # Schema v3 JSON persistence, AppSettings (incl. minimize_to_tray_on_close), AppConfig, legacy InputBeams migration
    ├── controller/
    │   ├── mod.rs              # Module exports
    │   ├── device.rs           # ControllerBackend trait & DeviceInfo
    │   ├── state.rs            # ControlId, StickId, StickMode, PointerSettings, dead-zone & velocity math
    │   └── backend/
    │       ├── mod.rs
    │       └── xinput.rs       # XInput controller backend
    ├── diagnostics/mod.rs      # tracing-subscriber initialization (init_tracing)
    ├── game_guard/mod.rs       # Win32 ToolHelp process scanner + Steam/Epic manifest game discovery
    ├── input_output/mod.rs     # Win32 SendInput sink, held-input release tracking, Unicode text & key combos
    ├── mapping/mod.rs          # KeyCode, KeyModifiers, MouseButton, ScrollDirection, SystemAction, ButtonCombo, chord-aware MappingEvaluator
    ├── osk/
    │   ├── mod.rs              # OskConfig, OskKeyboardKind, UI Automation focus monitor, ITipInvocation/osk.exe launcher
    │   └── keyboard_window.rs  # Built-in non-activating floating ControllerKeyboardWindow (GDI overlay; D-Pad + mouse drag/click)
    ├── services/mod.rs         # ControllerService background worker (60–500 Hz polling, chords, game guard, OSK typing mode, LiveSnapshot)
    ├── startup/mod.rs          # HKCU\Software\Microsoft\Windows\CurrentVersion\Run toggle (--minimized startup launch & upgrade)
    ├── updater/mod.rs          # Background GitHub Releases checker via WinHTTP + ShellExecuteW link opener
    └── ui/
        ├── mod.rs              # FlowMapperShell (Application + NotifyIcon tray) & FlowMapperApp window component, NavigationView, TitleBar, ContentDialogs
        ├── palette.rs          # Theme-aware colors, APP_ICON_PNG bytes, reusable card/pill helpers
        ├── gamepad.rs          # Scalable native Canvas gamepad preview & live stick dead-zone visualizers
        ├── live_view.rs        # Compact bento-style Live Controls dashboard, paired axis meters, clickable control map, OSK monitor, quick shortcuts, activity feed
        └── pages.rs            # Configure, Combos, Pointer & Sticks, Profiles, Devices, Games, Settings, About & Updates
```

### Key Architectural Decisions

See [docs/DECISIONS.md](docs/DECISIONS.md) for full ADRs:
- **UI:** `windows-reactor` (`0.101.0`) declarative MVU components backed by native WinUI 3 (`NavigationView`, `TitleBar`, `ContentDialog`, Mica backdrop).
- **Controller backend:** XInput behind `ControllerBackend`. Keep backend-independent state normalization in `src/controller/state.rs`.
- **Input injection:** Win32 `SendInput` with explicit held-state tracking and guaranteed release on exit/disconnect/pause/swap.
- **On-Screen Keyboard:** Three modes selectable in Settings:
  1. `ControllerKeyboard` (default) — built-in non-activating Win32 GDI overlay (`src/osk/keyboard_window.rs`) navigated with D-Pad, `A` (type), `B` (backspace), `LT` (Shift), `Y` (Enter), `LT + Y` (dismiss), AND fully mouse draggable (remembered position clamped to screen bounds) & clickable with hover/press feedback and header `✕` close button.
  2. `TouchKeyboard` — Windows `TabTip.exe` via COM `ITipInvocation` (with `ShellExecuteW` fallback).
  3. `ClassicOsk` — `osk.exe`.
  - Auto-open monitors desktop focus via COM `IUIAutomation` on a background thread.
- **System tray shell:** `FlowMapperShell` (`windows_reactor::Application`) owns `ControllerService`, shared state, and the `NotifyIcon` tray icon/menu so closing the window can minimize cleanly to the tray (controlled by `AppSettings::minimize_to_tray_on_close`) and startup launches (`--minimized`) begin silently in the tray.
- **Multi-button chords:** `MappingEvaluator` evaluates `ButtonCombo` entries longest-first and suppresses single-button actions for controls consumed by an active chord.
- **Game auto-pause:** `src/game_guard/` polls running processes via Win32 ToolHelp and pauses mapping (releasing held inputs) while any enabled `GameRule` executable is running, then resumes on exit.
- **Update checker:** `src/updater/` checks `https://api.github.com/repos/adityasriv2317/FlowMapper/releases/latest` asynchronously using WinHTTP.
- **Persistence:** JSON schema v3 under `%APPDATA%\FlowMapper\` (with automatic migration from legacy `%APPDATA%\InputBeams\`, and backward compatibility with older schema versions). Settings (`AppSettings`) are stored separately from mapping profiles (`AppConfig`).

---

## 3. UI Navigation Pages

Sidebar tags in `src/ui/mod.rs`:
- `live` — Live Controls (`src/ui/live_view.rs`)
- `configure` — Configure mappings (`build_configure_page`)
- `combos` — Combos & Shortcuts (`build_combos_page`)
- `games` — Games (Auto-Pause) (`build_games_page`)
- `pointer` — Pointer & Sticks (`build_pointer_page`)
- `profiles` — Profiles (`build_profiles_page`)
- `devices` — Devices & Test (`build_devices_page`)
- `about` — About & Updates (`build_about_page`)
- `settings` — Settings (`build_settings_page`)

---

## 4. Build, Test & Packaging Commands

Run from a Visual Studio Developer Prompt (or after calling `vcvars64.bat`) so `rc.exe` and MSVC tools are on `PATH`:

```powershell
# Unit tests (core logic runs without WinUI window creation)
cargo test

# Fast framework-dependent dev build & run (requires Windows App Runtime 2.x)
cargo run

# Self-contained release build (stages private Windows App Runtime beside flow_mapper.exe)
cargo build --release --features self-contained

# Build Windows installer (requires Inno Setup 6 / ISCC.exe)
powershell -ExecutionPolicy Bypass -File installer\build_installer.ps1
```

### Workspace Hygiene Notes

- This repo lives inside **OneDrive** — avoid leaving stale debug builds (e.g., old crate names) or old `dist/staging/` trees around, as they bloat sync traffic by gigabytes.
- `installer/build_installer.ps1` deletes and recreates `dist/staging/` on every run, so `dist/staging/` can be removed after the installer `.exe` is built.
- Keep only the current release installer (`dist/FlowMapper-Setup-<version>.exe`) in `dist/`.
- Remember that `Cargo.toml` defines `windows-reactor-setup` as an optional build dependency enabled only by `--features self-contained`.
- `assets/app.ico` and `assets/icon.png` are both actively used; do not remove either.

---

## 5. Known Limitations & Non-Goals

- **XInput only** — non-XInput (DirectInput/Raw Input) gamepads are not yet supported.
- **Unavailable controls on standard XInput** — Guide button, Touchpad, and Gyroscope remain labeled unavailable/planned.
- **UIPI restriction** — `SendInput` cannot drive elevated (Administrator) windows or secure desktops while Flow Mapper runs at standard user integrity level.
- **`windows-reactor` preview status** — API adjustments may be needed when upgrading past `0.101.0`.
- **Legacy migration** — Keep `%APPDATA%\InputBeams` migration in `src/configuration/mod.rs` until existing users have migrated.

---

## 6. Verification Checklist for Agent Tasks

Before reporting a task complete:
1. Summarize what changed and list modified/created/deleted files.
2. State exact build and test commands run and report pass/fail results honestly.
3. Note any manual verification still required (especially physical controller input, OSK focus handling, or visual UI checks).
4. Mention known limitations or follow-ups (for example, any stale docs/comments spotted outside task scope).
