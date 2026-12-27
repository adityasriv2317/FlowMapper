# Flow Mapper — Architecture Overview (v0.4.0)

Flow Mapper separates native WinUI 3 UI presentation and system tray shell management from low-level controller polling, chord evaluation, automatic On-Screen Keyboard monitoring, game auto-pause detection, update checking, and input injection.

## Layering

```text
src/ui/ (windows-reactor native WinUI 3)
  ├── mod.rs        FlowMapperShell (Application + NotifyIcon tray menu) & FlowMapperApp (reopenable Window component, NavigationView, TitleBar, ContentDialogs)
  ├── palette.rs    Theme-aware colors, embedded icon bytes, reusable card/pill helpers
  ├── gamepad.rs    Scalable native Canvas live gamepad preview & dual stick visualizers
  ├── live_view.rs  Compact bento-style Live Controls dashboard, paired axis meters, clickable control map, OSK monitor, quick shortcuts, activity feed
  └── pages.rs      Configure, Combos, Games (Auto-Pause), Pointer & Sticks, Profiles, Devices, Settings, About & Updates
          ▲
          │ SharedAppState (Rc<RefCell>) + 30 Hz live snapshot polling + typed Component/Shell Messages
          ▼
src/app/            Application coordinator (draft vs active config, undo, combos, profiles)
src/startup/        HKCU Run registry helper (--minimized startup launch & legacy entry upgrade)
src/updater/        Background GitHub Releases checker via WinHTTP + ShellExecuteW link opener
src/game_guard/     Win32 ToolHelp process scanner + Steam/Epic manifest discovery
src/services/       Background worker thread (60–500 Hz polling, chord engine, game guard, OSK typing mode, telemetry)
  ├── controller/   Canonical state, radial dead zones, pointer curves, XInput backend
  ├── mapping/      KeyCode, KeyModifiers, SystemAction, ButtonCombo, chord-aware MappingEvaluator
  ├── input_output/ Win32 SendInput sink + held-key release tracker + Unicode/combo emitter
  ├── osk/
  │   ├── mod.rs            UI Automation focus monitor + COM ITipInvocation / osk.exe launcher
  │   └── keyboard_window.rs Non-activating floating GDI overlay (mouse draggable + clickable + D-Pad typing mode)
  └── configuration/ Versioned JSON schema (v3, migrates v0/v1/v2 & legacy InputBeams folder, AppSettings with minimize_to_tray_on_close)
```

## Lifecycle & System Tray

- `main.rs` parses `--minimized` / `--tray` / `--autostart` and starts `App::run_application::<FlowMapperShell>(FlowMapperLaunchInput { start_minimized })`.
- `FlowMapperShell` owns the persistent `ControllerService`, `ApplicationState`, `UpdateChecker`, and `NotifyIcon`. Because the controller service lives above the window, closing the window stops the 30 Hz UI timer cleanly while polling, chords, game auto-pause, and OSK monitoring continue uninterrupted in the background.
- When **Minimize to tray when closed** is enabled (`AppSettings::minimize_to_tray_on_close`, default `true`), closing the window leaves Flow Mapper running in the system tray; disabling it exits cleanly when the window closes. Left-clicking the tray icon or selecting **Open Flow Mapper** reopens the window with all state preserved.
- Auto-run on startup registers `"<exe>" --minimized` so Flow Mapper starts silently in the system tray at Windows sign-in.

## Safety Guarantees

1. **No UI-thread blocking:** XInput polling, `SendInput` injection, UI Automation focus monitoring, WinHTTP update checks, and process scanning run on dedicated background threads with clean cancellation.
2. **Guaranteed synthetic release:** Held keys and mouse buttons are tracked in a `BTreeSet` and released on button release, chord consumption, controller disconnect, manual pause, game auto-pause, configuration replacement (`Apply`), and shutdown (`Drop`).
3. **Always-available resume combo:** `ToggleMappingPause` combos (default `L3 + R3`) are evaluated even while paused so users can resume from a gamepad.
4. **Non-activating floating keyboard:** `ControllerKeyboardWindow` uses `WS_EX_NOACTIVATE` + `MA_NOACTIVATE` + manual `SetCapture` dragging so both controller typing and mouse clicking/dragging never steal focus from the target text field.
5. **Atomic persistence:** All profile and settings saves write to a sibling temp file and rename over the target.
