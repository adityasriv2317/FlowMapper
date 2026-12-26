use std::path::Path;

use crate::configuration::{
    delete_named_profile, list_profiles, load_from_path, load_named_profile, save_named_profile,
    save_settings, save_to_path, AppConfig, AppSettings, ConfigError,
};
use crate::controller::{ControlId, PointerSettings, StickId, StickMode};
use crate::mapping::{find_duplicate_mappings, recommended_combos, ButtonCombo, OutputAction};

/// Manages separation between draft configuration, undo history, active configuration,
/// named profiles, and application settings.
pub struct ApplicationState {
    active: AppConfig,
    draft: AppConfig,
    undo_stack: Vec<AppConfig>,
    pub settings: AppSettings,
    pub profiles: Vec<String>,
    pub selected_control: Option<ControlId>,
    pub status_message: String,
    pub status_is_error: bool,
}

impl ApplicationState {
    pub fn new(initial: AppConfig, settings: AppSettings, startup_notice: Option<String>) -> Self {
        let mut profiles = list_profiles();
        if !profiles.iter().any(|p| p == &initial.profile_name) {
            profiles.push(initial.profile_name.clone());
            profiles.sort_by_key(|n| n.to_lowercase());
        }
        let (status_message, status_is_error) = match startup_notice {
            Some(msg) => (msg, true),
            None => (
                "Ready. Edit mappings or combos and click Apply to activate changes.".to_string(),
                false,
            ),
        };
        Self {
            active: initial.clone(),
            draft: initial,
            undo_stack: Vec::new(),
            settings,
            profiles,
            selected_control: None,
            status_message,
            status_is_error,
        }
    }

    #[cfg(test)]
    pub fn active(&self) -> &AppConfig {
        &self.active
    }

    pub fn draft(&self) -> &AppConfig {
        &self.draft
    }

    pub fn is_dirty(&self) -> bool {
        self.draft != self.active
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty() || self.is_dirty()
    }

    pub fn refresh_profiles(&mut self) {
        self.profiles = list_profiles();
    }

    pub fn duplicate_warning(&self) -> Option<String> {
        let dups = find_duplicate_mappings(&self.draft.typed_mappings());
        if dups.is_empty() {
            return None;
        }
        let summary: Vec<String> = dups
            .into_iter()
            .map(|(action, controls)| {
                let names: Vec<&str> = controls.into_iter().map(|c| c.short_label()).collect();
                format!("{} ({})", action.display_name(), names.join(", "))
            })
            .collect();
        Some(format!("Duplicate outputs: {}", summary.join("; ")))
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.draft.clone());
    }

    pub fn set_mapping(&mut self, control: ControlId, action: OutputAction) {
        if self.draft.get_mapping(control) == action {
            return;
        }
        self.push_undo();
        self.draft.set_mapping(control, action);
        self.set_info(format!(
            "Draft updated: {} -> {}. Click Apply to activate.",
            control.short_label(),
            action.display_name()
        ));
    }

    pub fn upsert_combo(&mut self, combo: ButtonCombo) {
        self.push_undo();
        if let Some(existing) = self.draft.combos.iter_mut().find(|c| c.id == combo.id) {
            *existing = combo.clone();
            self.set_info(format!("Updated combo '{}'. Click Apply to activate.", combo.name));
        } else {
            self.set_info(format!("Added combo '{}'. Click Apply to activate.", combo.name));
            self.draft.combos.push(combo);
        }
    }

    pub fn toggle_combo(&mut self, id: &str, enabled: bool) {
        if let Some(c) = self.draft.combos.iter_mut().find(|c| c.id == id) {
            if c.enabled == enabled {
                return;
            }
            let name = c.name.clone();
            self.push_undo();
            // re-borrow after push_undo
            if let Some(c2) = self.draft.combos.iter_mut().find(|c| c.id == id) {
                c2.enabled = enabled;
            }
            self.set_info(format!(
                "{} combo '{}'. Click Apply to activate.",
                if enabled { "Enabled" } else { "Disabled" },
                name
            ));
        }
    }

    pub fn delete_combo(&mut self, id: &str) {
        let idx = self.draft.combos.iter().position(|c| c.id == id);
        if let Some(idx) = idx {
            self.push_undo();
            let removed = self.draft.combos.remove(idx);
            self.set_info(format!("Removed combo '{}'. Click Apply to activate.", removed.name));
        }
    }

    pub fn reset_default_combos(&mut self) {
        self.push_undo();
        self.draft.combos = recommended_combos();
        self.set_info("Restored default Windows shortcut combos in draft. Click Apply to activate.");
    }

    pub fn set_stick_mode(&mut self, stick: StickId, mode: StickMode) {
        if self.draft.stick_mode(stick) == mode {
            return;
        }
        self.push_undo();
        self.draft.set_stick_mode(stick, mode);
        self.set_info(format!(
            "Draft updated: {} -> {}. Click Apply to activate.",
            stick.display_name(),
            mode.display_name()
        ));
    }

    pub fn set_preferred_device(&mut self, device_id: Option<String>) {
        if self.draft.controller.preferred_device_id == device_id {
            return;
        }
        self.push_undo();
        let label = device_id
            .clone()
            .unwrap_or_else(|| "Auto (first connected)".to_string());
        self.draft.controller.preferred_device_id = device_id;
        self.set_info(format!(
            "Controller selection set to '{label}' in draft. Click Apply to activate."
        ));
    }

    pub fn update_pointer<F>(&mut self, push_undo: bool, f: F)
    where
        F: FnOnce(&mut PointerSettings),
    {
        if push_undo {
            self.push_undo();
        }
        f(&mut self.draft.pointer);
        self.draft.pointer.clamp();
    }

    pub fn reset_pointer_settings(&mut self) {
        self.push_undo();
        self.draft.pointer = PointerSettings::default();
        self.set_info("Pointer & stick settings reset to defaults in draft. Click Apply.");
    }

    pub fn apply_recommended_defaults(&mut self) {
        self.push_undo();
        let preferred = self.draft.controller.preferred_device_id.clone();
        let profile_name = self.draft.profile_name.clone();
        self.draft = AppConfig::recommended_default();
        self.draft.controller.preferred_device_id = preferred;
        self.draft.profile_name = profile_name;
        self.set_info("Recommended defaults & shortcut combos loaded into draft. Click Apply to activate.");
    }

    pub fn clear_mappings(&mut self) {
        self.push_undo();
        self.draft.clear_mappings();
        self.set_info("All draft button mappings cleared. Click Undo to restore or Apply to activate.");
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.draft = prev;
            self.set_info("Reverted last draft edit.");
        } else if self.is_dirty() {
            self.draft = self.active.clone();
            self.set_info("Draft reverted to active configuration.");
        }
    }

    pub fn apply(&mut self) -> AppConfig {
        let mut candidate = self.draft.clone();
        if let Err(err) = candidate.validate_and_normalize() {
            self.set_error(format!("Cannot apply configuration: {err}"));
            return self.active.clone();
        }

        match save_named_profile(&candidate) {
            Ok(saved_name) => {
                candidate.profile_name = saved_name.clone();
                self.settings.active_profile = saved_name.clone();
                let _ = save_settings(&self.settings);
                self.draft = candidate.clone();
                self.active = candidate.clone();
                self.undo_stack.clear();
                self.refresh_profiles();
                self.set_info(format!("Applied and saved profile '{saved_name}'."));
            }
            Err(err) => {
                self.draft = candidate.clone();
                self.active = candidate.clone();
                self.undo_stack.clear();
                self.set_error(format!("Applied in memory, but failed to save profile: {err}"));
            }
        }
        candidate
    }

    pub fn save_to_file(&mut self, path: &Path) -> Result<(), ConfigError> {
        save_to_path(path, &self.draft)?;
        self.set_info(format!("Exported profile to {}.", path.display()));
        Ok(())
    }

    pub fn load_from_file(&mut self, path: &Path) -> Result<(), ConfigError> {
        let loaded = load_from_path(path)?;
        self.push_undo();
        self.draft = loaded;
        self.set_info(format!(
            "Imported profile from {} into draft. Click Apply to activate.",
            path.display()
        ));
        Ok(())
    }

    pub fn create_profile(&mut self, name: &str, copy_current: bool) -> Result<String, ConfigError> {
        let mut cfg = if copy_current {
            self.draft.clone()
        } else {
            AppConfig::recommended_default()
        };
        cfg.profile_name = name.trim().to_string();
        let clean = save_named_profile(&cfg)?;
        cfg.profile_name = clean.clone();
        self.settings.active_profile = clean.clone();
        let _ = save_settings(&self.settings);
        self.draft = cfg.clone();
        self.active = cfg;
        self.undo_stack.clear();
        self.refresh_profiles();
        self.set_info(format!("Created and activated profile '{clean}'."));
        Ok(clean)
    }

    pub fn switch_profile(&mut self, name: &str) -> Result<AppConfig, ConfigError> {
        let cfg = load_named_profile(name)?;
        self.settings.active_profile = cfg.profile_name.clone();
        let _ = save_settings(&self.settings);
        self.draft = cfg.clone();
        self.active = cfg.clone();
        self.undo_stack.clear();
        self.set_info(format!("Switched to profile '{}'.", cfg.profile_name));
        Ok(cfg)
    }

    pub fn delete_profile(&mut self, name: &str) -> Result<Option<AppConfig>, ConfigError> {
        if self.profiles.len() <= 1 {
            self.set_error("At least one profile must exist.");
            return Ok(None);
        }
        delete_named_profile(name)?;
        self.refresh_profiles();
        if self.active.profile_name == name {
            if let Some(next_name) = self.profiles.first().cloned() {
                let next_cfg = self.switch_profile(&next_name)?;
                self.set_info(format!("Deleted '{name}' and switched to '{next_name}'."));
                return Ok(Some(next_cfg));
            }
        }
        self.set_info(format!("Deleted profile '{name}'."));
        Ok(None)
    }

    pub fn update_settings<F>(&mut self, f: F)
    where
        F: FnOnce(&mut AppSettings),
    {
        f(&mut self.settings);
        self.settings.validate();
        if let Err(err) = save_settings(&self.settings) {
            self.set_error(format!("Failed to save app settings: {err}"));
        }
    }

    pub fn set_info(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_is_error = false;
    }

    pub fn set_error(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_is_error = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::KeyCode;

    #[test]
    fn undo_and_apply_preserve_draft_vs_active_separation() {
        let initial = AppConfig::recommended_default();
        let mut state = ApplicationState::new(initial.clone(), AppSettings::default(), None);
        assert!(!state.is_dirty());

        state.set_mapping(
            ControlId::FaceA,
            OutputAction::Keyboard {
                key: KeyCode::Enter,
            },
        );
        assert!(state.is_dirty());
        assert_eq!(
            state.active().get_mapping(ControlId::FaceA),
            initial.get_mapping(ControlId::FaceA)
        );

        state.undo();
        assert!(!state.is_dirty());
        assert_eq!(
            state.draft().get_mapping(ControlId::FaceA),
            initial.get_mapping(ControlId::FaceA)
        );
    }

    #[test]
    fn clear_is_undoable() {
        let initial = AppConfig::recommended_default();
        let count = initial.assigned_count();
        let mut state = ApplicationState::new(initial, AppSettings::default(), None);
        state.clear_mappings();
        assert_eq!(state.draft().assigned_count(), 0);
        state.undo();
        assert_eq!(state.draft().assigned_count(), count);
    }
}
