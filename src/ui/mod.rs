mod gamepad;
mod live_view;
mod pages;
mod palette;

use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use rfd::FileDialog;
use windows_reactor::*;

use crate::app::ApplicationState;
use crate::configuration::{config_dir, load_initial_config, load_settings, ThemeMode};
use crate::controller::{ControlId, StickId, StickMode};
use crate::diagnostics;
use crate::game_guard::{scan_installed_games, GameRule};
use crate::mapping::{
    ButtonCombo, KeyCode, KeyModifiers, MouseButton, OutputAction, ScrollDirection, SystemAction,
};
use crate::osk::OskKeyboardKind;
use crate::services::{ControllerService, LiveSnapshot};
use crate::startup;
use crate::ui::live_view::build_live_page;
use crate::ui::pages::{
    build_about_page, build_combos_page, build_configure_page, build_devices_page,
    build_games_page, build_pointer_page, build_profiles_page, build_settings_page,
};
use crate::ui::palette::{app_icon, pill, UiColors};
use crate::updater::{open_url, UpdateChecker, UpdateStatus, APP_VERSION};

const EMBEDDED_APP_ICO: &[u8] = include_bytes!("../../assets/app.ico");

/// Launch options passed from `main()` into the application shell.
#[derive(Clone, Debug)]
pub struct FlowMapperLaunchInput {
    pub start_minimized: bool,
}

/// State shared between the persistent tray shell and the reopenable main window.
struct SharedAppState {
    app: ApplicationState,
    service: ControllerService,
    updater: UpdateChecker,
    update_status: UpdateStatus,
    update_notified_version: Option<String>,
    run_at_startup: bool,
    active_nav: String,
    pane_open: bool,
    mapping_tab: usize,
    system_is_dark: bool,
    window_icon_path: String,
}

#[derive(Clone)]
pub struct FlowMapperWindowInput {
    shared: Rc<RefCell<SharedAppState>>,
    shell_sender: LocalSender<ShellMessage>,
}

impl PartialEq for FlowMapperWindowInput {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.shared, &other.shared)
    }
}

#[derive(Clone, Debug)]
pub enum ShellMessage {
    ShowWindow,
    ToggleMapping,
    ToggleOsk,
    SyncTray,
    WindowClosed,
    ExitApp,
}

/// Application root that keeps the background controller service and system tray icon alive
/// even when the main window is closed or launched minimized at Windows sign-in.
pub struct FlowMapperShell {
    shared: Rc<RefCell<SharedAppState>>,
    window_input: FlowMapperWindowInput,
    exiting: bool,
}

impl Application for FlowMapperShell {
    type Input = FlowMapperLaunchInput;
    type Message = ShellMessage;

    fn create(input: &Self::Input, ctx: &ApplicationContext<Self>) -> Self {
        let mut settings = load_settings();
        diagnostics::init_tracing(settings.log_verbose);

        // Upgrade legacy startup registry entries (without --minimized) seamlessly.
        startup::ensure_startup_uses_minimized_arg();

        let (initial_cfg, startup_notice) = load_initial_config(&mut settings);
        let initial_enabled = !settings.start_paused;

        let service = ControllerService::start(
            &initial_cfg,
            initial_enabled,
            settings.polling_rate_hz,
            settings.osk_config(),
            settings.auto_pause_for_games,
            settings.game_rules.clone(),
        );
        let auto_check_updates = settings.auto_check_updates;
        let app = ApplicationState::new(initial_cfg, settings, startup_notice);
        let run_at_startup = startup::is_run_at_startup_enabled();

        let updater = UpdateChecker::new();
        if auto_check_updates {
            updater.check_in_background();
        }
        let update_status = updater.status();
        let window_icon_path = ensure_runtime_icon_path();

        let system_is_dark = detect_system_dark_mode();
        let initial_dark = match app.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_is_dark,
        };
        service.set_osk_dark_theme(initial_dark);

        let shared = Rc::new(RefCell::new(SharedAppState {
            app,
            service,
            updater,
            update_status,
            update_notified_version: None,
            run_at_startup,
            active_nav: "live".to_string(),
            pane_open: true,
            mapping_tab: 0,
            system_is_dark,
            window_icon_path,
        }));
        let window_input = FlowMapperWindowInput {
            shared: Rc::clone(&shared),
            shell_sender: ctx.sender(),
        };

        if !input.start_minimized {
            ctx.show_window("main");
        }

        Self {
            shared,
            window_input,
            exiting: false,
        }
    }

    fn update(&mut self, message: Self::Message, ctx: &ApplicationContext<Self>) {
        match message {
            ShellMessage::ShowWindow => {
                if !self.exiting {
                    ctx.show_window("main");
                }
            }
            ShellMessage::ToggleMapping => {
                let mut shared = self.shared.borrow_mut();
                let next = !shared.service.is_injection_enabled();
                shared.service.set_injection_enabled(next);
                shared.app.set_info(if next {
                    "Mapping resumed. Controller input is active."
                } else {
                    "Mapping paused. All synthetic keys and buttons released."
                });
            }
            ShellMessage::ToggleOsk => {
                let mut shared = self.shared.borrow_mut();
                shared.service.toggle_osk();
                let label = shared.service.osk_kind().display_name();
                shared.app.set_info(format!("Toggled {label}."));
            }
            ShellMessage::SyncTray => {
                // Re-renders the tray tooltip and context menu label.
            }
            ShellMessage::WindowClosed => {
                let minimize_on_close = self.shared.borrow().app.settings.minimize_to_tray_on_close;
                if !self.exiting && !minimize_on_close {
                    self.exiting = true;
                    ctx.exit();
                }
            }
            ShellMessage::ExitApp => {
                self.exiting = true;
                ctx.exit();
            }
        }
    }

    fn view(&self, _input: &Self::Input, ctx: &ApplicationViewContext<Self>) -> ApplicationView {
        let (icon_path, mapping_active, profile_name) = {
            let shared = self.shared.borrow();
            (
                shared.window_icon_path.clone(),
                shared.service.is_injection_enabled(),
                shared.app.draft().profile_name.clone(),
            )
        };

        let tooltip = format!(
            "Flow Mapper — {} ({})",
            if mapping_active { "Active" } else { "Paused" },
            profile_name
        );
        let tooltip: String = tooltip.chars().take(120).collect();

        let toggle_label = if mapping_active {
            "Pause Mapping"
        } else {
            "Resume Mapping"
        };

        let menu = Menu::new(
            [
                MenuItem::item("open", "Open Flow Mapper"),
                MenuItem::separator("sep1"),
                MenuItem::item("toggle_mapping", toggle_label),
                MenuItem::item("toggle_osk", "Toggle On-Screen Keyboard"),
                MenuItem::separator("sep2"),
                MenuItem::item("exit", "Exit Flow Mapper"),
            ],
            ctx.callback(|key: Key| {
                if key == Key::from("open") {
                    ShellMessage::ShowWindow
                } else if key == Key::from("toggle_mapping") {
                    ShellMessage::ToggleMapping
                } else if key == Key::from("toggle_osk") {
                    ShellMessage::ToggleOsk
                } else {
                    ShellMessage::ExitApp
                }
            }),
        );

        let tray = NotifyIcon::new(icon_path)
            .tooltip(tooltip)
            .on_activate(ctx.callback(|_pt: ScreenPoint| ShellMessage::ShowWindow))
            .menu(menu);

        ApplicationView::new()
            .window::<FlowMapperApp>("main", self.window_input.clone())
            .notify_icon("tray", tray)
    }
}

struct WindowDropGuard {
    shell_sender: LocalSender<ShellMessage>,
}

impl Drop for WindowDropGuard {
    fn drop(&mut self) {
        let _ = self.shell_sender.send(ShellMessage::WindowClosed);
    }
}

fn detect_system_dark_mode() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows::core::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        value == 0
    } else {
        true
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Tick,
    ColorSchemeChanged(ColorScheme),
    Navigate(String),
    SetPaneOpen(bool),
    SetMappingTab(usize),
    ToggleInjection,
    ToggleOsk,
    TriggerSystemAction(SystemAction),
    // Draft edits
    Undo,
    Apply,
    ApplyRecommendedDefaults,
    ResetPointer,
    ExportProfile,
    ImportProfile,
    RequestClearMappings,
    ClearDialogClosed(ContentDialogResult),
    SetStickMode(StickId, StickMode),
    SetSensitivity(f32),
    SetDeadZone(f32),
    SetOuterDeadZone(f32),
    SetScrollSpeed(f32),
    SetTriggerThreshold(f32),
    SetAccelEnabled(bool),
    SetAccelExponent(f32),
    SetInvertX(bool),
    SetInvertY(bool),
    // Binding editor modal
    OpenMappingEditor(ControlId),
    EditorKindChanged(usize),
    EditorKeyChanged(usize),
    EditorModCtrl(bool),
    EditorModShift(bool),
    EditorModAlt(bool),
    EditorModWin(bool),
    EditorMouseChanged(usize),
    EditorScrollChanged(usize),
    EditorSystemActionChanged(usize),
    BindingDialogClosed(ContentDialogResult),
    // Combo editor modal
    OpenNewComboEditor,
    OpenEditComboEditor(String),
    ComboNameChanged(String),
    ComboToggleButton(ControlId),
    ToggleCombo { id: String, enabled: bool },
    DeleteCombo(String),
    ResetDefaultCombos,
    ComboDialogClosed(ContentDialogResult),
    // Profiles
    SetNewProfileName(String),
    CreateProfile { copy_current: bool },
    SwitchProfile(String),
    RequestDeleteProfile(String),
    DeleteProfileDialogClosed(ContentDialogResult),
    OpenConfigFolder,
    // Games auto-pause
    SetAutoPauseForGames(bool),
    SetNewGameName(String),
    SetNewGameExe(String),
    AddGameManual,
    BrowseGameExe,
    ScanInstalledGames,
    AddDetectedGame(GameRule),
    ToggleGameRule { id: String, enabled: bool },
    RemoveGameRule(String),
    // Devices & test
    SelectDevice(Option<String>),
    TestRumble { slot: i32, left: f32, right: f32 },
    // Settings
    SetRunAtStartup(bool),
    SetMinimizeToTrayOnClose(bool),
    SetTheme(ThemeMode),
    SetPollingIndex(usize),
    SetStartPaused(bool),
    SetConfirmClear(bool),
    SetLogVerbose(bool),
    SetAutoOskEnabled(bool),
    SetOskKind(OskKeyboardKind),
    SetAutoOskHideOnBlur(bool),
    SetOskIgnoreSelf(bool),
    // Updates & links
    CheckForUpdates,
    SetAutoCheckUpdates(bool),
    OpenUrl(String),
}

#[derive(Clone, Debug)]
struct ActionEditorDraft {
    kind_index: usize,
    key_index: usize,
    modifiers: KeyModifiers,
    mouse_index: usize,
    scroll_index: usize,
    system_action_index: usize,
}

impl Default for ActionEditorDraft {
    fn default() -> Self {
        Self {
            kind_index: 0,
            key_index: 0,
            modifiers: KeyModifiers::default(),
            mouse_index: 0,
            scroll_index: 0,
            system_action_index: 0,
        }
    }
}

impl ActionEditorDraft {
    fn from_action(action: OutputAction) -> Self {
        let mut d = Self::default();
        d.kind_index = action.kind_index();
        match action {
            OutputAction::Unassigned => {}
            OutputAction::Keyboard { key } => d.key_index = key.to_index(),
            OutputAction::KeyCombo { modifiers, key } => {
                d.modifiers = modifiers;
                d.key_index = key.to_index();
            }
            OutputAction::MouseButton { button } => d.mouse_index = button.to_index(),
            OutputAction::Scroll { direction } => d.scroll_index = direction.to_index(),
            OutputAction::SystemAction { action } => d.system_action_index = action.to_index(),
        }
        d
    }

    fn to_action(&self) -> OutputAction {
        match self.kind_index {
            1 => OutputAction::Keyboard {
                key: KeyCode::from_index(self.key_index),
            },
            2 => OutputAction::KeyCombo {
                modifiers: self.modifiers,
                key: KeyCode::from_index(self.key_index),
            },
            3 => OutputAction::MouseButton {
                button: MouseButton::from_index(self.mouse_index),
            },
            4 => OutputAction::Scroll {
                direction: ScrollDirection::from_index(self.scroll_index),
            },
            5 => OutputAction::SystemAction {
                action: SystemAction::from_index(self.system_action_index),
            },
            _ => OutputAction::Unassigned,
        }
    }
}

struct BindingModalState {
    open: bool,
    control: Option<ControlId>,
    editor: ActionEditorDraft,
}

struct ComboModalState {
    open: bool,
    editing_id: Option<String>,
    name: String,
    buttons: Vec<ControlId>,
    editor: ActionEditorDraft,
}

pub struct FlowMapperApp {
    shared: Rc<RefCell<SharedAppState>>,
    shell_sender: LocalSender<ShellMessage>,
    _drop_guard: WindowDropGuard,
    snapshot: LiveSnapshot,
    new_profile_name: String,
    new_game_name: String,
    new_game_exe: String,
    detected_games: Vec<GameRule>,
    binding_modal: BindingModalState,
    combo_modal: ComboModalState,
    clear_confirm_open: bool,
    delete_profile_target: Option<String>,
    last_tray_mapping_state: bool,
    last_tray_profile_name: String,
    tick_timer: Option<ComponentTimer>,
}

impl FlowMapperApp {
    fn schedule_tick(&mut self, ctx: &ComponentContext<Self>) {
        // 33 ms (~30 Hz) keeps the dynamic real-time tab buttery smooth with minimal CPU.
        self.tick_timer = Some(ctx.set_local_timeout(Duration::from_millis(33), || Message::Tick));
    }

    fn effective_is_dark(&self) -> bool {
        let shared = self.shared.borrow();
        match shared.app.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => shared.system_is_dark,
        }
    }

    fn sync_osk_to_service(&self) {
        let shared = self.shared.borrow();
        shared
            .service
            .update_osk_config(shared.app.settings.osk_config());
    }

    fn sync_game_guard_to_service(&self) {
        let shared = self.shared.borrow();
        shared.service.update_game_guard(
            shared.app.settings.auto_pause_for_games,
            shared.app.settings.game_rules.clone(),
        );
    }

    fn sync_tray_if_needed(&mut self) {
        let (enabled, profile) = {
            let shared = self.shared.borrow();
            (
                shared.service.is_injection_enabled(),
                shared.app.draft().profile_name.clone(),
            )
        };
        if enabled != self.last_tray_mapping_state || profile != self.last_tray_profile_name {
            self.last_tray_mapping_state = enabled;
            self.last_tray_profile_name = profile;
            let _ = self.shell_sender.send(ShellMessage::SyncTray);
        }
    }

    fn add_game_rule(&mut self, rule: GameRule) {
        if rule.exe_name.is_empty() {
            self.shared
                .borrow_mut()
                .app
                .set_error("Enter a valid executable name (e.g. cs2.exe).");
            return;
        }
        {
            let mut shared = self.shared.borrow_mut();
            if shared
                .app
                .settings
                .game_rules
                .iter()
                .any(|r| r.exe_name == rule.exe_name)
            {
                let exe = rule.exe_name;
                shared
                    .app
                    .set_info(format!("'{exe}' is already in the game list."));
                return;
            }
            let name = rule.name.clone();
            shared.app.update_settings(|s| s.game_rules.push(rule));
            shared
                .app
                .set_info(format!("Added '{name}' to auto-pause game list."));
        }
        self.sync_game_guard_to_service();
    }

    fn build_action_editor_form(
        &self,
        editor: &ActionEditorDraft,
        c: UiColors,
        ctx: &mut ViewContext<Self>,
    ) -> StackPanel {
        let key_labels: Vec<&str> = KeyCode::ALL.iter().map(|k| k.display_name()).collect();
        let mouse_labels: Vec<&str> = MouseButton::ALL.iter().map(|m| m.display_name()).collect();
        let scroll_labels: Vec<&str> = ScrollDirection::ALL
            .iter()
            .map(|s| s.display_name())
            .collect();
        let sys_labels: Vec<&str> = SystemAction::ALL
            .iter()
            .map(|a| a.display_name())
            .collect();

        let mut fields: Vec<View> = vec![
            TextBlock::new()
                .text("Action Type")
                .font_size(12.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
            ComboBox::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .items_source(OutputAction::KIND_LABELS.iter().copied())
                .selected_index(editor.kind_index)
                .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                    Message::EditorKindChanged(idx.unwrap_or(0))
                }))
                .into(),
        ];

        match editor.kind_index {
            1 => {
                fields.push(TextBlock::new().text("Keyboard Key").font_size(12.0).into());
                fields.push(
                    ComboBox::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(key_labels)
                        .selected_index(editor.key_index)
                        .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                            Message::EditorKeyChanged(idx.unwrap_or(0))
                        }))
                        .into(),
                );
            }
            2 => {
                fields.push(TextBlock::new().text("Modifiers").font_size(12.0).into());
                fields.push(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .children((
                            CheckBox::new()
                                .content("Ctrl")
                                .is_checked(editor.modifiers.ctrl)
                                .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                                    Message::EditorModCtrl(v.unwrap_or(false))
                                })),
                            CheckBox::new()
                                .content("Shift")
                                .is_checked(editor.modifiers.shift)
                                .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                                    Message::EditorModShift(v.unwrap_or(false))
                                })),
                            CheckBox::new()
                                .content("Alt")
                                .is_checked(editor.modifiers.alt)
                                .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                                    Message::EditorModAlt(v.unwrap_or(false))
                                })),
                            CheckBox::new()
                                .content("Win")
                                .is_checked(editor.modifiers.win)
                                .on_is_checked_changed(ctx.callback(|v: Option<bool>| {
                                    Message::EditorModWin(v.unwrap_or(false))
                                })),
                        ))
                        .into(),
                );
                fields.push(TextBlock::new().text("Key").font_size(12.0).into());
                fields.push(
                    ComboBox::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(key_labels)
                        .selected_index(editor.key_index)
                        .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                            Message::EditorKeyChanged(idx.unwrap_or(0))
                        }))
                        .into(),
                );
            }
            3 => {
                fields.push(TextBlock::new().text("Mouse Button").font_size(12.0).into());
                fields.push(
                    ComboBox::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(mouse_labels)
                        .selected_index(editor.mouse_index)
                        .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                            Message::EditorMouseChanged(idx.unwrap_or(0))
                        }))
                        .into(),
                );
            }
            4 => {
                fields.push(TextBlock::new().text("Scroll Direction").font_size(12.0).into());
                fields.push(
                    ComboBox::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(scroll_labels)
                        .selected_index(editor.scroll_index)
                        .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                            Message::EditorScrollChanged(idx.unwrap_or(0))
                        }))
                        .into(),
                );
            }
            5 => {
                fields.push(
                    TextBlock::new()
                        .text("Windows / System Shortcut")
                        .font_size(12.0)
                        .into(),
                );
                fields.push(
                    ComboBox::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .items_source(sys_labels)
                        .selected_index(editor.system_action_index)
                        .on_selection_changed(ctx.callback(|idx: Option<usize>| {
                            Message::EditorSystemActionChanged(idx.unwrap_or(0))
                        }))
                        .into(),
                );
            }
            _ => {}
        }

        fields.push(
            Border::new()
                .background(c.subtle_bg)
                .border_brush(c.border)
                .border_thickness(1.0)
                .corner_radius(6.0)
                .padding(8.0)
                .content(
                    TextBlock::new()
                        .text(format!("Output Preview: {}", editor.to_action().detail_name()))
                        .font_size(12.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .foreground(c.accent),
                )
                .into(),
        );

        StackPanel::new().spacing(8.0).min_width(380.0).children(fields)
    }

    fn current_editor_mut(&mut self) -> &mut ActionEditorDraft {
        if self.combo_modal.open {
            &mut self.combo_modal.editor
        } else {
            &mut self.binding_modal.editor
        }
    }
}

fn ensure_runtime_icon_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("app.ico");
            if sibling.is_file() {
                return sibling.to_string_lossy().to_string();
            }
        }
    }
    let cwd_icon = std::path::Path::new("assets/app.ico");
    if cwd_icon.is_file() {
        return std::fs::canonicalize(cwd_icon)
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| cwd_icon.to_string_lossy().to_string());
    }
    let dir = config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let fallback = dir.join("app.ico");
    if !fallback.is_file() {
        let _ = std::fs::write(&fallback, EMBEDDED_APP_ICO);
    }
    fallback.to_string_lossy().to_string()
}

impl Component for FlowMapperApp {
    type Input = FlowMapperWindowInput;
    type Message = Message;

    fn create(input: &Self::Input, ctx: &ComponentContext<Self>) -> Self {
        let (snapshot, last_tray_mapping_state, last_tray_profile_name) = {
            let shared = input.shared.borrow();
            let snap = shared.service.live_snapshot();
            let enabled = shared.service.is_injection_enabled();
            let profile = shared.app.draft().profile_name.clone();
            (snap, enabled, profile)
        };

        let mut this = Self {
            shared: Rc::clone(&input.shared),
            shell_sender: input.shell_sender.clone(),
            _drop_guard: WindowDropGuard {
                shell_sender: input.shell_sender.clone(),
            },
            snapshot,
            new_profile_name: String::new(),
            new_game_name: String::new(),
            new_game_exe: String::new(),
            detected_games: Vec::new(),
            binding_modal: BindingModalState {
                open: false,
                control: None,
                editor: ActionEditorDraft::default(),
            },
            combo_modal: ComboModalState {
                open: false,
                editing_id: None,
                name: String::new(),
                buttons: Vec::new(),
                editor: ActionEditorDraft::default(),
            },
            clear_confirm_open: false,
            delete_profile_target: None,
            last_tray_mapping_state,
            last_tray_profile_name,
            tick_timer: None,
        };
        let dark = this.effective_is_dark();
        this.shared.borrow().service.set_osk_dark_theme(dark);
        this.schedule_tick(ctx);
        this
    }

    fn update(&mut self, message: Message, ctx: &ComponentContext<Self>) {
        match message {
            Message::Tick => {
                {
                    let mut shared = self.shared.borrow_mut();
                    self.snapshot = shared.service.live_snapshot();
                    let next_status = shared.updater.status();
                    if next_status != shared.update_status {
                        if let UpdateStatus::UpdateAvailable(ref info) = next_status {
                            if shared.update_notified_version.as_deref()
                                != Some(info.version.as_str())
                            {
                                shared.update_notified_version = Some(info.version.clone());
                                let ver = info.version.clone();
                                shared.app.set_info(format!(
                                    "Update available: Flow Mapper v{ver} is ready on GitHub."
                                ));
                            }
                        }
                        shared.update_status = next_status;
                    }
                }
                self.sync_tray_if_needed();
                self.schedule_tick(ctx);
            }
            Message::ColorSchemeChanged(scheme) => {
                let dark = scheme == ColorScheme::Dark;
                let effective = {
                    let mut shared = self.shared.borrow_mut();
                    shared.system_is_dark = dark;
                    match shared.app.settings.theme {
                        ThemeMode::Dark => true,
                        ThemeMode::Light => false,
                        ThemeMode::System => dark,
                    }
                };
                self.shared.borrow().service.set_osk_dark_theme(effective);
            }
            Message::Navigate(tag) => {
                if !tag.is_empty() {
                    self.shared.borrow_mut().active_nav = tag;
                }
            }
            Message::SetPaneOpen(open) => self.shared.borrow_mut().pane_open = open,
            Message::SetMappingTab(tab) => self.shared.borrow_mut().mapping_tab = tab,
            Message::ToggleInjection => {
                {
                    let mut shared = self.shared.borrow_mut();
                    let next = !shared.service.is_injection_enabled();
                    shared.service.set_injection_enabled(next);
                    self.snapshot.telemetry.injection_enabled = next;
                    shared.app.set_info(if next {
                        "Mapping resumed. Controller input is active."
                    } else {
                        "Mapping paused. All synthetic keys and buttons released."
                    });
                }
                self.sync_tray_if_needed();
            }
            Message::ToggleOsk => {
                let mut shared = self.shared.borrow_mut();
                shared.service.toggle_osk();
                let label = shared.service.osk_kind().display_name();
                shared.app.set_info(format!("Toggled {label}."));
            }
            Message::TriggerSystemAction(action) => {
                let mut shared = self.shared.borrow_mut();
                shared.service.trigger_system_action(action);
                shared
                    .app
                    .set_info(format!("Triggered action: {}.", action.short_label()));
            }
            Message::Undo => self.shared.borrow_mut().app.undo(),
            Message::Apply => {
                {
                    let mut shared = self.shared.borrow_mut();
                    let applied = shared.app.apply();
                    shared.service.apply_config(&applied);
                }
                self.sync_tray_if_needed();
            }
            Message::ApplyRecommendedDefaults => {
                self.shared.borrow_mut().app.apply_recommended_defaults();
            }
            Message::ResetPointer => self.shared.borrow_mut().app.reset_pointer_settings(),
            Message::ExportProfile => {
                let file_name = format!(
                    "{}.json",
                    self.shared.borrow().app.draft().profile_name
                );
                if let Some(path) = FileDialog::new()
                    .set_title("Export Flow Mapper Profile")
                    .add_filter("JSON profile", &["json"])
                    .set_file_name(&file_name)
                    .save_file()
                {
                    let mut shared = self.shared.borrow_mut();
                    if let Err(err) = shared.app.save_to_file(&path) {
                        shared
                            .app
                            .set_error(format!("Failed to export profile: {err}"));
                    }
                }
            }
            Message::ImportProfile => {
                if let Some(path) = FileDialog::new()
                    .set_title("Import Flow Mapper Profile")
                    .add_filter("JSON profile", &["json"])
                    .pick_file()
                {
                    let mut shared = self.shared.borrow_mut();
                    if let Err(err) = shared.app.load_from_file(&path) {
                        shared
                            .app
                            .set_error(format!("Could not import profile: {err}"));
                    }
                }
            }
            Message::RequestClearMappings => {
                let mut shared = self.shared.borrow_mut();
                if shared.app.draft().assigned_count() == 0 {
                    shared.app.set_info("Draft has no mappings to clear.");
                } else if shared.app.settings.confirm_clear {
                    self.clear_confirm_open = true;
                } else {
                    shared.app.clear_mappings();
                }
            }
            Message::ClearDialogClosed(res) => {
                self.clear_confirm_open = false;
                if res == ContentDialogResult::Primary {
                    self.shared.borrow_mut().app.clear_mappings();
                }
            }
            Message::SetStickMode(stick, mode) => {
                self.shared.borrow_mut().app.set_stick_mode(stick, mode);
            }
            Message::SetSensitivity(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.sensitivity = (v * 20.0).round() / 20.0);
            }
            Message::SetDeadZone(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.dead_zone = (v * 100.0).round() / 100.0);
            }
            Message::SetOuterDeadZone(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.outer_dead_zone = (v * 100.0).round() / 100.0);
            }
            Message::SetScrollSpeed(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.scroll_speed = v.round());
            }
            Message::SetTriggerThreshold(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.trigger_threshold = (v * 20.0).round() / 20.0);
            }
            Message::SetAccelEnabled(checked) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_pointer(true, |p| p.acceleration_enabled = checked);
            }
            Message::SetAccelExponent(v) => {
                let mut shared = self.shared.borrow_mut();
                let push = !shared.app.is_dirty();
                shared
                    .app
                    .update_pointer(push, |p| p.acceleration_exponent = (v * 20.0).round() / 20.0);
            }
            Message::SetInvertX(checked) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_pointer(true, |p| p.invert_x = checked);
            }
            Message::SetInvertY(checked) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_pointer(true, |p| p.invert_y = checked);
            }
            // Binding editor
            Message::OpenMappingEditor(ctrl) => {
                let action = {
                    let mut shared = self.shared.borrow_mut();
                    shared.app.selected_control = Some(ctrl);
                    shared.app.draft().get_mapping(ctrl)
                };
                self.binding_modal = BindingModalState {
                    open: true,
                    control: Some(ctrl),
                    editor: ActionEditorDraft::from_action(action),
                };
            }
            Message::EditorKindChanged(idx) => self.current_editor_mut().kind_index = idx,
            Message::EditorKeyChanged(idx) => self.current_editor_mut().key_index = idx,
            Message::EditorModCtrl(v) => self.current_editor_mut().modifiers.ctrl = v,
            Message::EditorModShift(v) => self.current_editor_mut().modifiers.shift = v,
            Message::EditorModAlt(v) => self.current_editor_mut().modifiers.alt = v,
            Message::EditorModWin(v) => self.current_editor_mut().modifiers.win = v,
            Message::EditorMouseChanged(idx) => self.current_editor_mut().mouse_index = idx,
            Message::EditorScrollChanged(idx) => self.current_editor_mut().scroll_index = idx,
            Message::EditorSystemActionChanged(idx) => {
                self.current_editor_mut().system_action_index = idx;
            }
            Message::BindingDialogClosed(res) => {
                if res == ContentDialogResult::Primary {
                    if let Some(ctrl) = self.binding_modal.control {
                        let action = self.binding_modal.editor.to_action();
                        self.shared.borrow_mut().app.set_mapping(ctrl, action);
                    }
                }
                self.binding_modal.open = false;
            }
            // Combo editor
            Message::OpenNewComboEditor => {
                self.combo_modal = ComboModalState {
                    open: true,
                    editing_id: None,
                    name: "New Shortcut Combo".to_string(),
                    buttons: vec![ControlId::Back, ControlId::FaceA],
                    editor: ActionEditorDraft::from_action(OutputAction::SystemAction {
                        action: SystemAction::StartMenu,
                    }),
                };
            }
            Message::OpenEditComboEditor(id) => {
                let existing = self
                    .shared
                    .borrow()
                    .app
                    .draft()
                    .combos
                    .iter()
                    .find(|c| c.id == id)
                    .cloned();
                if let Some(existing) = existing {
                    self.combo_modal = ComboModalState {
                        open: true,
                        editing_id: Some(existing.id),
                        name: existing.name,
                        buttons: existing.buttons,
                        editor: ActionEditorDraft::from_action(existing.action),
                    };
                }
            }
            Message::ComboNameChanged(name) => self.combo_modal.name = name,
            Message::ComboToggleButton(ctrl) => {
                if let Some(pos) = self.combo_modal.buttons.iter().position(|&b| b == ctrl) {
                    self.combo_modal.buttons.remove(pos);
                } else if self.combo_modal.buttons.len() < 4 {
                    self.combo_modal.buttons.push(ctrl);
                }
            }
            Message::ToggleCombo { id, enabled } => {
                self.shared.borrow_mut().app.toggle_combo(&id, enabled);
            }
            Message::DeleteCombo(id) => self.shared.borrow_mut().app.delete_combo(&id),
            Message::ResetDefaultCombos => {
                self.shared.borrow_mut().app.reset_default_combos();
            }
            Message::ComboDialogClosed(res) => {
                if res == ContentDialogResult::Primary && self.combo_modal.buttons.len() >= 2 {
                    let id = self.combo_modal.editing_id.clone().unwrap_or_else(|| {
                        let slug: String = self
                            .combo_modal
                            .name
                            .chars()
                            .filter(|c| c.is_alphanumeric())
                            .collect::<String>()
                            .to_lowercase();
                        let nanos = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.subsec_nanos())
                            .unwrap_or(0);
                        format!("{}_{}", if slug.is_empty() { "combo" } else { &slug }, nanos)
                    });
                    let combo = ButtonCombo {
                        id,
                        name: if self.combo_modal.name.trim().is_empty() {
                            "Custom Combo".to_string()
                        } else {
                            self.combo_modal.name.trim().to_string()
                        },
                        enabled: true,
                        buttons: self.combo_modal.buttons.clone(),
                        action: self.combo_modal.editor.to_action(),
                    };
                    self.shared.borrow_mut().app.upsert_combo(combo);
                } else if res == ContentDialogResult::Primary {
                    self.shared
                        .borrow_mut()
                        .app
                        .set_error("Please select at least 2 buttons for a combo chord.");
                }
                self.combo_modal.open = false;
            }
            // Profiles
            Message::SetNewProfileName(name) => self.new_profile_name = name,
            Message::CreateProfile { copy_current } => {
                let target = self.new_profile_name.trim().to_string();
                let res = self
                    .shared
                    .borrow_mut()
                    .app
                    .create_profile(&target, copy_current);
                match res {
                    Ok(_) => {
                        {
                            let shared = self.shared.borrow();
                            let cfg = shared.app.draft().clone();
                            shared.service.apply_config(&cfg);
                        }
                        self.new_profile_name.clear();
                        self.sync_tray_if_needed();
                    }
                    Err(err) => self
                        .shared
                        .borrow_mut()
                        .app
                        .set_error(format!("Could not create profile: {err}")),
                }
            }
            Message::SwitchProfile(name) => {
                let res = self.shared.borrow_mut().app.switch_profile(&name);
                match res {
                    Ok(cfg) => {
                        self.shared.borrow().service.apply_config(&cfg);
                        self.sync_tray_if_needed();
                    }
                    Err(err) => self
                        .shared
                        .borrow_mut()
                        .app
                        .set_error(format!("Could not load profile '{name}': {err}")),
                }
            }
            Message::RequestDeleteProfile(name) => self.delete_profile_target = Some(name),
            Message::DeleteProfileDialogClosed(res) => {
                let target = self.delete_profile_target.take();
                if res == ContentDialogResult::Primary {
                    if let Some(name) = target {
                        let del_res = self.shared.borrow_mut().app.delete_profile(&name);
                        match del_res {
                            Ok(Some(next_cfg)) => {
                                self.shared.borrow().service.apply_config(&next_cfg);
                                self.sync_tray_if_needed();
                            }
                            Ok(None) => {}
                            Err(err) => self
                                .shared
                                .borrow_mut()
                                .app
                                .set_error(format!("Could not delete profile '{name}': {err}")),
                        }
                    }
                }
            }
            Message::OpenConfigFolder => {
                let dir = config_dir();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(err) = Command::new("explorer.exe").arg(&dir).spawn() {
                    self.shared
                        .borrow_mut()
                        .app
                        .set_error(format!("Could not open folder: {err}"));
                }
            }
            // Games auto-pause
            Message::SetAutoPauseForGames(enabled) => {
                {
                    let mut shared = self.shared.borrow_mut();
                    shared
                        .app
                        .update_settings(|s| s.auto_pause_for_games = enabled);
                    shared.app.set_info(if enabled {
                        "Game auto-pause enabled."
                    } else {
                        "Game auto-pause disabled."
                    });
                }
                self.sync_game_guard_to_service();
            }
            Message::SetNewGameName(name) => self.new_game_name = name,
            Message::SetNewGameExe(exe) => self.new_game_exe = exe,
            Message::AddGameManual => {
                let rule = GameRule::new(&self.new_game_name, &self.new_game_exe, "Manual");
                self.add_game_rule(rule);
                self.new_game_name.clear();
                self.new_game_exe.clear();
            }
            Message::BrowseGameExe => {
                if let Some(path) = FileDialog::new()
                    .set_title("Select Game Executable")
                    .add_filter("Windows Executable", &["exe"])
                    .pick_file()
                {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Game")
                        .to_string();
                    let fname = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                    let rule = GameRule::new(stem, fname, "Manual");
                    self.add_game_rule(rule);
                }
            }
            Message::ScanInstalledGames => {
                let found = scan_installed_games();
                let count = found.len();
                self.detected_games = found;
                self.shared.borrow_mut().app.set_info(if count == 0 {
                    "No Steam or Epic Games manifests found on this PC. Use Browse .exe... to add games manually.".to_string()
                } else {
                    format!("Found {count} installed game(s). Click '+ Add' to watch them.")
                });
            }
            Message::AddDetectedGame(rule) => self.add_game_rule(rule),
            Message::ToggleGameRule { id, enabled } => {
                self.shared.borrow_mut().app.update_settings(|s| {
                    if let Some(r) = s.game_rules.iter_mut().find(|r| r.id == id) {
                        r.enabled = enabled;
                    }
                });
                self.sync_game_guard_to_service();
            }
            Message::RemoveGameRule(id) => {
                {
                    let mut shared = self.shared.borrow_mut();
                    shared
                        .app
                        .update_settings(|s| s.game_rules.retain(|r| r.id == id));
                    shared.app.set_info("Removed game from auto-pause list.");
                }
                self.sync_game_guard_to_service();
            }
            // Devices
            Message::SelectDevice(dev_id) => {
                self.shared.borrow_mut().app.set_preferred_device(dev_id);
            }
            Message::TestRumble { slot, left, right } => {
                if slot >= 0 {
                    self.shared
                        .borrow()
                        .service
                        .trigger_rumble(slot as u32, left, right, 320);
                }
            }
            // Settings
            Message::SetRunAtStartup(enabled) => match startup::set_run_at_startup(enabled) {
                Ok(()) => {
                    let mut shared = self.shared.borrow_mut();
                    shared.run_at_startup = enabled;
                    shared.app.set_info(if enabled {
                        "Flow Mapper will launch minimized to the system tray at Windows sign-in."
                    } else {
                        "Removed Flow Mapper from Windows startup."
                    });
                }
                Err(err) => {
                    let mut shared = self.shared.borrow_mut();
                    shared.run_at_startup = startup::is_run_at_startup_enabled();
                    shared
                        .app
                        .set_error(format!("Startup setting failed: {err}"));
                }
            },
            Message::SetMinimizeToTrayOnClose(enabled) => {
                let mut shared = self.shared.borrow_mut();
                shared
                    .app
                    .update_settings(|s| s.minimize_to_tray_on_close = enabled);
                shared.app.set_info(if enabled {
                    "Closing the window will minimize Flow Mapper to the system tray."
                } else {
                    "Closing the window will exit Flow Mapper completely."
                });
            }
            Message::SetTheme(mode) => {
                let effective = {
                    let mut shared = self.shared.borrow_mut();
                    shared.app.update_settings(|s| s.theme = mode);
                    shared
                        .app
                        .set_info(format!("Theme set to {}.", mode.display_name()));
                    match mode {
                        ThemeMode::Dark => true,
                        ThemeMode::Light => false,
                        ThemeMode::System => shared.system_is_dark,
                    }
                };
                self.shared.borrow().service.set_osk_dark_theme(effective);
            }
            Message::SetPollingIndex(idx) => {
                let mut shared = self.shared.borrow_mut();
                shared.app.update_settings(|s| s.set_polling_index(idx));
                let hz = shared.app.settings.polling_rate_hz;
                shared.service.set_polling_rate_hz(hz);
                shared
                    .app
                    .set_info(format!("Polling rate updated to {hz} Hz."));
            }
            Message::SetStartPaused(v) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_settings(|s| s.start_paused = v);
            }
            Message::SetConfirmClear(v) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_settings(|s| s.confirm_clear = v);
            }
            Message::SetLogVerbose(v) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_settings(|s| s.log_verbose = v);
            }
            Message::SetAutoOskEnabled(v) => {
                {
                    let mut shared = self.shared.borrow_mut();
                    shared
                        .app
                        .update_settings(|s| s.auto_osk_enabled = v);
                    shared.app.set_info(if v {
                        "Auto On-Screen Keyboard enabled."
                    } else {
                        "Auto On-Screen Keyboard disabled."
                    });
                }
                self.sync_osk_to_service();
            }
            Message::SetOskKind(kind) => {
                {
                    let mut shared = self.shared.borrow_mut();
                    shared.app.update_settings(|s| s.osk_kind = kind);
                    shared
                        .app
                        .set_info(format!("Keyboard set to {}.", kind.display_name()));
                }
                self.sync_osk_to_service();
            }
            Message::SetAutoOskHideOnBlur(v) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_settings(|s| s.auto_osk_hide_on_blur = v);
                self.sync_osk_to_service();
            }
            Message::SetOskIgnoreSelf(v) => {
                self.shared
                    .borrow_mut()
                    .app
                    .update_settings(|s| s.osk_ignore_self = v);
                self.sync_osk_to_service();
            }
            Message::CheckForUpdates => {
                let mut shared = self.shared.borrow_mut();
                shared.updater.check_in_background();
                shared.update_status = UpdateStatus::Checking;
                shared
                    .app
                    .set_info("Checking GitHub Releases for updates...");
            }
            Message::SetAutoCheckUpdates(v) => {
                let mut shared = self.shared.borrow_mut();
                shared
                    .app
                    .update_settings(|s| s.auto_check_updates = v);
                shared.app.set_info(if v {
                    "Automatic update checks enabled."
                } else {
                    "Automatic update checks disabled."
                });
            }
            Message::OpenUrl(url) => {
                if let Err(err) = open_url(&url) {
                    self.shared.borrow_mut().app.set_error(err);
                }
            }
        }
    }

    fn view(&self, _input: &Self::Input, ctx: &mut ViewContext<Self>) -> View {
        ctx.on_color_scheme(ctx.callback(Message::ColorSchemeChanged));

        let shared = self.shared.borrow();
        let app = &shared.app;
        let active_nav = shared.active_nav.as_str();
        let pane_open = shared.pane_open;
        let mapping_tab = shared.mapping_tab;
        let run_at_startup = shared.run_at_startup;
        let update_status = &shared.update_status;
        let window_icon_path = shared.window_icon_path.as_str();

        let visuals = WindowVisuals::new()
            .backdrop(SystemBackdrop::Mica)
            .theme(match app.settings.theme {
                ThemeMode::System => WindowTheme::System,
                ThemeMode::Light => WindowTheme::Light,
                ThemeMode::Dark => WindowTheme::Dark,
            })
            .client_size(1280.0, 860.0)
            .constraints(WindowConstraints {
                min_width: Some(960.0),
                min_height: Some(640.0),
                max_width: None,
                max_height: None,
            })
            .icon(window_icon_path);
        ctx.window_visuals(visuals);
        ctx.window_title("Flow Mapper");

        let is_dark = match app.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => shared.system_is_dark,
        };
        let c = UiColors::for_scheme(is_dark);
        let live = &self.snapshot.state;
        let active_enabled = self.snapshot.telemetry.injection_enabled;
        let paused_by_game = self.snapshot.telemetry.paused_by_game.as_deref();

        let page_title = match active_nav {
            "live" => "Live Controls",
            "configure" => "Configure Mappings",
            "combos" => "Combos & Shortcuts",
            "games" => "Games (Auto-Pause)",
            "pointer" => "Pointer & Sticks",
            "profiles" => "Profiles",
            "devices" => "Devices & Test",
            "settings" => "Settings",
            "about" => "About Flow Mapper",
            _ => "Live Controls",
        };

        let page_body: View = match active_nav {
            "live" => build_live_page(app, &self.snapshot, c, ctx),
            "configure" => build_configure_page(app, &self.snapshot, mapping_tab, c, ctx),
            "combos" => build_combos_page(app, &self.snapshot, c, ctx),
            "games" => build_games_page(
                app,
                &self.snapshot,
                &self.new_game_name,
                &self.new_game_exe,
                &self.detected_games,
                c,
                ctx,
            ),
            "pointer" => build_pointer_page(app, &self.snapshot, c, ctx),
            "profiles" => build_profiles_page(app, &self.new_profile_name, c, ctx),
            "devices" => build_devices_page(app, &self.snapshot, c, ctx),
            "settings" => build_settings_page(
                app,
                &self.snapshot,
                run_at_startup,
                update_status,
                c,
                ctx,
            ),
            "about" => build_about_page(app, update_status, c, ctx),
            _ => build_live_page(app, &self.snapshot, c, ctx),
        };

        let content_header = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .margin(Thickness::new(24.0, 12.0, 24.0, 6.0))
            .children((
                StackPanel::new().spacing(2.0).grid_column(0).children((
                    TextBlock::new()
                        .text(page_title)
                        .font_size(22.0)
                        .font_weight(FontWeight::BOLD),
                    TextBlock::new()
                        .text(format!(
                            "Profile: {}{}",
                            app.draft().profile_name,
                            if app.is_dirty() {
                                "  ·  Unsaved draft changes"
                            } else {
                                ""
                            }
                        ))
                        .font_size(11.5)
                        .foreground(if app.is_dirty() {
                            c.warning
                        } else {
                            c.muted_text
                        }),
                )),
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .grid_column(1)
                    .children((
                        if let UpdateStatus::UpdateAvailable(info) = update_status {
                            View::from(
                                Button::new()
                                    .content(format!("↑ Update v{}", info.version))
                                    .on_click(ctx.message(Message::Navigate("about".into()))),
                            )
                        } else {
                            TextBlock::new().text("").into()
                        },
                        if let Some(game) = paused_by_game {
                            View::from(pill(
                                format!("⏸ Game Active: {game}"),
                                c.warning_soft,
                                c.warning,
                                c.warning,
                            ))
                        } else {
                            View::from(pill(
                                if live.connected {
                                    format!("● {} · {}", live.device_name, live.battery.summary())
                                } else {
                                    "○ No controller".to_string()
                                },
                                if live.connected {
                                    c.success_soft
                                } else {
                                    c.subtle_bg
                                },
                                if live.connected {
                                    c.success
                                } else {
                                    c.muted_text
                                },
                                if live.connected { c.success } else { c.border },
                            ))
                        },
                        Button::new()
                            .content(if active_enabled {
                                "Mapping: Active"
                            } else {
                                "Mapping: Paused"
                            })
                            .style(if active_enabled && paused_by_game.is_none() {
                                ButtonStyle::Accent
                            } else {
                                ButtonStyle::Default
                            })
                            .on_click(ctx.message(Message::ToggleInjection)),
                    )),
            ));

        let status_bar = Border::new()
            .background(ThemeBrush::CardBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .padding(Thickness::xy(20.0, 7.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .children((
                        TextBlock::new()
                            .text(&app.status_message)
                            .font_size(11.5)
                            .foreground(if app.status_is_error {
                                c.warning
                            } else {
                                c.muted_text
                            })
                            .vertical_alignment(VerticalAlignment::Center)
                            .grid_column(0),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .grid_column(1)
                            .children((
                                if app.is_dirty() {
                                    View::from(
                                        Button::new()
                                            .content("Apply Draft")
                                            .style(ButtonStyle::Accent)
                                            .on_click(ctx.message(Message::Apply)),
                                    )
                                } else {
                                    TextBlock::new().text("").into()
                                },
                                TextBlock::new()
                                    .text(format!(
                                        "OSK: {}  ·  Games: {}  ·  {} Hz",
                                        if app.settings.auto_osk_enabled {
                                            "Auto"
                                        } else {
                                            "Manual"
                                        },
                                        app.settings.game_rules.len(),
                                        self.snapshot.telemetry.actual_poll_hz
                                    ))
                                    .font_family("Consolas")
                                    .font_size(11.0)
                                    .foreground(c.muted_text)
                                    .vertical_alignment(VerticalAlignment::Center),
                            )),
                    )),
            );

        let main_pane = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .children((
                content_header.grid_row(0),
                ScrollView::new()
                    .grid_row(1)
                    .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .content(
                        Border::new()
                            .padding(Thickness::new(24.0, 4.0, 24.0, 16.0))
                            .content(page_body),
                    ),
                status_bar.grid_row(2),
            ));

        let nav = NavigationView::new()
            .grid_row(1)
            .pane_display_mode(NavigationViewPaneDisplayMode::Left)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .is_settings_visible(false)
            .open_pane_length(220.0)
            .is_pane_open(pane_open)
            .on_is_pane_open_changed(ctx.callback(Message::SetPaneOpen))
            .on_selected_tag_changed(ctx.callback(|tag: Option<Rc<str>>| {
                Message::Navigate(tag.map(|s| s.to_string()).unwrap_or_default())
            }))
            .menu_items((
                NavigationViewItem::new()
                    .tag("live")
                    .icon(Icon::symbol(Symbol::Play))
                    .content("Live Controls")
                    .is_selected(active_nav == "live"),
                NavigationViewItem::new()
                    .tag("configure")
                    .icon(Icon::symbol(Symbol::Edit))
                    .content("Configure")
                    .is_selected(active_nav == "configure"),
                NavigationViewItem::new()
                    .tag("combos")
                    .icon(Icon::symbol(Symbol::Keyboard))
                    .content("Combos & Shortcuts")
                    .is_selected(active_nav == "combos"),
                NavigationViewItem::new()
                    .tag("games")
                    .icon(Icon::symbol(Symbol::Pause))
                    .content("Games (Auto-Pause)")
                    .is_selected(active_nav == "games"),
                NavigationViewItem::new()
                    .tag("pointer")
                    .icon(Icon::symbol(Symbol::Target))
                    .content("Pointer & Sticks")
                    .is_selected(active_nav == "pointer"),
                NavigationViewItem::new()
                    .tag("profiles")
                    .icon(Icon::symbol(Symbol::List))
                    .content("Profiles")
                    .is_selected(active_nav == "profiles"),
                NavigationViewItem::new()
                    .tag("devices")
                    .icon(Icon::symbol(Symbol::Manage))
                    .content("Devices & Test")
                    .is_selected(active_nav == "devices"),
            ))
            .footer_menu_items((
                NavigationViewItem::new()
                    .tag("about")
                    .icon(Icon::symbol(Symbol::Help))
                    .content("About & Updates")
                    .is_selected(active_nav == "about"),
                NavigationViewItem::new()
                    .tag("settings")
                    .icon(Icon::symbol(Symbol::Setting))
                    .content("Settings")
                    .is_selected(active_nav == "settings"),
            ))
            .content(main_pane);

        // Native ContentDialogs
        let binding_dialog = ContentDialog::new()
            .is_open(self.binding_modal.open)
            .title(
                self.binding_modal
                    .control
                    .map(|ctrl| format!("Edit Binding — {}", ctrl.display_name()))
                    .unwrap_or_else(|| "Edit Binding".to_string()),
            )
            .primary_button_text("Save Binding")
            .close_button_text("Cancel")
            .default_button(ContentDialogButton::Primary)
            .content(self.build_action_editor_form(&self.binding_modal.editor, c, ctx))
            .on_closed(ctx.callback(Message::BindingDialogClosed));

        let combo_buttons_view: Vec<View> = ControlId::ALL
            .iter()
            .copied()
            .filter(|ctrl| !matches!(ctrl, ControlId::Guide | ControlId::Touchpad))
            .map(|ctrl| {
                let active = self.combo_modal.buttons.contains(&ctrl);
                Button::new()
                    .content(ctrl.short_label())
                    .style(if active {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(ctx.message(Message::ComboToggleButton(ctrl)))
                    .into()
            })
            .collect();

        let combo_form = StackPanel::new().spacing(10.0).min_width(420.0).children((
            TextBlock::new()
                .text("Combo Name")
                .font_size(12.0)
                .font_weight(FontWeight::SEMI_BOLD),
            TextBox::new()
                .text(&self.combo_modal.name)
                .on_text_changed(ctx.callback(|s: Rc<str>| Message::ComboNameChanged(s.to_string()))),
            TextBlock::new()
                .text(format!(
                    "Trigger Buttons (select 2–4): {}",
                    if self.combo_modal.buttons.is_empty() {
                        "None".to_string()
                    } else {
                        self.combo_modal
                            .buttons
                            .iter()
                            .map(|b| b.short_label())
                            .collect::<Vec<_>>()
                            .join(" + ")
                    }
                ))
                .font_size(12.0)
                .font_weight(FontWeight::SEMI_BOLD),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children(combo_buttons_view.iter().take(8).cloned().collect::<Vec<_>>()),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children(combo_buttons_view.iter().skip(8).cloned().collect::<Vec<_>>()),
            self.build_action_editor_form(&self.combo_modal.editor, c, ctx),
        ));

        let combo_dialog = ContentDialog::new()
            .is_open(self.combo_modal.open)
            .title(if self.combo_modal.editing_id.is_some() {
                "Edit Shortcut Combo"
            } else {
                "New Shortcut Combo"
            })
            .primary_button_text("Save Combo")
            .close_button_text("Cancel")
            .is_primary_button_enabled(self.combo_modal.buttons.len() >= 2)
            .default_button(ContentDialogButton::Primary)
            .content(combo_form)
            .on_closed(ctx.callback(Message::ComboDialogClosed));

        let clear_dialog = ContentDialog::new()
            .is_open(self.clear_confirm_open)
            .title("Clear All Draft Mappings?")
            .primary_button_text("Clear Mappings")
            .close_button_text("Cancel")
            .content(
                TextBlock::new()
                    .text(format!(
                        "This removes {} assigned button/stick mappings from your draft. You can still Undo or skip Apply.",
                        app.draft().assigned_count()
                    ))
                    .text_wrapping(TextWrapping::Wrap),
            )
            .on_closed(ctx.callback(Message::ClearDialogClosed));

        let delete_dialog = ContentDialog::new()
            .is_open(self.delete_profile_target.is_some())
            .title("Delete Profile?")
            .primary_button_text("Delete")
            .close_button_text("Cancel")
            .content(
                TextBlock::new()
                    .text(format!(
                        "Permanently delete profile '{}' from disk?",
                        self.delete_profile_target.as_deref().unwrap_or("")
                    ))
                    .text_wrapping(TextWrapping::Wrap),
            )
            .on_closed(ctx.callback(Message::DeleteProfileDialogClosed));

        let title_bar = TitleBar::new()
            .title("Flow Mapper")
            .subtitle(format!("v{APP_VERSION} · Native WinUI 3 · {}", app.draft().profile_name))
            .icon(app_icon());

        let root = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((title_bar.grid_row(0), nav));

        let active_dialog = if self.binding_modal.open {
            binding_dialog
        } else if self.combo_modal.open {
            combo_dialog
        } else if self.clear_confirm_open {
            clear_dialog
        } else {
            delete_dialog
        };

        root.content_dialog(active_dialog)
    }
}
