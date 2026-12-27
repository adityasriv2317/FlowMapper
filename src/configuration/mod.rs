use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::controller::{ControlId, PointerSettings, StickId, StickMode};
use crate::game_guard::GameRule;
use crate::mapping::{recommended_combos, ButtonCombo, KeyCode, MouseButton, OutputAction, ScrollDirection};
use crate::osk::{OskConfig, OskKeyboardKind};

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read configuration file '{path}': {source}")]
    IoRead {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write configuration file '{path}': {source}")]
    IoWrite {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in configuration: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("unsupported schema version {found} (maximum supported: {CURRENT_SCHEMA_VERSION})")]
    UnsupportedVersion { found: u32 },
    #[error("unknown control identifier in mappings: '{0}'")]
    UnknownControl(String),
    #[error("invalid profile name '{0}'")]
    InvalidProfileName(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: &'static [ThemeMode] = &[ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn display_name(self) -> &'static str {
        match self {
            ThemeMode::System => "Match Windows",
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }

    pub fn to_index(self) -> usize {
        match self {
            ThemeMode::System => 0,
            ThemeMode::Light => 1,
            ThemeMode::Dark => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => ThemeMode::Light,
            2 => ThemeMode::Dark,
            _ => ThemeMode::System,
        }
    }
}

/// Application-wide preferences stored separately from mapping profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub settings_version: u32,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub start_paused: bool,
    #[serde(default = "default_polling_rate_hz")]
    pub polling_rate_hz: u32,
    #[serde(default = "default_active_profile")]
    pub active_profile: String,
    #[serde(default = "default_true")]
    pub confirm_clear: bool,
    #[serde(default)]
    pub log_verbose: bool,
    #[serde(default = "default_true")]
    pub auto_osk_enabled: bool,
    #[serde(default)]
    pub osk_kind: OskKeyboardKind,
    #[serde(default)]
    pub auto_osk_hide_on_blur: bool,
    #[serde(default)]
    pub osk_ignore_self: bool,
    #[serde(default = "default_true")]
    pub auto_pause_for_games: bool,
    #[serde(default)]
    pub game_rules: Vec<GameRule>,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
}

fn default_polling_rate_hz() -> u32 {
    250
}

fn default_active_profile() -> String {
    "Default".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            settings_version: 1,
            theme: ThemeMode::System,
            start_paused: false,
            polling_rate_hz: default_polling_rate_hz(),
            active_profile: default_active_profile(),
            confirm_clear: true,
            log_verbose: false,
            auto_osk_enabled: true,
            osk_kind: OskKeyboardKind::ControllerKeyboard,
            auto_osk_hide_on_blur: false,
            osk_ignore_self: false,
            auto_pause_for_games: true,
            game_rules: Vec::new(),
            auto_check_updates: true,
            minimize_to_tray_on_close: true,
        }
    }
}

impl AppSettings {
    pub const POLLING_OPTIONS: &'static [u32] = &[60, 125, 250, 500];

    pub fn polling_index(&self) -> usize {
        Self::POLLING_OPTIONS
            .iter()
            .position(|&hz| hz == self.polling_rate_hz)
            .unwrap_or(2)
    }

    pub fn set_polling_index(&mut self, idx: usize) {
        self.polling_rate_hz = Self::POLLING_OPTIONS.get(idx).copied().unwrap_or(250);
    }

    pub fn osk_config(&self) -> OskConfig {
        OskConfig {
            auto_enabled: self.auto_osk_enabled,
            kind: self.osk_kind,
            hide_on_blur: self.auto_osk_hide_on_blur,
            ignore_self: self.osk_ignore_self,
        }
    }

    pub fn validate(&mut self) {
        // One-time upgrade from v0.3 settings: switch old default TouchKeyboard to the
        // new built-in controller-navigable keyboard so typing works out of the box.
        if self.settings_version < 1 {
            if self.osk_kind == OskKeyboardKind::TouchKeyboard {
                self.osk_kind = OskKeyboardKind::ControllerKeyboard;
            }
            self.settings_version = 1;
        }
        if !Self::POLLING_OPTIONS.contains(&self.polling_rate_hz) {
            self.polling_rate_hz = 250;
        }
        if self.active_profile.trim().is_empty() {
            self.active_profile = "Default".to_string();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ControllerConfig {
    pub preferred_device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub schema_version: u32,
    pub profile_name: String,
    #[serde(default)]
    pub controller: ControllerConfig,
    #[serde(default)]
    pub pointer: PointerSettings,
    #[serde(default)]
    pub left_stick_mode: StickMode,
    #[serde(default)]
    pub right_stick_mode: StickMode,
    #[serde(default)]
    pub mappings: BTreeMap<String, OutputAction>,
    #[serde(default)]
    pub combos: Vec<ButtonCombo>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::recommended_default()
    }
}

impl AppConfig {
    /// Recommended desktop-navigation defaults with rich Windows shortcut combos.
    pub fn recommended_default() -> Self {
        let mut cfg = Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            profile_name: "Default".to_string(),
            controller: ControllerConfig::default(),
            pointer: PointerSettings::default(),
            left_stick_mode: StickMode::Pointer,
            right_stick_mode: StickMode::Scroll,
            mappings: BTreeMap::new(),
            combos: recommended_combos(),
        };

        cfg.set_mapping(ControlId::FaceA, OutputAction::MouseButton { button: MouseButton::Left });
        cfg.set_mapping(ControlId::FaceB, OutputAction::MouseButton { button: MouseButton::Right });
        cfg.set_mapping(ControlId::FaceX, OutputAction::MouseButton { button: MouseButton::Middle });
        cfg.set_mapping(ControlId::FaceY, OutputAction::Keyboard { key: KeyCode::Space });
        cfg.set_mapping(ControlId::LB, OutputAction::MouseButton { button: MouseButton::X1 });
        cfg.set_mapping(ControlId::RB, OutputAction::MouseButton { button: MouseButton::X2 });
        cfg.set_mapping(ControlId::LT, OutputAction::Scroll { direction: ScrollDirection::Down });
        cfg.set_mapping(ControlId::RT, OutputAction::Scroll { direction: ScrollDirection::Up });
        cfg.set_mapping(ControlId::Back, OutputAction::Keyboard { key: KeyCode::Escape });
        cfg.set_mapping(ControlId::Start, OutputAction::Keyboard { key: KeyCode::Enter });
        cfg.set_mapping(ControlId::LeftStickClick, OutputAction::Keyboard { key: KeyCode::Ctrl });
        cfg.set_mapping(ControlId::RightStickClick, OutputAction::Keyboard { key: KeyCode::Tab });
        cfg.set_mapping(ControlId::DPadUp, OutputAction::Keyboard { key: KeyCode::Up });
        cfg.set_mapping(ControlId::DPadDown, OutputAction::Keyboard { key: KeyCode::Down });
        cfg.set_mapping(ControlId::DPadLeft, OutputAction::Keyboard { key: KeyCode::Left });
        cfg.set_mapping(ControlId::DPadRight, OutputAction::Keyboard { key: KeyCode::Right });
        cfg
    }

    pub fn set_mapping(&mut self, control: ControlId, action: OutputAction) {
        if action.is_assigned() {
            self.mappings
                .insert(control.stable_key().to_string(), action);
        } else {
            self.mappings.remove(control.stable_key());
        }
    }

    pub fn get_mapping(&self, control: ControlId) -> OutputAction {
        self.mappings
            .get(control.stable_key())
            .copied()
            .unwrap_or(OutputAction::Unassigned)
    }

    pub fn typed_mappings(&self) -> BTreeMap<ControlId, OutputAction> {
        let mut out = BTreeMap::new();
        for (key, &action) in &self.mappings {
            if let Some(id) = ControlId::from_stable_key(key) {
                if action.is_assigned() {
                    out.insert(id, action);
                }
            }
        }
        out
    }

    pub fn clear_mappings(&mut self) {
        self.mappings.clear();
        self.left_stick_mode = StickMode::Disabled;
        self.right_stick_mode = StickMode::Disabled;
    }

    pub fn stick_mode(&self, id: StickId) -> StickMode {
        match id {
            StickId::Left => self.left_stick_mode,
            StickId::Right => self.right_stick_mode,
        }
    }

    pub fn set_stick_mode(&mut self, id: StickId, mode: StickMode) {
        match id {
            StickId::Left => self.left_stick_mode = mode,
            StickId::Right => self.right_stick_mode = mode,
        }
    }

    pub fn assigned_count(&self) -> usize {
        self.mappings.values().filter(|a| a.is_assigned()).count()
            + usize::from(self.left_stick_mode != StickMode::Disabled)
            + usize::from(self.right_stick_mode != StickMode::Disabled)
    }

    /// Validate schema version, migrate v0/v1/v2 -> v3, and clamp numeric fields safely.
    pub fn validate_and_normalize(&mut self) -> Result<(), ConfigError> {
        let migrated_from_pre_v3 = self.schema_version < 3;
        if self.schema_version < CURRENT_SCHEMA_VERSION {
            self.schema_version = CURRENT_SCHEMA_VERSION;
        } else if self.schema_version > CURRENT_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedVersion {
                found: self.schema_version,
            });
        }

        for key in self.mappings.keys() {
            if ControlId::from_stable_key(key).is_none() {
                return Err(ConfigError::UnknownControl(key.clone()));
            }
        }

        self.mappings.retain(|_, action| action.is_assigned());
        if migrated_from_pre_v3 && self.combos.is_empty() {
            self.combos = recommended_combos();
        }
        self.combos.retain(|c| c.buttons.len() >= 2 && !c.id.trim().is_empty());
        self.pointer.clamp();
        if self.profile_name.trim().is_empty() {
            self.profile_name = "Default".to_string();
        }
        Ok(())
    }

    pub fn to_json_pretty(&self) -> Result<String, ConfigError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json_str(json: &str) -> Result<Self, ConfigError> {
        let mut cfg: AppConfig = serde_json::from_str(json)?;
        cfg.validate_and_normalize()?;
        Ok(cfg)
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(app_data) = std::env::var("APPDATA") {
        let new_dir = PathBuf::from(&app_data).join("FlowMapper");
        let legacy_dir = PathBuf::from(&app_data).join("InputBeams");
        if !new_dir.exists() && legacy_dir.exists() {
            // Migrate existing user profiles & settings seamlessly from InputBeams
            let _ = fs::rename(&legacy_dir, &new_dir);
        }
        new_dir
    } else {
        PathBuf::from(".flow_mapper")
    }
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn default_config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn sanitize_profile_name(name: &str) -> Result<String, ConfigError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ConfigError::InvalidProfileName(name.to_string()));
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
        .collect();
    let clean = clean.trim().to_string();
    if clean.is_empty() {
        return Err(ConfigError::InvalidProfileName(name.to_string()));
    }
    Ok(clean)
}

pub fn profile_path(name: &str) -> Result<PathBuf, ConfigError> {
    let clean = sanitize_profile_name(name)?;
    Ok(profiles_dir().join(format!("{clean}.json")))
}

fn write_atomic(path: &Path, json: &str) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::IoWrite {
                path: parent.display().to_string(),
                source,
            })?;
        }
    }
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json.as_bytes()).map_err(|source| ConfigError::IoWrite {
        path: tmp_path.display().to_string(),
        source,
    })?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(ConfigError::IoWrite {
            path: path.display().to_string(),
            source: err,
        });
    }
    Ok(())
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    if let Ok(contents) = fs::read_to_string(&path) {
        if let Ok(mut s) = serde_json::from_str::<AppSettings>(&contents) {
            s.validate();
            return s;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), ConfigError> {
    let mut normalized = settings.clone();
    normalized.validate();
    let json = serde_json::to_string_pretty(&normalized)?;
    write_atomic(&settings_path(), &json)
}

pub fn load_from_path(path: &Path) -> Result<AppConfig, ConfigError> {
    let contents = fs::read_to_string(path).map_err(|source| ConfigError::IoRead {
        path: path.display().to_string(),
        source,
    })?;
    AppConfig::from_json_str(&contents)
}

pub fn save_to_path(path: &Path, config: &AppConfig) -> Result<(), ConfigError> {
    let mut normalized = config.clone();
    normalized.validate_and_normalize()?;
    let json = normalized.to_json_pretty()?;
    write_atomic(path, &json)
}

pub fn list_profiles() -> Vec<String> {
    let dir = profiles_dir();
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

pub fn save_named_profile(config: &AppConfig) -> Result<String, ConfigError> {
    let clean = sanitize_profile_name(&config.profile_name)?;
    let mut copy = config.clone();
    copy.profile_name = clean.clone();
    let path = profile_path(&clean)?;
    save_to_path(&path, &copy)?;
    Ok(clean)
}

pub fn load_named_profile(name: &str) -> Result<AppConfig, ConfigError> {
    let path = profile_path(name)?;
    load_from_path(&path)
}

pub fn delete_named_profile(name: &str) -> Result<(), ConfigError> {
    let path = profile_path(name)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|source| ConfigError::IoWrite {
            path: path.display().to_string(),
            source,
        })?;
    }
    Ok(())
}

pub fn load_initial_config(settings: &mut AppSettings) -> (AppConfig, Option<String>) {
    let mut notice = None;
    let legacy = default_config_path();
    let existing = list_profiles();

    if existing.is_empty() {
        let initial = if legacy.exists() {
            match load_from_path(&legacy) {
                Ok(cfg) => cfg,
                Err(err) => {
                    notice = Some(format!(
                        "Loaded defaults because legacy config could not be read: {err}"
                    ));
                    AppConfig::recommended_default()
                }
            }
        } else {
            AppConfig::recommended_default()
        };
        if let Err(err) = save_named_profile(&initial) {
            notice = Some(format!("Could not save initial profile: {err}"));
        }
        settings.active_profile = initial.profile_name.clone();
        let _ = save_settings(settings);
        return (initial, notice);
    }

    let target = if existing.iter().any(|n| n == &settings.active_profile) {
        settings.active_profile.clone()
    } else {
        existing[0].clone()
    };

    match load_named_profile(&target) {
        Ok(cfg) => {
            settings.active_profile = cfg.profile_name.clone();
            (cfg, notice)
        }
        Err(err) => {
            let msg = format!("Loaded defaults because profile '{target}' could not be read: {err}");
            (AppConfig::recommended_default(), Some(msg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_default_config_with_combos() {
        let cfg = AppConfig::recommended_default();
        assert!(!cfg.combos.is_empty());
        let json = cfg.to_json_pretty().unwrap();
        let parsed = AppConfig::from_json_str(&json).unwrap();
        assert_eq!(cfg, parsed);
    }

    #[test]
    fn migrates_v2_and_seeds_default_combos() {
        let json = r#"{
            "schema_version": 2,
            "profile_name": "Legacy",
            "mappings": { "FaceA": { "kind": "mouse_button", "button": "Left" } }
        }"#;
        let cfg = AppConfig::from_json_str(json).unwrap();
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert!(!cfg.combos.is_empty());
    }

    #[test]
    fn rejects_future_schema_version() {
        let mut cfg = AppConfig::recommended_default();
        cfg.schema_version = CURRENT_SCHEMA_VERSION + 1;
        let json = serde_json::to_string(&cfg).unwrap();
        let err = AppConfig::from_json_str(&json).unwrap_err();
        assert!(matches!(err, ConfigError::UnsupportedVersion { .. }));
    }

    #[test]
    fn app_settings_defaults_minimize_to_tray_on_close_true() {
        let s: AppSettings = serde_json::from_str("{}").unwrap();
        assert!(s.minimize_to_tray_on_close);
        assert!(AppSettings::default().minimize_to_tray_on_close);
    }
}
