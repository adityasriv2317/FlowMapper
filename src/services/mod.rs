use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{info, warn};

use crate::configuration::AppConfig;
use crate::controller::backend::XInputBackend;
use crate::controller::{
    apply_radial_dead_zones, compute_pointer_velocity, ControlId, ControllerBackend,
    ControllerState, DeviceInfo, PointerSettings, StickId, StickMode,
};
use crate::game_guard::{find_active_game, running_process_names, GameGuardSnapshot, GameRule};
use crate::input_output::{tap_key, InputOutputService};
use crate::mapping::{
    stick_to_arrow_keys, ButtonCombo, DigitalOutput, KeyCode, MappingEvaluator, MouseButton,
    OneShotAction, OutputAction, SystemAction,
};
use crate::osk::{NavDirection, OskConfig, OskKeyboardKind, OskService, OskSnapshot};

const DEVICE_ENUM_INTERVAL: Duration = Duration::from_secs(1);
const GAME_SCAN_INTERVAL: Duration = Duration::from_millis(1500);
const MAX_ACTIVITY_EVENTS: usize = 24;
const KB_REPEAT_INITIAL: Duration = Duration::from_millis(320);
const KB_DPAD_REPEAT_INTERVAL: Duration = Duration::from_millis(95);
const KB_BACKSPACE_REPEAT_INTERVAL: Duration = Duration::from_millis(75);

#[derive(Debug, Default)]
struct RepeatTimer {
    active_control: Option<ControlId>,
    next_fire: Option<Instant>,
}

impl RepeatTimer {
    fn reset(&mut self) {
        self.active_control = None;
        self.next_fire = None;
    }

    /// Returns `Some(control)` on initial press edge and periodically while held.
    fn update(
        &mut self,
        current: Option<ControlId>,
        now: Instant,
        initial_delay: Duration,
        repeat_interval: Duration,
    ) -> Option<ControlId> {
        match (current, self.active_control) {
            (None, _) => {
                self.reset();
                None
            }
            (Some(c), Some(prev)) if c == prev => {
                if let Some(fire_at) = self.next_fire {
                    if now >= fire_at {
                        self.next_fire = Some(now + repeat_interval);
                        return Some(c);
                    }
                }
                None
            }
            (Some(c), _) => {
                self.active_control = Some(c);
                self.next_fire = Some(now + initial_delay);
                Some(c)
            }
        }
    }
}

/// Evaluate keyboard typing-mode actions deterministically.
#[derive(Debug, Default, PartialEq, Eq)]
struct KeyboardStep {
    dismiss: bool,
    navigate: Option<NavDirection>,
    select: bool,
    backspace: bool,
    enter: bool,
    shift_held: bool,
}

fn active_dpad_dir(pressed: &BTreeSet<ControlId>) -> Option<(ControlId, NavDirection)> {
    if pressed.contains(&ControlId::DPadUp) {
        Some((ControlId::DPadUp, NavDirection::Up))
    } else if pressed.contains(&ControlId::DPadDown) {
        Some((ControlId::DPadDown, NavDirection::Down))
    } else if pressed.contains(&ControlId::DPadLeft) {
        Some((ControlId::DPadLeft, NavDirection::Left))
    } else if pressed.contains(&ControlId::DPadRight) {
        Some((ControlId::DPadRight, NavDirection::Right))
    } else {
        None
    }
}

fn evaluate_keyboard_step(
    prev_pressed: &BTreeSet<ControlId>,
    curr_pressed: &BTreeSet<ControlId>,
    dpad_repeat: &mut RepeatTimer,
    bs_repeat: &mut RepeatTimer,
    now: Instant,
) -> KeyboardStep {
    let lt_held = curr_pressed.contains(&ControlId::LT);
    let y_held = curr_pressed.contains(&ControlId::FaceY);
    let lt_just = lt_held && !prev_pressed.contains(&ControlId::LT);
    let y_just = y_held && !prev_pressed.contains(&ControlId::FaceY);

    // Highest priority: LT + Y dismisses the keyboard without firing Enter or Shift.
    // Also honor Back + Y to dismiss if that's the user's toggle-OSK chord.
    let back_y_dismiss =
        curr_pressed.contains(&ControlId::Back) && y_held && (y_just || !prev_pressed.contains(&ControlId::Back));
    if (lt_held && y_held && (lt_just || y_just)) || back_y_dismiss {
        dpad_repeat.reset();
        bs_repeat.reset();
        return KeyboardStep {
            dismiss: true,
            ..Default::default()
        };
    }

    let dpad = active_dpad_dir(curr_pressed);
    let fired_dpad = dpad_repeat.update(
        dpad.map(|(c, _)| c),
        now,
        KB_REPEAT_INITIAL,
        KB_DPAD_REPEAT_INTERVAL,
    );
    let navigate = fired_dpad.and_then(|fired| match fired {
        ControlId::DPadUp => Some(NavDirection::Up),
        ControlId::DPadDown => Some(NavDirection::Down),
        ControlId::DPadLeft => Some(NavDirection::Left),
        ControlId::DPadRight => Some(NavDirection::Right),
        _ => None,
    });

    let b_held = curr_pressed.contains(&ControlId::FaceB);
    let backspace = bs_repeat
        .update(
            b_held.then_some(ControlId::FaceB),
            now,
            KB_REPEAT_INITIAL,
            KB_BACKSPACE_REPEAT_INTERVAL,
        )
        .is_some();

    let select = curr_pressed.contains(&ControlId::FaceA) && !prev_pressed.contains(&ControlId::FaceA);
    let enter = y_just && !lt_held;

    KeyboardStep {
        dismiss: false,
        navigate,
        select,
        backspace,
        enter,
        shift_held: lt_held,
    }
}

#[derive(Debug, Clone)]
struct EngineConfig {
    version: u64,
    preferred_device_id: Option<String>,
    pointer: PointerSettings,
    left_stick_mode: StickMode,
    right_stick_mode: StickMode,
    mappings: BTreeMap<ControlId, OutputAction>,
    combos: Vec<ButtonCombo>,
}

impl EngineConfig {
    fn from_app_config(cfg: &AppConfig, version: u64) -> Self {
        Self {
            version,
            preferred_device_id: cfg.controller.preferred_device_id.clone(),
            pointer: cfg.pointer,
            left_stick_mode: cfg.left_stick_mode,
            right_stick_mode: cfg.right_stick_mode,
            mappings: cfg.typed_mappings(),
            combos: cfg.combos.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct RumbleCommand {
    slot: u32,
    left: f32,
    right: f32,
    until: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEvent {
    pub timestamp: String,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct LiveTelemetry {
    pub held_outputs: Vec<String>,
    pub active_combos: Vec<String>,
    pub recent_events: Vec<ActivityEvent>,
    /// Whether the user wants mapping active (ignoring game auto-pause).
    pub injection_enabled: bool,
    /// Whether mapping is actually running right now (false if paused manually OR by a running game).
    pub effective_enabled: bool,
    pub paused_by_game: Option<String>,
    pub actual_poll_hz: u32,
}

#[derive(Debug, Clone)]
pub struct LiveSnapshot {
    pub state: ControllerState,
    pub devices: Vec<DeviceInfo>,
    pub telemetry: LiveTelemetry,
    pub osk: OskSnapshot,
    pub game_guard: GameGuardSnapshot,
}

/// Thread-safe handle to the background controller polling, shortcut engine,
/// game auto-pause guard, input injection worker, and automatic On-Screen Keyboard monitor.
pub struct ControllerService {
    stop_flag: Arc<AtomicBool>,
    injection_enabled: Arc<AtomicBool>,
    polling_rate_hz: Arc<AtomicU32>,
    config_version: Arc<AtomicU64>,
    active_config: Arc<RwLock<EngineConfig>>,
    auto_pause_for_games: Arc<AtomicBool>,
    game_rules: Arc<RwLock<Vec<GameRule>>>,
    latest_state: Arc<Mutex<ControllerState>>,
    latest_devices: Arc<Mutex<Vec<DeviceInfo>>>,
    latest_telemetry: Arc<Mutex<LiveTelemetry>>,
    latest_game_guard: Arc<Mutex<GameGuardSnapshot>>,
    pending_rumble: Arc<Mutex<Option<RumbleCommand>>>,
    pending_action: Arc<Mutex<Option<SystemAction>>>,
    osk: Arc<OskService>,
    worker: Option<JoinHandle<()>>,
}

impl ControllerService {
    pub fn start(
        initial_config: &AppConfig,
        initial_enabled: bool,
        polling_rate_hz: u32,
        osk_config: OskConfig,
        auto_pause_for_games: bool,
        initial_game_rules: Vec<GameRule>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let injection_enabled = Arc::new(AtomicBool::new(initial_enabled));
        let polling_rate_hz = Arc::new(AtomicU32::new(polling_rate_hz.clamp(30, 500)));
        let config_version = Arc::new(AtomicU64::new(1));
        let active_config = Arc::new(RwLock::new(EngineConfig::from_app_config(initial_config, 1)));
        let auto_pause_for_games = Arc::new(AtomicBool::new(auto_pause_for_games));
        let game_rules = Arc::new(RwLock::new(initial_game_rules));
        let latest_state = Arc::new(Mutex::new(ControllerState::default()));
        let latest_devices = Arc::new(Mutex::new(Vec::new()));
        let latest_telemetry = Arc::new(Mutex::new(LiveTelemetry {
            injection_enabled: initial_enabled,
            effective_enabled: initial_enabled,
            paused_by_game: None,
            actual_poll_hz: polling_rate_hz.load(Ordering::Relaxed),
            ..Default::default()
        }));
        let latest_game_guard = Arc::new(Mutex::new(GameGuardSnapshot {
            auto_pause_enabled: auto_pause_for_games.load(Ordering::Acquire),
            ..Default::default()
        }));
        let pending_rumble = Arc::new(Mutex::new(None));
        let pending_action = Arc::new(Mutex::new(None));
        let osk = Arc::new(OskService::start(osk_config));

        let worker_stop = Arc::clone(&stop_flag);
        let worker_enabled = Arc::clone(&injection_enabled);
        let worker_hz = Arc::clone(&polling_rate_hz);
        let worker_cfg = Arc::clone(&active_config);
        let worker_auto_pause = Arc::clone(&auto_pause_for_games);
        let worker_game_rules = Arc::clone(&game_rules);
        let worker_state = Arc::clone(&latest_state);
        let worker_devices = Arc::clone(&latest_devices);
        let worker_telemetry = Arc::clone(&latest_telemetry);
        let worker_game_guard = Arc::clone(&latest_game_guard);
        let worker_rumble = Arc::clone(&pending_rumble);
        let worker_action = Arc::clone(&pending_action);
        let worker_osk = Arc::clone(&osk);

        let worker = thread::Builder::new()
            .name("flow-mapper-controller".to_string())
            .spawn(move || {
                run_worker_loop(
                    worker_stop,
                    worker_enabled,
                    worker_hz,
                    worker_cfg,
                    worker_auto_pause,
                    worker_game_rules,
                    worker_state,
                    worker_devices,
                    worker_telemetry,
                    worker_game_guard,
                    worker_rumble,
                    worker_action,
                    worker_osk,
                );
            })
            .expect("failed to spawn Flow Mapper controller worker thread");

        info!("Flow Mapper controller worker thread started");

        Self {
            stop_flag,
            injection_enabled,
            polling_rate_hz,
            config_version,
            active_config,
            auto_pause_for_games,
            game_rules,
            latest_state,
            latest_devices,
            latest_telemetry,
            latest_game_guard,
            pending_rumble,
            pending_action,
            osk,
            worker: Some(worker),
        }
    }

    pub fn apply_config(&self, cfg: &AppConfig) {
        let next_ver = self.config_version.fetch_add(1, Ordering::Relaxed) + 1;
        let engine_cfg = EngineConfig::from_app_config(cfg, next_ver);
        if let Ok(mut guard) = self.active_config.write() {
            *guard = engine_cfg;
        }
        info!(version = next_ver, "Applied new active controller configuration");
    }

    pub fn update_game_guard(&self, auto_pause: bool, rules: Vec<GameRule>) {
        self.auto_pause_for_games.store(auto_pause, Ordering::Release);
        if let Ok(mut guard) = self.game_rules.write() {
            *guard = rules;
        }
    }

    pub fn update_osk_config(&self, cfg: OskConfig) {
        self.osk.update_config(cfg);
    }

    pub fn set_osk_dark_theme(&self, dark: bool) {
        self.osk.set_dark_theme(dark);
    }

    pub fn toggle_osk(&self) {
        self.osk.toggle_keyboard();
    }

    pub fn osk_kind(&self) -> OskKeyboardKind {
        self.osk.current_kind()
    }

    pub fn trigger_system_action(&self, action: SystemAction) {
        if let Ok(mut guard) = self.pending_action.lock() {
            *guard = Some(action);
        }
    }

    pub fn set_injection_enabled(&self, enabled: bool) {
        self.injection_enabled.store(enabled, Ordering::Release);
        info!(enabled, "Input injection toggled");
    }

    pub fn is_injection_enabled(&self) -> bool {
        self.injection_enabled.load(Ordering::Acquire)
    }

    pub fn set_polling_rate_hz(&self, hz: u32) {
        self.polling_rate_hz
            .store(hz.clamp(30, 500), Ordering::Release);
    }

    pub fn live_snapshot(&self) -> LiveSnapshot {
        let state = self
            .latest_state
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let devices = self
            .latest_devices
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default();
        let mut telemetry = self
            .latest_telemetry
            .lock()
            .map(|t| t.clone())
            .unwrap_or_default();
        telemetry.injection_enabled = self.is_injection_enabled();
        let osk = self.osk.latest_snapshot();
        let game_guard = self
            .latest_game_guard
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        LiveSnapshot {
            state,
            devices,
            telemetry,
            osk,
            game_guard,
        }
    }

    pub fn trigger_rumble(&self, slot: u32, left: f32, right: f32, duration_ms: u64) {
        if let Ok(mut guard) = self.pending_rumble.lock() {
            *guard = Some(RumbleCommand {
                slot,
                left: left.clamp(0.0, 1.0),
                right: right.clamp(0.0, 1.0),
                until: Instant::now() + Duration::from_millis(duration_ms.clamp(50, 1500)),
            });
        }
    }

    pub fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            if let Err(err) = handle.join() {
                warn!("Controller worker thread panicked during shutdown: {:?}", err);
            } else {
                info!("Controller worker thread stopped cleanly");
            }
        }
    }
}

impl Drop for ControllerService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn push_event(events: &mut VecDeque<ActivityEvent>, start_time: Instant, category: &str, message: String) {
    let elapsed = start_time.elapsed().as_secs_f32();
    let mins = (elapsed / 60.0) as u32;
    let secs = elapsed % 60.0;
    let timestamp = format!("{mins:02}:{secs:04.1}");
    if events.len() >= MAX_ACTIVITY_EVENTS {
        events.pop_back();
    }
    events.push_front(ActivityEvent {
        timestamp,
        category: category.to_string(),
        message,
    });
}

#[allow(clippy::too_many_arguments)]
fn run_worker_loop(
    stop_flag: Arc<AtomicBool>,
    injection_enabled: Arc<AtomicBool>,
    polling_rate_hz: Arc<AtomicU32>,
    active_config: Arc<RwLock<EngineConfig>>,
    auto_pause_for_games: Arc<AtomicBool>,
    game_rules: Arc<RwLock<Vec<GameRule>>>,
    latest_state: Arc<Mutex<ControllerState>>,
    latest_devices: Arc<Mutex<Vec<DeviceInfo>>>,
    latest_telemetry: Arc<Mutex<LiveTelemetry>>,
    latest_game_guard: Arc<Mutex<GameGuardSnapshot>>,
    pending_rumble: Arc<Mutex<Option<RumbleCommand>>>,
    pending_action: Arc<Mutex<Option<SystemAction>>>,
    osk: Arc<OskService>,
) {
    let start_time = Instant::now();
    let mut backend = XInputBackend::new();
    let mut evaluator = MappingEvaluator::new();
    let mut output = InputOutputService::new();
    let mut events: VecDeque<ActivityEvent> = VecDeque::new();
    let mut last_tick = Instant::now();
    let mut last_enum: Option<Instant> = None;
    let mut last_game_scan: Option<Instant> = None;
    let mut last_cfg_version = 0u64;
    let mut was_connected = false;
    let mut was_effective_enabled = injection_enabled.load(Ordering::Acquire);
    let mut active_rumble: Option<RumbleCommand> = None;
    let mut prev_pressed: BTreeSet<ControlId> = BTreeSet::new();
    let mut tick_count: u32 = 0;
    let mut hz_window_start = Instant::now();
    let mut measured_hz: u32 = polling_rate_hz.load(Ordering::Acquire);
    let mut active_combos: Vec<String> = Vec::new();
    let mut paused_by_game: Option<String> = None;
    let mut was_kb_active = false;
    let mut kb_dismiss_latch = false;
    let mut kb_dpad_repeat = RepeatTimer::default();
    let mut kb_bs_repeat = RepeatTimer::default();
    let mut ext_shift_held = false;

    push_event(&mut events, start_time, "SYS", "Flow Mapper engine started".to_string());

    while !stop_flag.load(Ordering::Acquire) {
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.0, 0.05);
        last_tick = now;

        tick_count += 1;
        let win_elapsed = now.duration_since(hz_window_start);
        if win_elapsed >= Duration::from_secs(1) {
            measured_hz = ((tick_count as f64) / win_elapsed.as_secs_f64()).round() as u32;
            tick_count = 0;
            hz_window_start = now;
        }

        let hz = polling_rate_hz.load(Ordering::Acquire).clamp(30, 500);
        let poll_interval = Duration::from_micros(1_000_000 / hz as u64);

        let cfg = match active_config.read() {
            Ok(guard) => guard.clone(),
            Err(_) => {
                thread::sleep(poll_interval);
                continue;
            }
        };

        if cfg.version != last_cfg_version {
            let _ = evaluator.release_all();
            output.release_all();
            active_combos.clear();
            if last_cfg_version > 0 {
                push_event(&mut events, start_time, "CFG", "Configuration applied".to_string());
            }
            last_cfg_version = cfg.version;
        }

        // Refresh full 4-slot device inventory periodically for Devices & Test tab.
        let need_enum = match last_enum {
            None => true,
            Some(prev) => now.duration_since(prev) >= DEVICE_ENUM_INTERVAL,
        };
        if need_enum {
            let devs = backend.enumerate_devices();
            if let Ok(mut shared_devs) = latest_devices.lock() {
                *shared_devs = devs;
            }
            last_enum = Some(now);
        }

        // Scan running processes periodically for Game Guard auto-pause.
        let need_game_scan = match last_game_scan {
            None => true,
            Some(prev) => now.duration_since(prev) >= GAME_SCAN_INTERVAL,
        };
        if need_game_scan {
            let auto_pause = auto_pause_for_games.load(Ordering::Acquire);
            let rules = game_rules.read().map(|g| g.clone()).unwrap_or_default();
            let running = running_process_names();
            let matched = if auto_pause {
                find_active_game(&rules, &running).cloned()
            } else {
                None
            };

            let next_game_name = matched.as_ref().map(|g| g.name.clone());
            if next_game_name != paused_by_game {
                if let Some(ref gname) = next_game_name {
                    push_event(
                        &mut events,
                        start_time,
                        "GAME",
                        format!("Auto-paused for running game: {gname}"),
                    );
                } else if let Some(ref prev_name) = paused_by_game {
                    push_event(
                        &mut events,
                        start_time,
                        "GAME",
                        format!("Game exited ({prev_name}) — auto-resumed"),
                    );
                }
                paused_by_game = next_game_name;
            }

            if let Ok(mut gg) = latest_game_guard.lock() {
                gg.auto_pause_enabled = auto_pause;
                gg.active_game_name = matched.as_ref().map(|g| g.name.clone());
                gg.active_game_exe = matched.as_ref().map(|g| g.exe_name.clone());
                gg.running_exe_names = running;
            }
            last_game_scan = Some(now);
        }

        // Manual test action triggered from UI.
        if let Ok(mut act_guard) = pending_action.lock() {
            if let Some(action) = act_guard.take() {
                match action {
                    SystemAction::ToggleOnScreenKeyboard => {
                        osk.toggle_keyboard();
                        push_event(&mut events, start_time, "OSK", "Toggled on-screen keyboard".to_string());
                    }
                    SystemAction::ToggleMappingPause => {
                        let next = !injection_enabled.load(Ordering::Acquire);
                        injection_enabled.store(next, Ordering::Release);
                        push_event(
                            &mut events,
                            start_time,
                            "SYS",
                            if next { "Mapping resumed" } else { "Mapping paused" }.to_string(),
                        );
                    }
                    other => {
                        let _ = output.execute_system_action(other);
                        push_event(&mut events, start_time, "ACT", other.short_label().to_string());
                    }
                }
            }
        }

        // Handle rumble test command lifecycle.
        if let Ok(mut cmd_guard) = pending_rumble.lock() {
            if let Some(cmd) = cmd_guard.take() {
                if let Some(prev) = active_rumble.take() {
                    backend.set_vibration(prev.slot, 0.0, 0.0);
                }
                backend.set_vibration(cmd.slot, cmd.left, cmd.right);
                active_rumble = Some(cmd);
                push_event(&mut events, start_time, "HW", format!("Rumble test on slot {}", cmd.slot + 1));
            }
        }
        if let Some(cmd) = active_rumble {
            if now >= cmd.until {
                backend.set_vibration(cmd.slot, 0.0, 0.0);
                active_rumble = None;
            }
        }

        let state = backend.poll(
            cfg.preferred_device_id.as_deref(),
            cfg.pointer.trigger_threshold,
        );
        let connected = state.connected;

        // Allow safe pause/resume toggle combo (e.g. L3 + R3) even while paused!
        if connected
            && MappingEvaluator::check_pause_toggle_combos(
                &prev_pressed,
                &state.pressed_buttons,
                &cfg.mappings,
                &cfg.combos,
            )
        {
            let next = !injection_enabled.load(Ordering::Acquire);
            injection_enabled.store(next, Ordering::Release);
            push_event(
                &mut events,
                start_time,
                "COMBO",
                if next {
                    "Mapping RESUMED via hotkey"
                } else {
                    "Mapping PAUSED via hotkey"
                }
                .to_string(),
            );
        }

        let user_enabled = injection_enabled.load(Ordering::Acquire);
        let effective_enabled = user_enabled && paused_by_game.is_none();

        if connected && !was_connected {
            push_event(&mut events, start_time, "HW", format!("Connected: {}", state.device_name));
        } else if !connected && was_connected {
            push_event(&mut events, start_time, "HW", "Controller disconnected".to_string());
        }

        if let Ok(mut shared) = latest_state.lock() {
            *shared = state.clone();
        }

        if (!connected && was_connected) || (!effective_enabled && was_effective_enabled) {
            let _ = evaluator.release_all();
            output.release_all();
            active_combos.clear();
        }
        was_connected = connected;
        was_effective_enabled = effective_enabled;

        if connected && effective_enabled {
            let kb_active = osk.is_typing_mode_active();
            let kb_kind = osk.current_kind();

            if kb_active {
                if !was_kb_active {
                    let _ = evaluator.release_all();
                    output.release_all();
                    active_combos.clear();
                    kb_dpad_repeat.reset();
                    kb_bs_repeat.reset();
                    ext_shift_held = false;
                    push_event(
                        &mut events,
                        start_time,
                        "OSK",
                        "Typing mode active (D-Pad/A/B/LT/Y/LT+Y)".to_string(),
                    );
                }

                let step = evaluate_keyboard_step(
                    &prev_pressed,
                    &state.pressed_buttons,
                    &mut kb_dpad_repeat,
                    &mut kb_bs_repeat,
                    now,
                );

                if step.dismiss {
                    osk.kb_set_shift(false);
                    if ext_shift_held {
                        output.release(DigitalOutput::Key(KeyCode::Shift));
                        ext_shift_held = false;
                    }
                    osk.dismiss_keyboard();
                    kb_dismiss_latch = true;
                    was_kb_active = false;
                    push_event(
                        &mut events,
                        start_time,
                        "OSK",
                        "Keyboard dismissed (LT + Y)".to_string(),
                    );
                } else {
                    if kb_kind == OskKeyboardKind::ControllerKeyboard {
                        osk.kb_set_shift(step.shift_held);
                    } else if step.shift_held != ext_shift_held {
                        if step.shift_held {
                            output.press(DigitalOutput::Key(KeyCode::Shift));
                        } else {
                            output.release(DigitalOutput::Key(KeyCode::Shift));
                        }
                        ext_shift_held = step.shift_held;
                    }

                    if let Some(dir) = step.navigate {
                        if kb_kind == OskKeyboardKind::ControllerKeyboard {
                            osk.kb_navigate(dir);
                        } else {
                            let arrow = match dir {
                                NavDirection::Up => KeyCode::Up,
                                NavDirection::Down => KeyCode::Down,
                                NavDirection::Left => KeyCode::Left,
                                NavDirection::Right => KeyCode::Right,
                            };
                            tap_key(arrow);
                        }
                    }

                    if step.select {
                        if kb_kind == OskKeyboardKind::ControllerKeyboard {
                            osk.kb_press_selected();
                        } else {
                            tap_key(KeyCode::Enter);
                        }
                    }

                    if step.backspace {
                        tap_key(KeyCode::Backspace);
                    }

                    if step.enter {
                        tap_key(KeyCode::Enter);
                    }

                    was_kb_active = true;
                }

                // Keep pointer movement available on sticks configured as Pointer so users can
                // click another text field without dismissing the keyboard first.
                let mut vx = 0.0f32;
                let mut vy = 0.0f32;
                if cfg.left_stick_mode == StickMode::Pointer {
                    let (lx, ly) = compute_pointer_velocity(state.left_stick, cfg.pointer);
                    vx += lx;
                    vy += ly;
                }
                if cfg.right_stick_mode == StickMode::Pointer {
                    let (rx, ry) = compute_pointer_velocity(state.right_stick, cfg.pointer);
                    vx += rx;
                    vy += ry;
                }
                if vx != 0.0 || vy != 0.0 {
                    output.move_pointer(vx * dt, vy * dt);
                }

                // Allow mouse click on L3/R3? No; suppress normal digital mappings during typing mode.
                active_combos = vec!["Typing Mode (LT+Y dismiss)".to_string()];
            } else {
                if was_kb_active {
                    osk.kb_set_shift(false);
                    if ext_shift_held {
                        output.release(DigitalOutput::Key(KeyCode::Shift));
                        ext_shift_held = false;
                    }
                    kb_dpad_repeat.reset();
                    kb_bs_repeat.reset();
                    was_kb_active = false;
                }

                // After LT + Y dismisses the keyboard, suppress LT and Y until both are released
                // so no stray scroll-down or Space key fires right after dismissal.
                let effective_pressed = if kb_dismiss_latch {
                    if !state.pressed_buttons.contains(&ControlId::LT)
                        && !state.pressed_buttons.contains(&ControlId::FaceY)
                    {
                        kb_dismiss_latch = false;
                        state.pressed_buttons.clone()
                    } else {
                        let mut filtered = state.pressed_buttons.clone();
                        filtered.remove(&ControlId::LT);
                        filtered.remove(&ControlId::FaceY);
                        filtered
                    }
                } else {
                    state.pressed_buttons.clone()
                };

                let mut arrow_keys = Vec::new();
                let left_filtered = apply_radial_dead_zones(
                    state.left_stick,
                    cfg.pointer.dead_zone,
                    cfg.pointer.outer_dead_zone,
                );
                let right_filtered = apply_radial_dead_zones(
                    state.right_stick,
                    cfg.pointer.dead_zone,
                    cfg.pointer.outer_dead_zone,
                );

                arrow_keys.extend(stick_to_arrow_keys(
                    StickId::Left,
                    cfg.left_stick_mode,
                    left_filtered.x,
                    left_filtered.y,
                    0.35,
                ));
                arrow_keys.extend(stick_to_arrow_keys(
                    StickId::Right,
                    cfg.right_stick_mode,
                    right_filtered.x,
                    right_filtered.y,
                    0.35,
                ));

                let diff =
                    evaluator.evaluate(&effective_pressed, &cfg.mappings, &cfg.combos, &arrow_keys);
                active_combos = diff.active_combos;

                for item in diff.release {
                    output.release(item);
                }
                for item in diff.press {
                    output.press(item);
                    if item == DigitalOutput::Mouse(MouseButton::Left) {
                        osk.notify_pointer_click();
                    }
                    push_event(&mut events, start_time, "OUT", item.display_name());
                }

                for one_shot in diff.one_shots {
                    match one_shot {
                        OneShotAction::KeyCombo { modifiers, key } => {
                            output.send_key_combo(modifiers, key);
                            push_event(
                                &mut events,
                                start_time,
                                "COMBO",
                                format!("{}{}", modifiers.format_prefix(), key.display_name()),
                            );
                        }
                        OneShotAction::SystemAction(action) => match action {
                            SystemAction::ToggleOnScreenKeyboard => {
                                osk.toggle_keyboard();
                                push_event(
                                    &mut events,
                                    start_time,
                                    "OSK",
                                    "Toggled on-screen keyboard".to_string(),
                                );
                            }
                            SystemAction::ToggleMappingPause => {}
                            other => {
                                let _ = output.execute_system_action(other);
                                push_event(
                                    &mut events,
                                    start_time,
                                    "COMBO",
                                    other.short_label().to_string(),
                                );
                            }
                        },
                    }
                }

                let scroll_speed = cfg.pointer.scroll_speed;
                for dir in diff.active_scrolls {
                    output.scroll_direction_step(dir, scroll_speed * 0.75 * dt);
                }

                let mut vx = 0.0f32;
                let mut vy = 0.0f32;
                if cfg.left_stick_mode == StickMode::Pointer {
                    let (lx, ly) = compute_pointer_velocity(state.left_stick, cfg.pointer);
                    vx += lx;
                    vy += ly;
                }
                if cfg.right_stick_mode == StickMode::Pointer {
                    let (rx, ry) = compute_pointer_velocity(state.right_stick, cfg.pointer);
                    vx += rx;
                    vy += ry;
                }
                if vx != 0.0 || vy != 0.0 {
                    output.move_pointer(vx * dt, vy * dt);
                }

                let mut sx = 0.0f32;
                let mut sy = 0.0f32;
                if cfg.left_stick_mode == StickMode::Scroll {
                    sx += left_filtered.x * scroll_speed;
                    sy += left_filtered.y * scroll_speed;
                }
                if cfg.right_stick_mode == StickMode::Scroll {
                    sx += right_filtered.x * scroll_speed;
                    sy += right_filtered.y * scroll_speed;
                }
                if sx != 0.0 || sy != 0.0 {
                    output.scroll(sx * dt, sy * dt);
                }
            }
        } else if was_kb_active {
            osk.kb_set_shift(false);
            if ext_shift_held {
                output.release(DigitalOutput::Key(KeyCode::Shift));
                ext_shift_held = false;
            }
            kb_dpad_repeat.reset();
            kb_bs_repeat.reset();
            was_kb_active = false;
        }

        prev_pressed = state.pressed_buttons;

        if let Ok(mut tel) = latest_telemetry.lock() {
            tel.held_outputs = output
                .held_outputs()
                .into_iter()
                .map(|o| o.display_name())
                .collect();
            tel.active_combos = active_combos.clone();
            tel.recent_events = events.iter().cloned().collect();
            tel.injection_enabled = user_enabled;
            tel.effective_enabled = effective_enabled;
            tel.paused_by_game = paused_by_game.clone();
            tel.actual_poll_hz = measured_hz;
        }

        thread::sleep(poll_interval);
    }

    if let Some(cmd) = active_rumble.take() {
        backend.set_vibration(cmd.slot, 0.0, 0.0);
    }
    let _ = evaluator.release_all();
    output.release_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[ControlId]) -> BTreeSet<ControlId> {
        items.iter().copied().collect()
    }

    #[test]
    fn lt_plus_y_dismisses_without_enter_or_shift() {
        let mut dpad = RepeatTimer::default();
        let mut bs = RepeatTimer::default();
        let now = Instant::now();

        let step = evaluate_keyboard_step(
            &set(&[ControlId::LT]),
            &set(&[ControlId::LT, ControlId::FaceY]),
            &mut dpad,
            &mut bs,
            now,
        );
        assert!(step.dismiss);
        assert!(!step.enter);
        assert!(!step.shift_held);
    }

    #[test]
    fn y_sends_enter_only_on_press_edge_without_lt() {
        let mut dpad = RepeatTimer::default();
        let mut bs = RepeatTimer::default();
        let now = Instant::now();

        let s1 = evaluate_keyboard_step(&set(&[]), &set(&[ControlId::FaceY]), &mut dpad, &mut bs, now);
        assert!(s1.enter);
        assert!(!s1.dismiss);

        let s2 = evaluate_keyboard_step(
            &set(&[ControlId::FaceY]),
            &set(&[ControlId::FaceY]),
            &mut dpad,
            &mut bs,
            now + Duration::from_millis(50),
        );
        assert!(!s2.enter);
    }

    #[test]
    fn dpad_and_backspace_repeat_cleanly() {
        let mut dpad = RepeatTimer::default();
        let mut bs = RepeatTimer::default();
        let t0 = Instant::now();

        let s1 = evaluate_keyboard_step(
            &set(&[]),
            &set(&[ControlId::DPadRight, ControlId::FaceB]),
            &mut dpad,
            &mut bs,
            t0,
        );
        assert_eq!(s1.navigate, Some(NavDirection::Right));
        assert!(s1.backspace);

        let s2 = evaluate_keyboard_step(
            &set(&[ControlId::DPadRight, ControlId::FaceB]),
            &set(&[ControlId::DPadRight, ControlId::FaceB]),
            &mut dpad,
            &mut bs,
            t0 + Duration::from_millis(100),
        );
        assert_eq!(s2.navigate, None);
        assert!(!s2.backspace);

        let s3 = evaluate_keyboard_step(
            &set(&[ControlId::DPadRight, ControlId::FaceB]),
            &set(&[ControlId::DPadRight, ControlId::FaceB]),
            &mut dpad,
            &mut bs,
            t0 + Duration::from_millis(330),
        );
        assert_eq!(s3.navigate, Some(NavDirection::Right));
        assert!(s3.backspace);
    }

    #[test]
    fn a_selects_and_lt_holds_shift() {
        let mut dpad = RepeatTimer::default();
        let mut bs = RepeatTimer::default();
        let now = Instant::now();

        let step = evaluate_keyboard_step(
            &set(&[ControlId::LT]),
            &set(&[ControlId::LT, ControlId::FaceA]),
            &mut dpad,
            &mut bs,
            now,
        );
        assert!(step.select);
        assert!(step.shift_held);
        assert!(!step.dismiss);
    }
}
