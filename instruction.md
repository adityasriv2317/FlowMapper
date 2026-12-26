# InputBeams --- Agent-Readable Project Specification

**Document type:** Product requirements + technical architecture +
implementation plan\
**Project:** InputBeams\
**Target platform:** Windows 11 desktop (Windows 10 compatibility is
optional and must not block the first release)\
**Primary language:** Rust\
**UI direction:** Native Windows UI using WinUI 3\
**Status:** Foundational specification; several product decisions are
explicitly marked as open questions.

------------------------------------------------------------------------

## 0. Instructions to the AI coding agent

You are the implementation agent for InputBeams. Treat this document as
the project's source of truth unless the user explicitly changes a
requirement.

### Working rules

1.  **Inspect before changing.** At the start of a task, inspect the
    repository, existing code, build configuration, assets, and current
    architecture. Do not overwrite or recreate an existing project
    structure without explaining why.
2.  **Work in small, buildable increments.** Make one coherent change at
    a time. Build and run tests after each meaningful increment.
3.  **Do not fabricate APIs.** Verify current crate/API names and
    Windows API availability against official documentation or the crate
    source before using them.
4.  **Preserve user assets.** Never redraw, replace, simplify, or
    discard the user's controller vector without permission. Keep the
    original source asset in the repository.
5.  **Do not silently change the design.** Match the established layout
    and visual intent. If a detail is missing, use a conservative
    placeholder and record the question.
6.  **Separate UI from input logic.** The UI must never own low-level
    controller polling, mouse injection, or keyboard injection logic.
7.  **Keep input handling safe.** Avoid blocking the UI thread,
    uncontrolled polling loops, stuck keys/buttons, and input injection
    after shutdown.
8.  **Do not claim support that has not been implemented and tested.**
    Mark unsupported controller types, mappings, and features clearly.
9.  **Maintain an implementation log.** At the end of each task, report
    files changed, behavior added, build/test results, known
    limitations, and the next recommended task.
10. **Ask before destructive operations**, dependency/licensing changes,
    broad refactors, or changes that discard user data.

### First task for the agent

Before implementing features: - inspect the repository and report its
current state; - identify the Rust toolchain, target architecture, UI
framework, and Windows SDK/runtime prerequisites; - determine whether a
project already exists or must be scaffolded; - verify the current
maturity and API surface of the Rust-to-WinUI approach described
below; - propose a short, staged implementation plan; - do not begin a
large rewrite before the user approves the plan.

------------------------------------------------------------------------

## 1. Product vision

InputBeams is a Windows desktop application that lets a user use a game
controller to operate desktop mouse and keyboard actions.

The application should provide: - automatic detection of connected game
controllers; - configurable mapping from controller buttons and axes to
keyboard and mouse actions; - a visual, live controller preview; -
pointer behavior controls such as sensitivity and axis inversion; -
configuration management, including save/load and reset; - a modern
Windows 11 interface with clear feedback and predictable settings
behavior.

The intended experience is similar in broad purpose to
controller-to-mouse utilities such as Gopher360, but with a more visual
configuration workflow and a custom controller preview.

**Important:** Do not assume feature parity with any third-party
product. Implement only the features specified here and those later
approved by the user.

## 2. Product goals and non-goals

### Goals

-   Make controller-to-desktop mapping understandable without requiring
    users to edit configuration files.
-   Make the currently selected controller and its live input state
    visible.
-   Allow users to customize mappings and pointer behavior.
-   Keep configuration changes reversible until explicitly applied.
-   Persist user configurations reliably.
-   Keep the application responsive while reading controller state and
    injecting input.
-   Use Rust for application logic and input processing.

### Initial non-goals

Unless separately approved, the first release does not need: - cloud
synchronization; - user accounts; - online sharing of profiles; -
per-game automatic profile switching; - macro recording/playback; -
gyro-based pointer control; - Game Bar/Xbox Widget integration; - a
plugin marketplace; - telemetry or analytics.

These may be future extensions. Do not build speculative infrastructure
for them in the MVP.

------------------------------------------------------------------------

## 3. Platform and technology direction

### 3.1 Preferred direction

The desired result is a genuinely Windows-native desktop experience, not
a web page packaged as an app.

Investigate **Rust-hosted WinUI 3** first. The `windows-rs` ecosystem
now documents `windows-reactor`, a Rust declarative UI library backed by
WinUI 3. However, its documentation describes the API as preview and
subject to change. The agent must verify its current status, supported
controls, accessibility, packaging, and production suitability before
committing the project to it.

Useful references: - Microsoft WinUI 3 overview:
https://learn.microsoft.com/windows/apps/winui/ - Rust for Windows:
https://learn.microsoft.com/windows/dev-environment/rust/rust-for-windows -
windows-rs repository: https://github.com/microsoft/windows-rs -
windows-reactor crate:
https://docs.rs/windows-reactor/latest/windows_reactor/

### 3.2 Architecture decision gate

Before building the full UI, create a small technical spike that
proves: 1. a Rust executable can create a WinUI 3 window; 2. it can
display a navigation shell and standard controls; 3. it can render a
custom controller vector or equivalent custom-drawn visual; 4. it can
receive UI events and update state; 5. it can build and package on a
clean Windows development environment.

If `windows-reactor` is not sufficiently mature or cannot meet a
required WinUI capability, present options to the user before
proceeding. Preferred fallback order:

1.  **WinUI 3 frontend + Rust core**, using a small, explicit interop
    boundary (for example, a C ABI library or a thin C#/C++ host). This
    retains the strongest Windows-native UI fidelity while keeping core
    logic in Rust.
2.  **Slint + Rust**, if the user accepts a custom-rendered UI rather
    than WinUI 3 controls. Slint compiles declarative `.slint` UI to
    native code, but its rendering model should not be described as
    equivalent to WinUI 3's native control stack.

Do not silently substitute Tauri, Electron, or a browser-based UI. They
are not the intended native Windows direction.

### 3.3 Rust responsibilities

Rust should own: - controller discovery and device abstraction; -
controller polling/event processing; - input normalization and dead-zone
handling; - mapping evaluation; - mouse and keyboard output; -
configuration models, validation, serialization, and persistence; -
application services and background tasks; - logging and diagnostics.

The UI layer should own: - window and page layout; - navigation; -
visual state and user interaction; - displaying controller status and
settings; - forwarding user commands to application services.

### 3.4 Candidate Windows APIs and crates

The agent must verify current support and choose the smallest reliable
set: - `windows` / `windows-rs` for Windows API bindings; -
Windows.Gaming.Input for supported controller discovery and reading,
where appropriate; - XInput for Xbox-compatible controllers where
needed; - Win32 `SendInput` for mouse/keyboard injection, subject to
Windows security and integrity-level constraints; - `serde` for
serialization; - `serde_json` for an initial human-readable
configuration format; - `thiserror` or an equivalent for typed errors; -
`tracing` for structured diagnostics.

Do not add all candidate dependencies automatically. Select and document
the actual APIs after a proof of concept. Avoid maintaining two
competing controller backends unless a real compatibility requirement
justifies it.

------------------------------------------------------------------------

## 4. User experience and application structure

### 4.1 Main application shell

The application should have a modern Windows 11 visual language: - clear
page hierarchy; - consistent spacing and alignment; - restrained use of
accent color; - readable labels and helper text; - keyboard
accessibility; - responsive layout; - a vertical scrollbar positioned at
the far-right edge of the app content/window, not trapped inside an
unintended nested panel; - page margins and content spacing that remain
consistent.

Do not introduce decorative UI that competes with the controller preview
or mapping workflow.

### 4.2 Configuration page

The Configuration page is the primary workspace and the most important
initial screen.

The established layout has two main regions:

**Left region --- Input mapping** - groups of controller controls; -
each control can be selected to edit its action mapping; - a top-level
command area for editing shortcuts, Undo, and Apply; - an Xbox
Widget/Game Bar toggle was discussed in the earlier design, but treat it
as a future/optional integration until explicitly approved.

**Right region --- Live preview and tweaks** - the custom gamepad
preview; - advanced pointer settings below the preview; - configuration
utility actions.

Use a responsive grid or equivalent layout so both regions remain usable
at typical desktop window sizes. Avoid fixed dimensions that cause
clipping at smaller supported window sizes.

### 4.3 Mapping groups

The mapping editor should organize controls into recognizable groups:

-   **Shoulder and system controls:** LB, RB, LT, RT, Back, Start,
    Home/Guide, and Touchpad where the controller exposes them.
-   **Left stick:** directional axis movement and L3 click.
-   **Right stick:** directional axis movement and R3 click.
-   **Face buttons:** A, B, X, Y (or equivalent semantic positions for
    other controller families).
-   **D-pad:** Up, Down, Left, Right.

Controller-specific controls must be represented as optional
capabilities. Do not show a control as available when the selected
device does not expose it.

### 4.4 Mapping editor behavior

Selecting a control opens a focused editor for assigning an action. The
initial action model should support: - keyboard key; - mouse button; -
mouse movement/axis behavior where appropriate; - unassigned/disabled.

The UI must show the current assignment and allow the user to cancel or
confirm an edit. Avoid capturing arbitrary keyboard input globally while
the user is not actively in a binding-capture interaction.

Do not implement macros until specified.

### 4.5 Live gamepad preview

The live preview is a core product feature, not a static decoration.

Requirements: - display a recognizable controller vector based on the
user's supplied artwork; - reflect button presses visually in near real
time; - reflect stick/trigger movement where the source artwork and
device data make that meaningful; - distinguish normal, hovered/selected
(if applicable), and pressed states; - remain correctly scaled without
distorting the controller; - expose semantic control identifiers so
preview elements can be linked to mapping entries.

The controller artwork was originally created as SVG and exported into
WPF-style XAML containing constructs such as `DrawingGroup`,
`GeometryDrawing`, `VisualBrush`, and `DrawingImage`. These WPF
constructs are not directly supported by WinUI 3. The user began
converting the vector into a WinUI-compatible representation and created
a `GamePadControl` component.

**Asset migration requirements:** - preserve the original SVG/WPF export
as a source/reference asset; - convert geometry into supported UI/vector
primitives or a custom drawing representation; - split independently
interactive parts into named components or paths; - do not use
`VisualBrush` as though it were available in WinUI 3; - do not replace a
live vector with a static raster image unless the user approves that
compromise; - do not claim a WPF-to-WinUI conversion is lossless until
geometry, transforms, fills, strokes, clipping, and scaling have been
visually compared.

Suggested semantic identifiers (adapt to the actual artwork): `DPad`,
`DPadUp`, `DPadDown`, `DPadLeft`, `DPadRight`, `LeftStick`,
`LeftStickClick`, `RightStick`, `RightStickClick`, `FaceA`, `FaceB`,
`FaceX`, `FaceY`, `LB`, `RB`, `LT`, `RT`, `Back`, `Start`, `Guide`,
`Touchpad`.

The exact shape grouping and available controls must be derived from the
supplied asset and target controller capabilities, not guessed.

### 4.6 Advanced settings

The established design includes: - **Enable pointer acceleration**
checkbox; - **Invert X axis** checkbox; - **Invert Y axis** checkbox; -
**Use gyroscope as pointer** checkbox, but keep disabled or marked
planned until a supported gyro data path is implemented; - **Pointer
sensitivity** slider with a live numeric value; - **Reset** action for
advanced settings.

The sensitivity range, default value, acceleration curve, and dead-zone
values have not yet been specified. Choose safe provisional defaults
only after testing, and make them easy to change. Document them as
provisional rather than treating them as user-approved design decisions.

### 4.7 Configuration actions

The design includes: - **Auto:** apply recommended default
mappings/settings; - **Save:** persist/export the current
configuration; - **Load:** import a configuration; - **Clear:** clear
mappings after confirmation; - **Undo:** revert uncommitted edits; -
**Apply:** commit the pending configuration.

Clarify the semantics: - editing changes a draft configuration; - Undo
reverts the draft to its last committed state (or the previous edit if
an explicit undo stack is implemented); - Apply validates and activates
the draft; - Save persists a configuration to disk; - Load validates a
file and loads it into the draft, requiring Apply before activation
unless the user explicitly chooses otherwise; - Clear should be undoable
before Apply and must require confirmation if it would remove many
mappings.

Do not conflate Apply and Save.

------------------------------------------------------------------------

## 5. Input processing architecture

Use a pipeline with explicit stages:

1.  **Device discovery** --- enumerate connected controllers and detect
    connection changes.
2.  **Device selection** --- identify the active controller; define
    behavior when multiple controllers are connected.
3.  **Raw input acquisition** --- read buttons, triggers, and axes on a
    background worker.
4.  **Normalization** --- convert backend-specific values into a common
    representation.
5.  **Filtering** --- apply dead zones, axis inversion, sensitivity, and
    optional acceleration.
6.  **Mapping evaluation** --- translate normalized controller state
    into configured actions.
7.  **Output generation** --- emit mouse/keyboard events.
8.  **UI state publication** --- publish a throttled snapshot for the
    live preview and status UI.

### 5.1 Canonical controller state

Create a backend-independent data model, conceptually containing: -
device identifier and display name; - connection state; - button
states; - left/right stick X/Y values normalized to a documented
range; - trigger values normalized to a documented range; - timestamp or
sequence number.

Use a consistent coordinate convention. For example, document whether
positive Y means up or down. Normalize once at the backend boundary.

### 5.2 Polling and responsiveness

-   Never poll on the UI thread.
-   Use cancellation-aware background tasks.
-   Avoid busy-wait loops.
-   Choose a polling/update rate based on measured latency and CPU use.
-   Throttle UI preview updates independently from input processing.
-   Ensure disconnects and shutdown cancel workers cleanly.
-   On disconnect, release any synthetic keys/buttons that may be held.

### 5.3 Mapping engine

Represent mappings as typed data, not UI labels or ad hoc string
comparisons.

The engine should support: - one controller input to one output action
initially; - explicit unassigned mappings; - conflict detection or clear
documented handling for duplicate outputs; - deterministic evaluation; -
safe release behavior when a physical control is released; - validation
before a configuration is applied.

Keep the mapping engine independent of the UI framework so it can be
unit tested.

### 5.4 Mouse and keyboard injection

Use a Windows-supported input injection API after verifying the correct
Rust bindings and behavior.

Requirements: - inject only actions requested by the active mapping; -
track key/button down state so releases are always sent; - release all
synthetic inputs on controller disconnect, app shutdown, mapping
replacement, or emergency stop; - do not swallow or globally intercept
user input unnecessarily; - document limitations when elevated
applications or secure desktops reject injected input; - provide a clear
way to stop controller-driven input if a mapping behaves unexpectedly.

Do not attempt to bypass Windows security boundaries.

------------------------------------------------------------------------

## 6. Configuration model and persistence

Use a versioned configuration schema. JSON is suitable for the first
implementation because it is inspectable and easy to export.

Conceptual model:

``` json
{
  "schema_version": 1,
  "profile_name": "Default",
  "controller": {
    "preferred_device_id": null
  },
  "pointer": {
    "sensitivity": 1.0,
    "invert_x": false,
    "invert_y": false,
    "acceleration_enabled": false,
    "gyro_enabled": false
  },
  "mappings": {
    "FaceA": { "kind": "keyboard", "key": "Space" },
    "FaceB": { "kind": "mouse_button", "button": "Right" },
    "DPadUp": { "kind": "keyboard", "key": "Up" }
  }
}
```

This is an illustrative schema, not a final API contract. The agent must
create typed Rust structs/enums and validate values. Do not serialize
arbitrary UI text as executable actions.

Persistence requirements: - store the active user configuration in an
appropriate per-user application data directory; - support import/export
through file pickers; - validate schema version and mapping values on
load; - preserve or safely migrate older versions; - avoid overwriting a
valid configuration until the new file has been written successfully; -
create a default configuration on first launch; - do not store personal
data that is not required.

------------------------------------------------------------------------

## 7. State management and application services

Use a clear separation between: - **UI state:** selected page, selected
controller control, open dialogs, slider display values; - **draft
configuration:** editable but not yet applied; - **active
configuration:** currently driving the input engine; - **runtime
state:** connected device, live button/axis values, errors, worker
status.

Recommended service boundaries: - `ControllerService` -
`InputMappingService` - `InputOutputService` - `ConfigurationService` -
`ApplicationState` or equivalent coordinator.

Names may change to fit the chosen architecture, but responsibilities
must remain separated.

All long-running work must be asynchronous/background work with explicit
cancellation. Communicate with the UI through a safe message/state
mechanism supported by the selected UI framework.

------------------------------------------------------------------------

## 8. Suggested repository organization

Adapt to the actual UI framework and existing repository. Do not force
this structure if the framework requires a different entry point.

``` text
InputBeams/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── docs/
│   ├── PROJECT_SPEC.md
│   ├── ARCHITECTURE.md
│   └── DECISIONS.md
├── assets/
│   ├── controller/
│   │   ├── original/
│   │   └── converted/
│   └── icons/
├── src/
│   ├── main.rs
│   ├── app/
│   ├── controller/
│   │   ├── mod.rs
│   │   ├── device.rs
│   │   ├── state.rs
│   │   └── backend/
│   ├── mapping/
│   ├── input_output/
│   ├── configuration/
│   ├── services/
│   └── diagnostics/
├── ui/
│   ├── shell/
│   ├── pages/
│   ├── components/
│   │   └── gamepad/
│   └── theme/
└── tests/
    ├── mapping/
    ├── configuration/
    └── input_processing/
```

If the UI framework uses a different file format or directory
convention, follow that framework while preserving the logical
boundaries.

------------------------------------------------------------------------

## 9. Visual design requirements

The visual design should follow the already established InputBeams
direction: - Windows 11-inspired native desktop appearance; - clean,
restrained, functional styling; - consistent page margins and spacing; -
vertical scrolling at the far-right edge of the application content; -
mapping controls on the left and preview/settings on the right; - clear
hierarchy between page title, section title, helper text, and
controls; - consistent sizing for related action buttons; - no
unnecessary gradients, excessive shadows, or decorative clutter.

The gamepad vector should remain the visual focal point of the preview
section. Its proportions must be preserved. Scale uniformly and center
it within the available preview region.

Do not invent exact colors, typography sizes, or spacing tokens if the
original project already defines them. Inspect and reuse existing design
values. If no values exist, define a small token system and document it.

------------------------------------------------------------------------

## 10. Accessibility, reliability, and safety

-   All interactive controls must be keyboard accessible.
-   Provide accessible names for custom controller controls.
-   Do not rely on color alone to communicate pressed/active states.
-   Respect Windows text scaling and reasonable window resizing.
-   Handle no-controller-connected state gracefully.
-   Handle controller disconnect/reconnect without crashing.
-   Validate imported configuration files.
-   Avoid panics in normal runtime paths.
-   Log useful diagnostics without logging sensitive user content.
-   Release synthetic input state on all exit/error paths.
-   Provide an obvious way to disable or stop active mapping.
-   Do not request administrator privileges unless a specific,
    documented feature truly requires them.

------------------------------------------------------------------------

## 11. Testing strategy

### Unit tests

-   axis normalization;
-   dead-zone processing;
-   inversion;
-   sensitivity and acceleration calculations;
-   mapping evaluation;
-   mapping validation;
-   configuration serialization/deserialization;
-   schema migration;
-   synthetic input state tracking and release logic.

### Integration tests

-   controller backend discovery where test hardware is available;
-   connect/disconnect handling;
-   configuration load/apply/save workflow;
-   UI-to-service command flow;
-   shutdown cancellation.

### Manual acceptance tests

-   launch with no controller connected;
-   connect and disconnect a supported controller;
-   press every represented button and confirm preview feedback;
-   move both sticks and triggers and confirm preview behavior;
-   change a mapping, Undo it, then Apply it;
-   Save and Load a profile;
-   import an invalid configuration and confirm a useful error;
-   verify synthetic keys/buttons are released on disconnect and app
    exit;
-   resize the window and verify no critical controls are clipped;
-   verify the scrollbar is at the far-right edge;
-   verify the controller artwork is not distorted.

Do not mark a feature complete based only on compilation. Verify
behavior.

------------------------------------------------------------------------

## 12. Phased implementation plan

### Phase 0 --- Repository and technology validation

-   inspect repository and assets;
-   verify Rust toolchain and Windows target;
-   test the proposed Rust/WinUI 3 UI framework;
-   create a minimal window and one interactive control;
-   record the architecture decision.

**Exit criteria:** a clean, repeatable build and a documented UI
technology choice.

### Phase 1 --- Application shell and visual layout

-   create the main window;
-   implement navigation/shell;
-   implement the Configuration page's two-region layout;
-   implement page margins, spacing, and far-right scrolling;
-   add placeholder states for controller status and settings.

**Exit criteria:** the UI layout is stable and matches the approved
design direction.

### Phase 2 --- Gamepad vector component

-   inspect the original vector asset;
-   preserve the source asset;
-   convert geometry and transforms to the selected UI/drawing system;
-   split interactive controls into semantic parts;
-   create the reusable `GamePadControl` equivalent;
-   test aspect-ratio preservation and resizing.

**Exit criteria:** controller is recognizable, correctly scaled, and its
individual controls can be updated independently.

### Phase 3 --- Controller detection and live preview

-   implement one controller backend;
-   detect connect/disconnect;
-   normalize input state;
-   connect state snapshots to the preview;
-   add no-device and unsupported-device states.

**Exit criteria:** physical input updates the correct preview controls
without blocking the UI.

### Phase 4 --- Mapping engine

-   define typed input/output models;
-   implement keyboard and mouse button mappings;
-   implement safe press/release transitions;
-   implement validation and conflict behavior;
-   add unit tests.

**Exit criteria:** mappings work reliably and all synthetic inputs are
released correctly.

### Phase 5 --- Pointer behavior

-   implement stick-to-pointer movement;
-   add sensitivity;
-   add X/Y inversion;
-   add optional acceleration;
-   define and test dead zones;
-   keep gyro visibly unavailable until supported.

**Exit criteria:** pointer behavior is predictable, configurable, and
tested.

### Phase 6 --- Configuration workflow

-   draft vs active configuration;
-   Undo and Apply;
-   Save and Load;
-   Auto defaults;
-   Clear with confirmation;
-   schema validation and migration.

**Exit criteria:** settings persist and invalid configurations cannot
corrupt active settings.

### Phase 7 --- Polish and release readiness

-   accessibility review;
-   keyboard navigation;
-   error and empty states;
-   performance and latency measurements;
-   packaging and clean-machine testing;
-   documentation and release checklist.

**Exit criteria:** all MVP acceptance tests pass and known limitations
are documented.

------------------------------------------------------------------------

## 13. MVP acceptance criteria

The MVP is complete only when all of the following are true:

1.  The application launches as a Windows desktop application using the
    approved native UI approach.
2.  A supported controller can be detected and its connection status
    displayed.
3.  The live gamepad preview reflects supported button and axis input.
4.  The user can configure at least keyboard and mouse-button mappings.
5.  Stick input can control pointer movement.
6.  Sensitivity and X/Y inversion work.
7.  The user can Undo and Apply configuration changes.
8.  The user can Save and Load configurations.
9.  Disconnect and shutdown reliably release all injected keys/buttons.
10. The UI remains responsive during controller input.
11. The gamepad vector retains its proportions and independently
    updateable controls.
12. The project builds reproducibly and has documented setup
    instructions.

------------------------------------------------------------------------

## 14. Open decisions --- do not silently assume

The following details require confirmation or hardware testing:

-   Which controller families must be supported in the first release?
-   Is Xbox/XInput support sufficient for the first milestone, or is
    DirectInput required immediately?
-   Should multiple controllers be supported simultaneously, or should
    the user select one active controller?
-   What exact pointer sensitivity range and default value should be
    used?
-   What dead-zone and acceleration behavior is desired?
-   Should profiles be per-controller, named user profiles, or both?
-   Should the Xbox Widget/Game Bar toggle remain in the first release?
-   Is gyro support a real requirement for the first release or only a
    future idea?
-   What is the final controller vector source file and its
    licensing/provenance?
-   Is a preview-stage Rust WinUI framework acceptable, or is a stable
    WinUI 3 host with a Rust core preferred?

When a decision blocks implementation, ask the user one focused
question. Otherwise, proceed with a reversible implementation and record
the assumption.

------------------------------------------------------------------------

## 15. Definition of done for every agent task

Before reporting a task complete: - summarize the change; - list
created/modified files; - state the exact build and test commands run; -
report pass/fail results honestly; - describe manual verification
performed or still required; - identify known limitations; - update
relevant documentation; - suggest the next smallest useful task.

Never state that the whole application is complete when only a UI mockup
or a compiling skeleton exists.

------------------------------------------------------------------------

## 16. Current project context carried forward

The following decisions and history are known from the project
discussions:

-   The project is named **InputBeams**.
-   It is intended as a Windows desktop controller-to-mouse/keyboard
    application.
-   The configuration page is the main focus.
-   The page has a left-side mapping area and a right-side gamepad
    preview/advanced-settings area.
-   The top mapping controls include Edit Shortcuts, Undo, and Apply.
-   The advanced settings discussed include pointer acceleration, X-axis
    inversion, Y-axis inversion, gyro pointer mode, and pointer
    sensitivity.
-   The bottom configuration actions discussed are Auto, Save, Load, and
    Clear.
-   The gamepad preview artwork was authored as SVG and exported to
    WPF-style XAML.
-   The exported WPF XAML contains unsupported constructs for WinUI 3,
    including `DrawingGroup`, `GeometryDrawing`, `VisualBrush`, and
    `DrawingImage`.
-   A reusable control named `GamePadControl` was created or started.
    Earlier discussion clarified that its file was in the project root,
    not in a `Views` or `Controls` folder. The agent must inspect the
    actual repository before deciding its namespace or location.
-   The UI work previously focused on page margins, layout alignment,
    and placing the vertical scrollbar at the far-right edge.
-   The user now wants Rust as the primary implementation language while
    retaining a native Windows UI.

This history is context, not proof that the corresponding files or
features currently exist. Verify the repository before relying on any
implementation detail.

------------------------------------------------------------------------

## 17. Guidance for the first coding-agent session

Start by replying with: 1. a concise repository assessment; 2. the UI
framework maturity assessment, including the Rust/WinUI 3
proof-of-concept result or proposed test; 3. a proposed repository
structure based on what actually exists; 4. the first three
implementation tasks; 5. any single blocking question.

Do not immediately generate the entire application. Establish the build,
UI framework, and architecture first; then implement the MVP in the
phases above.
