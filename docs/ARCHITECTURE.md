# Flow Mapper — Architecture Overview (v0.3.0)

Flow Mapper separates native WinUI 3 UI presentation from low-level controller polling, chord evaluation, automatic On-Screen Keyboard monitoring, game auto-pause detection, and input injection.

## Layering

```text
src/ui/ (windows-reactor native WinUI 3)
  ├── mod.rs        Main FlowMapperApp component, NavigationView, TitleBar, ContentDialogs
  ├── palette.rs    Theme-aware colors, embedded icon bytes, reusable card/pill helpers
  ├── gamepad.rs    Scalable native Canvas live gamepad preview & dual stick visualizers
  ├── live_view.rs  Dynamic real-time controls tab, activity feed, OSK monitor, quick shortcuts
  └── pages.rs      Configure, Combos, Games (Auto-Pause), Pointer & Sticks, Profiles, Devices, Settings
          ▲
          │ 30 Hz live snapshot polling + typed Component Messages
          ▼
src/app/            Application coordinator (draft vs active config, undo, combos, profiles)
src/startup/        HKCU Run registry helper for Run at Windows Startup
src/game_guard/     Win32 ToolHelp process scanner + Steam/Epic manifest discovery
src/services/       Background worker thread (60–500 Hz polling, chord engine, game guard, telemetry)
  ├── controller/   Canonical state, radial dead zones, pointer curves, XInput backend
  ├── mapping/      KeyCode, KeyModifiers, SystemAction, ButtonCombo, chord-aware MappingEvaluator
  ├── input_output/ Win32 SendInput sink + held-key release tracker + one-shot combo emitter
  ├── osk/          UI Automation focus monitor + COM ITipInvocation / osk.exe launcher
  └── configuration/ Versioned JSON schema (v3, migrates v0/v1/v2 & legacy InputBeams folder)
```

## Safety Guarantees

1. **No UI-thread blocking:** XInput polling, `SendInput` injection, UI Automation focus monitoring, and process scanning run on dedicated background threads with `AtomicBool` cancellation.
2. **Guaranteed synthetic release:** Held keys and mouse buttons are tracked in a `BTreeSet` and released on button release, chord consumption, controller disconnect, manual pause, game auto-pause, configuration replacement (`Apply`), and shutdown (`Drop`).
3. **Always-available resume combo:** `ToggleMappingPause` combos (default `L3 + R3`) are evaluated even while paused so users can resume from a gamepad.
4. **Atomic persistence:** All profile and settings saves write to a sibling temp file and rename over the target.
