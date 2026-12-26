mod gamepad;
mod live_view;
mod pages;
mod palette;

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
    build_combos_page, build_configure_page, build_devices_page, build_games_page,
    build_pointer_page, build_profiles_page, build_settings_page,
};
use crate::ui::palette::{app_icon, pill, UiColors};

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
    SetTheme(ThemeMode),
    SetPollingIndex(usize),
    SetStartPaused(bool),
    SetConfirmClear(bool),
    SetLogVerbose(bool),
    SetAutoOskEnabled(bool),
    SetOskKind(OskKeyboardKind),
    SetAutoOskHideOnBlur(bool),
    SetOskIgnoreSelf(bool),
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
    app: ApplicationState,
    service: ControllerService,
    snapshot: LiveSnapshot,
    active_nav: String,
    pane_open: bool,
    mapping_tab: usize,
    system_is_dark: bool,
    run_at_startup: bool,
    new_profile_name: String,
    new_game_name: String,
    new_game_exe: String,
    detected_games: Vec<GameRule>,
    binding_modal: BindingModalState,
    combo_modal: ComboModalState,
    clear_confirm_open: bool,
    delete_profile_target: Option<String>,
    tick_timer: Option<ComponentTimer>,
    window_icon_path: Option<String>,
}

impl FlowMapperApp {
    fn schedule_tick(&mut self, ctx: &ComponentContext<Self>) {
        // 33 ms (~30 Hz) keeps the dynamic real-time tab buttery smooth with minimal CPU.
        self.tick_timer = Some(ctx.set_local_timeout(Duration::from_millis(33), || Message::Tick));
    }

    fn effective_is_dark(&self) -> bool {
        match self.app.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => self.system_is_dark,
        }
    }

    fn reactor_theme(&self) -> WindowTheme {
        match self.app.settings.theme {
            ThemeMode::System => WindowTheme::System,
            ThemeMode::Light => WindowTheme::Light,
            ThemeMode::Dark => WindowTheme::Dark,
        }
    }

    fn sync_osk_to_service(&self) {
        self.service
            .update_osk_config(self.app.settings.osk_config());
    }

    fn sync_game_guard_to_service(&self) {
        self.service.update_game_guard(
            self.app.settings.auto_pause_for_games,
            self.app.settings.game_rules.clone(),
        );
    }

    fn add_game_rule(&mut self, rule: GameRule) {
        if rule.exe_name.is_empty() {
            self.app.set_error("Enter a valid executable name (e.g. cs2.exe).");
            return;
        }
        if self
            .app
            .settings
            .game_rules
            .iter()
            .any(|r| r.exe_name == rule.exe_name)
        {
            self.app
                .set_info(format!("'{}' is already in the game list.", rule.exe_name));
            return;
        }
        let name = rule.name.clone();
        self.app.update_settings(|s| s.game_rules.push(rule));
        self.sync_game_guard_to_service();
        self.app
            .set_info(format!("Added '{name}' to auto-pause game list."));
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

fn find_runtime_icon_path() -> Option<String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("app.ico");
            if sibling.is_file() {
                return Some(sibling.to_string_lossy().to_string());
            }
        }
    }
    let cwd_icon = std::path::Path::new("assets/app.ico");
    if cwd_icon.is_file() {
        return Some(
            std::fs::canonicalize(cwd_icon)
                .ok()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| cwd_icon.to_string_lossy().to_string()),
        );
    }
    None
}

impl Component for FlowMapperApp {
    type Input = ();
    type Message = Message;

    fn create(_input: &(), ctx: &ComponentContext<Self>) -> Self {
        let mut settings = load_settings();
        diagnostics::init_tracing(settings.log_verbose);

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
        let snapshot = service.live_snapshot();
        let app = ApplicationState::new(initial_cfg, settings, startup_notice);
        let run_at_startup = startup::is_run_at_startup_enabled();

        let mut this = Self {
            app,
            service,
            snapshot,
            active_nav: "live".to_string(),
            pane_open: true,
            mapping_tab: 0,
            system_is_dark: true,
            run_at_startup,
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
            tick_timer: None,
            window_icon_path: find_runtime_icon_path(),
        };
        this.schedule_tick(ctx);
        this
    }

    fn update(&mut self, message: Message, ctx: &ComponentContext<Self>) {
        match message {
            Message::Tick => {
                self.snapshot = self.service.live_snapshot();
                self.schedule_tick(ctx);
            }
            Message::ColorSchemeChanged(scheme) => {
                self.system_is_dark = scheme == ColorScheme::Dark;
            }
            Message::Navigate(tag) => {
                if !tag.is_empty() {
                    self.active_nav = tag;
                }
            }
            Message::SetPaneOpen(open) => self.pane_open = open,
            Message::SetMappingTab(tab) => self.mapping_tab = tab,
            Message::ToggleInjection => {
                let next = !self.service.is_injection_enabled();
                self.service.set_injection_enabled(next);
                self.snapshot.telemetry.injection_enabled = next;
                self.app.set_info(if next {
                    "Mapping resumed. Controller input is active."
                } else {
                    "Mapping paused. All synthetic keys and buttons released."
                });
            }
            Message::ToggleOsk => {
                self.service.toggle_osk();
                self.app.set_info(format!(
                    "Toggled {}.",
                    self.service.osk_kind().display_name()
                ));
            }
            Message::TriggerSystemAction(action) => {
                self.service.trigger_system_action(action);
                self.app
                    .set_info(format!("Triggered action: {}.", action.short_label()));
            }
            Message::Undo => self.app.undo(),
            Message::Apply => {
                let applied = self.app.apply();
                self.service.apply_config(&applied);
            }
            Message::ApplyRecommendedDefaults => self.app.apply_recommended_defaults(),
            Message::ResetPointer => self.app.reset_pointer_settings(),
            Message::ExportProfile => {
                let file_name = format!("{}.json", self.app.draft().profile_name);
                if let Some(path) = FileDialog::new()
                    .set_title("Export Flow Mapper Profile")
                    .add_filter("JSON profile", &["json"])
                    .set_file_name(&file_name)
                    .save_file()
                {
                    if let Err(err) = self.app.save_to_file(&path) {
                        self.app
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
                    if let Err(err) = self.app.load_from_file(&path) {
                        self.app
                            .set_error(format!("Could not import profile: {err}"));
                    }
                }
            }
            Message::RequestClearMappings => {
                if self.app.draft().assigned_count() == 0 {
                    self.app.set_info("Draft has no mappings to clear.");
                } else if self.app.settings.confirm_clear {
                    self.clear_confirm_open = true;
                } else {
                    self.app.clear_mappings();
                }
            }
            Message::ClearDialogClosed(res) => {
                self.clear_confirm_open = false;
                if res == ContentDialogResult::Primary {
                    self.app.clear_mappings();
                }
            }
            Message::SetStickMode(stick, mode) => self.app.set_stick_mode(stick, mode),
            Message::SetSensitivity(v) => {
                let push = !self.app.is_dirty();
                self.app
                    .update_pointer(push, |p| p.sensitivity = (v * 20.0).round() / 20.0);
            }
            Message::SetDeadZone(v) => {
                let push = !self.app.is_dirty();
                self.app
                    .update_pointer(push, |p| p.dead_zone = (v * 100.0).round() / 100.0);
            }
            Message::SetOuterDeadZone(v) => {
                let push = !self.app.is_dirty();
                self.app
                    .update_pointer(push, |p| p.outer_dead_zone = (v * 100.0).round() / 100.0);
            }
            Message::SetScrollSpeed(v) => {
                let push = !self.app.is_dirty();
                self.app.update_pointer(push, |p| p.scroll_speed = v.round());
            }
            Message::SetTriggerThreshold(v) => {
                let push = !self.app.is_dirty();
                self.app
                    .update_pointer(push, |p| p.trigger_threshold = (v * 20.0).round() / 20.0);
            }
            Message::SetAccelEnabled(checked) => {
                self.app
                    .update_pointer(true, |p| p.acceleration_enabled = checked);
            }
            Message::SetAccelExponent(v) => {
                let push = !self.app.is_dirty();
                self.app
                    .update_pointer(push, |p| p.acceleration_exponent = (v * 20.0).round() / 20.0);
            }
            Message::SetInvertX(checked) => {
                self.app.update_pointer(true, |p| p.invert_x = checked);
            }
            Message::SetInvertY(checked) => {
                self.app.update_pointer(true, |p| p.invert_y = checked);
            }
            // Binding editor
            Message::OpenMappingEditor(ctrl) => {
                self.app.selected_control = Some(ctrl);
                let action = self.app.draft().get_mapping(ctrl);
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
                        self.app.set_mapping(ctrl, action);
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
                if let Some(existing) = self.app.draft().combos.iter().find(|c| c.id == id).cloned()
                {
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
            Message::ToggleCombo { id, enabled } => self.app.toggle_combo(&id, enabled),
            Message::DeleteCombo(id) => self.app.delete_combo(&id),
            Message::ResetDefaultCombos => self.app.reset_default_combos(),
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
                    self.app.upsert_combo(combo);
                } else if res == ContentDialogResult::Primary {
                    self.app
                        .set_error("Please select at least 2 buttons for a combo chord.");
                }
                self.combo_modal.open = false;
            }
            // Profiles
            Message::SetNewProfileName(name) => self.new_profile_name = name,
            Message::CreateProfile { copy_current } => {
                let target = self.new_profile_name.trim().to_string();
                match self.app.create_profile(&target, copy_current) {
                    Ok(_) => {
                        let cfg = self.app.draft().clone();
                        self.service.apply_config(&cfg);
                        self.new_profile_name.clear();
                    }
                    Err(err) => self
                        .app
                        .set_error(format!("Could not create profile: {err}")),
                }
            }
            Message::SwitchProfile(name) => match self.app.switch_profile(&name) {
                Ok(cfg) => self.service.apply_config(&cfg),
                Err(err) => self
                    .app
                    .set_error(format!("Could not load profile '{name}': {err}")),
            },
            Message::RequestDeleteProfile(name) => self.delete_profile_target = Some(name),
            Message::DeleteProfileDialogClosed(res) => {
                let target = self.delete_profile_target.take();
                if res == ContentDialogResult::Primary {
                    if let Some(name) = target {
                        match self.app.delete_profile(&name) {
                            Ok(Some(next_cfg)) => self.service.apply_config(&next_cfg),
                            Ok(None) => {}
                            Err(err) => self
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
                    self.app.set_error(format!("Could not open folder: {err}"));
                }
            }
            // Games auto-pause
            Message::SetAutoPauseForGames(enabled) => {
                self.app
                    .update_settings(|s| s.auto_pause_for_games = enabled);
                self.sync_game_guard_to_service();
                self.app.set_info(if enabled {
                    "Game auto-pause enabled."
                } else {
                    "Game auto-pause disabled."
                });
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
                self.app.set_info(if count == 0 {
                    "No Steam or Epic Games manifests found on this PC. Use Browse .exe... to add games manually.".to_string()
                } else {
                    format!("Found {count} installed game(s). Click '+ Add' to watch them.")
                });
            }
            Message::AddDetectedGame(rule) => self.add_game_rule(rule),
            Message::ToggleGameRule { id, enabled } => {
                self.app.update_settings(|s| {
                    if let Some(r) = s.game_rules.iter_mut().find(|r| r.id == id) {
                        r.enabled = enabled;
                    }
                });
                self.sync_game_guard_to_service();
            }
            Message::RemoveGameRule(id) => {
                self.app
                    .update_settings(|s| s.game_rules.retain(|r| r.id != id));
                self.sync_game_guard_to_service();
                self.app.set_info("Removed game from auto-pause list.");
            }
            // Devices
            Message::SelectDevice(dev_id) => self.app.set_preferred_device(dev_id),
            Message::TestRumble { slot, left, right } => {
                if slot >= 0 {
                    self.service.trigger_rumble(slot as u32, left, right, 320);
                }
            }
            // Settings
            Message::SetRunAtStartup(enabled) => match startup::set_run_at_startup(enabled) {
                Ok(()) => {
                    self.run_at_startup = enabled;
                    self.app.set_info(if enabled {
                        "Flow Mapper will launch automatically at Windows sign-in."
                    } else {
                        "Removed Flow Mapper from Windows startup."
                    });
                }
                Err(err) => {
                    self.run_at_startup = startup::is_run_at_startup_enabled();
                    self.app.set_error(format!("Startup setting failed: {err}"));
                }
            },
            Message::SetTheme(mode) => {
                self.app.update_settings(|s| s.theme = mode);
                self.app
                    .set_info(format!("Theme set to {}.", mode.display_name()));
            }
            Message::SetPollingIndex(idx) => {
                self.app.update_settings(|s| s.set_polling_index(idx));
                let hz = self.app.settings.polling_rate_hz;
                self.service.set_polling_rate_hz(hz);
                self.app
                    .set_info(format!("Polling rate updated to {hz} Hz."));
            }
            Message::SetStartPaused(v) => self.app.update_settings(|s| s.start_paused = v),
            Message::SetConfirmClear(v) => self.app.update_settings(|s| s.confirm_clear = v),
            Message::SetLogVerbose(v) => self.app.update_settings(|s| s.log_verbose = v),
            Message::SetAutoOskEnabled(v) => {
                self.app.update_settings(|s| s.auto_osk_enabled = v);
                self.sync_osk_to_service();
                self.app.set_info(if v {
                    "Auto On-Screen Keyboard enabled."
                } else {
                    "Auto On-Screen Keyboard disabled."
                });
            }
            Message::SetOskKind(kind) => {
                self.app.update_settings(|s| s.osk_kind = kind);
                self.sync_osk_to_service();
                self.app
                    .set_info(format!("Keyboard set to {}.", kind.display_name()));
            }
            Message::SetAutoOskHideOnBlur(v) => {
                self.app.update_settings(|s| s.auto_osk_hide_on_blur = v);
                self.sync_osk_to_service();
            }
            Message::SetOskIgnoreSelf(v) => {
                self.app.update_settings(|s| s.osk_ignore_self = v);
                self.sync_osk_to_service();
            }
        }
    }

    fn view(&self, _input: &(), ctx: &mut ViewContext<Self>) -> View {
        ctx.on_color_scheme(ctx.callback(Message::ColorSchemeChanged));

        let mut visuals = WindowVisuals::new()
            .backdrop(SystemBackdrop::Mica)
            .theme(self.reactor_theme())
            .client_size(1280.0, 860.0)
            .constraints(WindowConstraints {
                min_width: Some(960.0),
                min_height: Some(640.0),
                max_width: None,
                max_height: None,
            });
        if let Some(ref icon_path) = self.window_icon_path {
            visuals = visuals.icon(icon_path.as_str());
        }
        ctx.window_visuals(visuals);
        ctx.window_title("Flow Mapper");

        let c = UiColors::for_scheme(self.effective_is_dark());
        let live = &self.snapshot.state;
        let active_enabled = self.snapshot.telemetry.injection_enabled;
        let paused_by_game = self.snapshot.telemetry.paused_by_game.as_deref();

        let page_title = match self.active_nav.as_str() {
            "live" => "Live Controls",
            "configure" => "Configure Mappings",
            "combos" => "Combos & Shortcuts",
            "games" => "Games (Auto-Pause)",
            "pointer" => "Pointer & Sticks",
            "profiles" => "Profiles",
            "devices" => "Devices & Test",
            "settings" => "Settings",
            _ => "Live Controls",
        };

        let page_body: View = match self.active_nav.as_str() {
            "live" => build_live_page(&self.app, &self.snapshot, c, ctx),
            "configure" => {
                build_configure_page(&self.app, &self.snapshot, self.mapping_tab, c, ctx)
            }
            "combos" => build_combos_page(&self.app, &self.snapshot, c, ctx),
            "games" => build_games_page(
                &self.app,
                &self.snapshot,
                &self.new_game_name,
                &self.new_game_exe,
                &self.detected_games,
                c,
                ctx,
            ),
            "pointer" => build_pointer_page(&self.app, &self.snapshot, c, ctx),
            "profiles" => build_profiles_page(&self.app, &self.new_profile_name, c, ctx),
            "devices" => build_devices_page(&self.app, &self.snapshot, c, ctx),
            "settings" => {
                build_settings_page(&self.app, &self.snapshot, self.run_at_startup, c, ctx)
            }
            _ => build_live_page(&self.app, &self.snapshot, c, ctx),
        };

        let content_header = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .margin(Thickness::new(24.0, 14.0, 24.0, 8.0))
            .children((
                StackPanel::new().spacing(2.0).grid_column(0).children((
                    TextBlock::new()
                        .text(page_title)
                        .font_size(22.0)
                        .font_weight(FontWeight::BOLD),
                    TextBlock::new()
                        .text(format!(
                            "Profile: {}{}",
                            self.app.draft().profile_name,
                            if self.app.is_dirty() {
                                "  ·  Unsaved draft changes"
                            } else {
                                ""
                            }
                        ))
                        .font_size(11.5)
                        .foreground(if self.app.is_dirty() {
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
                            .text(&self.app.status_message)
                            .font_size(11.5)
                            .foreground(if self.app.status_is_error {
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
                                if self.app.is_dirty() {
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
                                        if self.app.settings.auto_osk_enabled {
                                            "Auto"
                                        } else {
                                            "Manual"
                                        },
                                        self.app.settings.game_rules.len(),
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
                            .padding(Thickness::new(24.0, 4.0, 24.0, 20.0))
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
            .is_pane_open(self.pane_open)
            .on_is_pane_open_changed(ctx.callback(Message::SetPaneOpen))
            .on_selected_tag_changed(ctx.callback(|tag: Option<Rc<str>>| {
                Message::Navigate(tag.map(|s| s.to_string()).unwrap_or_default())
            }))
            .menu_items((
                NavigationViewItem::new()
                    .tag("live")
                    .icon(Icon::symbol(Symbol::Play))
                    .content("Live Controls")
                    .is_selected(self.active_nav == "live"),
                NavigationViewItem::new()
                    .tag("configure")
                    .icon(Icon::symbol(Symbol::Edit))
                    .content("Configure")
                    .is_selected(self.active_nav == "configure"),
                NavigationViewItem::new()
                    .tag("combos")
                    .icon(Icon::symbol(Symbol::Keyboard))
                    .content("Combos & Shortcuts")
                    .is_selected(self.active_nav == "combos"),
                NavigationViewItem::new()
                    .tag("games")
                    .icon(Icon::symbol(Symbol::Pause))
                    .content("Games (Auto-Pause)")
                    .is_selected(self.active_nav == "games"),
                NavigationViewItem::new()
                    .tag("pointer")
                    .icon(Icon::symbol(Symbol::Target))
                    .content("Pointer & Sticks")
                    .is_selected(self.active_nav == "pointer"),
                NavigationViewItem::new()
                    .tag("profiles")
                    .icon(Icon::symbol(Symbol::List))
                    .content("Profiles")
                    .is_selected(self.active_nav == "profiles"),
                NavigationViewItem::new()
                    .tag("devices")
                    .icon(Icon::symbol(Symbol::Manage))
                    .content("Devices & Test")
                    .is_selected(self.active_nav == "devices"),
            ))
            .footer_menu_items((NavigationViewItem::new()
                .tag("settings")
                .icon(Icon::symbol(Symbol::Setting))
                .content("Settings")
                .is_selected(self.active_nav == "settings"),))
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
                        self.app.draft().assigned_count()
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
            .subtitle(format!("v0.3 · Native WinUI 3 · {}", self.app.draft().profile_name))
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
