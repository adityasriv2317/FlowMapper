use std::collections::BTreeSet;
use serde::{Deserialize, Serialize};

/// Semantic identifiers for mappable digital controls (including analog triggers
/// treated with a configurable threshold when bound to digital actions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ControlId {
    // Shoulder and system controls
    LB,
    RB,
    LT,
    RT,
    Back,
    Start,
    Guide,
    Touchpad,
    // Stick clicks
    LeftStickClick,
    RightStickClick,
    // Face buttons
    FaceA,
    FaceB,
    FaceX,
    FaceY,
    // D-pad
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl ControlId {
    pub const ALL: &'static [ControlId] = &[
        ControlId::LB,
        ControlId::RB,
        ControlId::LT,
        ControlId::RT,
        ControlId::Back,
        ControlId::Start,
        ControlId::Guide,
        ControlId::Touchpad,
        ControlId::LeftStickClick,
        ControlId::RightStickClick,
        ControlId::FaceA,
        ControlId::FaceB,
        ControlId::FaceX,
        ControlId::FaceY,
        ControlId::DPadUp,
        ControlId::DPadDown,
        ControlId::DPadLeft,
        ControlId::DPadRight,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            ControlId::LB => "LB (Left Bumper)",
            ControlId::RB => "RB (Right Bumper)",
            ControlId::LT => "LT (Left Trigger)",
            ControlId::RT => "RT (Right Trigger)",
            ControlId::Back => "Back / View",
            ControlId::Start => "Start / Menu",
            ControlId::Guide => "Home / Guide",
            ControlId::Touchpad => "Touchpad",
            ControlId::LeftStickClick => "L3 (Left Stick Click)",
            ControlId::RightStickClick => "R3 (Right Stick Click)",
            ControlId::FaceA => "A Button",
            ControlId::FaceB => "B Button",
            ControlId::FaceX => "X Button",
            ControlId::FaceY => "Y Button",
            ControlId::DPadUp => "D-Pad Up",
            ControlId::DPadDown => "D-Pad Down",
            ControlId::DPadLeft => "D-Pad Left",
            ControlId::DPadRight => "D-Pad Right",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            ControlId::LB => "LB",
            ControlId::RB => "RB",
            ControlId::LT => "LT",
            ControlId::RT => "RT",
            ControlId::Back => "Back",
            ControlId::Start => "Start",
            ControlId::Guide => "Guide",
            ControlId::Touchpad => "Touchpad",
            ControlId::LeftStickClick => "L3",
            ControlId::RightStickClick => "R3",
            ControlId::FaceA => "A",
            ControlId::FaceB => "B",
            ControlId::FaceX => "X",
            ControlId::FaceY => "Y",
            ControlId::DPadUp => "Up",
            ControlId::DPadDown => "Down",
            ControlId::DPadLeft => "Left",
            ControlId::DPadRight => "Right",
        }
    }

    pub fn group(self) -> ControlGroup {
        match self {
            ControlId::LB
            | ControlId::RB
            | ControlId::LT
            | ControlId::RT
            | ControlId::Back
            | ControlId::Start
            | ControlId::Guide
            | ControlId::Touchpad => ControlGroup::ShoulderAndSystem,
            ControlId::LeftStickClick => ControlGroup::LeftStick,
            ControlId::RightStickClick => ControlGroup::RightStick,
            ControlId::FaceA | ControlId::FaceB | ControlId::FaceX | ControlId::FaceY => {
                ControlGroup::FaceButtons
            }
            ControlId::DPadUp
            | ControlId::DPadDown
            | ControlId::DPadLeft
            | ControlId::DPadRight => ControlGroup::DPad,
        }
    }

    pub fn stable_key(self) -> &'static str {
        match self {
            ControlId::LB => "LB",
            ControlId::RB => "RB",
            ControlId::LT => "LT",
            ControlId::RT => "RT",
            ControlId::Back => "Back",
            ControlId::Start => "Start",
            ControlId::Guide => "Guide",
            ControlId::Touchpad => "Touchpad",
            ControlId::LeftStickClick => "LeftStickClick",
            ControlId::RightStickClick => "RightStickClick",
            ControlId::FaceA => "FaceA",
            ControlId::FaceB => "FaceB",
            ControlId::FaceX => "FaceX",
            ControlId::FaceY => "FaceY",
            ControlId::DPadUp => "DPadUp",
            ControlId::DPadDown => "DPadDown",
            ControlId::DPadLeft => "DPadLeft",
            ControlId::DPadRight => "DPadRight",
        }
    }

    pub fn from_stable_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.stable_key() == key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlGroup {
    ShoulderAndSystem,
    LeftStick,
    RightStick,
    FaceButtons,
    DPad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StickId {
    Left,
    Right,
}

impl StickId {
    pub fn display_name(self) -> &'static str {
        match self {
            StickId::Left => "Left Stick",
            StickId::Right => "Right Stick",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StickMode {
    #[default]
    Disabled,
    Pointer,
    Scroll,
    ArrowKeys,
}

impl StickMode {
    pub const ALL: &'static [StickMode] = &[
        StickMode::Disabled,
        StickMode::Pointer,
        StickMode::Scroll,
        StickMode::ArrowKeys,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            StickMode::Disabled => "Disabled",
            StickMode::Pointer => "Mouse Pointer",
            StickMode::Scroll => "Scroll Wheel",
            StickMode::ArrowKeys => "Arrow Keys",
        }
    }

    pub fn to_index(self) -> i32 {
        match self {
            StickMode::Disabled => 0,
            StickMode::Pointer => 1,
            StickMode::Scroll => 2,
            StickMode::ArrowKeys => 3,
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => StickMode::Pointer,
            2 => StickMode::Scroll,
            3 => StickMode::ArrowKeys,
            _ => StickMode::Disabled,
        }
    }
}

/// Battery status reported by XInput (`XInputGetBatteryInformation`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatteryInfo {
    pub kind: String,
    pub level: String,
}

impl BatteryInfo {
    pub fn disconnected() -> Self {
        Self {
            kind: "Disconnected".to_string(),
            level: "—".to_string(),
        }
    }

    pub fn summary(&self) -> String {
        if self.level == "N/A" || self.level == "—" {
            self.kind.clone()
        } else {
            format!("{} ({})", self.kind, self.level)
        }
    }
}

/// Describes which optional controls the active controller backend exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerCapabilities {
    pub has_guide: bool,
    pub has_touchpad: bool,
    pub has_gyro: bool,
}

impl ControllerCapabilities {
    pub const XINPUT: Self = Self {
        has_guide: false,
        has_touchpad: false,
        has_gyro: false,
    };

    pub fn supports(self, control: ControlId) -> bool {
        match control {
            ControlId::Guide => self.has_guide,
            ControlId::Touchpad => self.has_touchpad,
            _ => true,
        }
    }
}

impl Default for ControllerCapabilities {
    fn default() -> Self {
        Self::XINPUT
    }
}

/// Normalized 2D stick position.
/// Coordinate convention:
/// - `x`: `-1.0` (left) ..= `+1.0` (right)
/// - `y`: `-1.0` (down) ..= `+1.0` (up)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AnalogStick {
    pub x: f32,
    pub y: f32,
}

impl AnalogStick {
    pub fn magnitude(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt().clamp(0.0, 1.0)
    }
}

/// Backend-independent canonical snapshot of a controller's state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControllerState {
    pub device_id: Option<String>,
    pub device_name: String,
    pub slot: Option<u32>,
    pub connected: bool,
    pub battery: BatteryInfo,
    pub capabilities: ControllerCapabilities,
    pub pressed_buttons: BTreeSet<ControlId>,
    pub left_stick: AnalogStick,
    pub right_stick: AnalogStick,
    /// Normalized left trigger `0.0..=1.0`.
    pub left_trigger: f32,
    /// Normalized right trigger `0.0..=1.0`.
    pub right_trigger: f32,
    pub sequence: u64,
}

impl ControllerState {
    pub fn is_pressed(&self, control: ControlId) -> bool {
        self.pressed_buttons.contains(&control)
    }
}

fn default_outer_dead_zone() -> f32 {
    0.98
}

fn default_scroll_speed() -> f32 {
    12.0
}

fn default_trigger_threshold() -> f32 {
    0.35
}

fn default_accel_exponent() -> f32 {
    1.65
}

/// Pointer and stick response settings (all provisional defaults; see docs/DECISIONS.md).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointerSettings {
    pub sensitivity: f32,
    pub dead_zone: f32,
    #[serde(default = "default_outer_dead_zone")]
    pub outer_dead_zone: f32,
    #[serde(default = "default_scroll_speed")]
    pub scroll_speed: f32,
    #[serde(default = "default_trigger_threshold")]
    pub trigger_threshold: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub acceleration_enabled: bool,
    #[serde(default = "default_accel_exponent")]
    pub acceleration_exponent: f32,
    pub gyro_enabled: bool,
}

impl Default for PointerSettings {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            dead_zone: 0.15,
            outer_dead_zone: default_outer_dead_zone(),
            scroll_speed: default_scroll_speed(),
            trigger_threshold: default_trigger_threshold(),
            invert_x: false,
            invert_y: false,
            acceleration_enabled: false,
            acceleration_exponent: default_accel_exponent(),
            gyro_enabled: false,
        }
    }
}

impl PointerSettings {
    pub const MIN_SENSITIVITY: f32 = 0.2;
    pub const MAX_SENSITIVITY: f32 = 4.0;
    pub const MIN_DEAD_ZONE: f32 = 0.0;
    pub const MAX_DEAD_ZONE: f32 = 0.4;
    pub const MIN_OUTER_DEAD_ZONE: f32 = 0.7;
    pub const MAX_OUTER_DEAD_ZONE: f32 = 1.0;
    pub const MIN_SCROLL_SPEED: f32 = 2.0;
    pub const MAX_SCROLL_SPEED: f32 = 30.0;
    pub const MIN_TRIGGER_THRESHOLD: f32 = 0.1;
    pub const MAX_TRIGGER_THRESHOLD: f32 = 0.9;
    pub const MIN_ACCEL_EXP: f32 = 1.1;
    pub const MAX_ACCEL_EXP: f32 = 2.5;
    /// Base pixels/second at full deflection when sensitivity == 1.0.
    pub const BASE_SPEED_PX_PER_SEC: f32 = 950.0;

    pub fn clamp(&mut self) {
        self.sensitivity = if self.sensitivity.is_finite() {
            self.sensitivity
                .clamp(Self::MIN_SENSITIVITY, Self::MAX_SENSITIVITY)
        } else {
            1.0
        };
        self.dead_zone = if self.dead_zone.is_finite() {
            self.dead_zone
                .clamp(Self::MIN_DEAD_ZONE, Self::MAX_DEAD_ZONE)
        } else {
            0.15
        };
        self.outer_dead_zone = if self.outer_dead_zone.is_finite() {
            self.outer_dead_zone
                .clamp(Self::MIN_OUTER_DEAD_ZONE, Self::MAX_OUTER_DEAD_ZONE)
                .max(self.dead_zone + 0.1)
                .min(1.0)
        } else {
            default_outer_dead_zone()
        };
        self.scroll_speed = if self.scroll_speed.is_finite() {
            self.scroll_speed
                .clamp(Self::MIN_SCROLL_SPEED, Self::MAX_SCROLL_SPEED)
        } else {
            default_scroll_speed()
        };
        self.trigger_threshold = if self.trigger_threshold.is_finite() {
            self.trigger_threshold
                .clamp(Self::MIN_TRIGGER_THRESHOLD, Self::MAX_TRIGGER_THRESHOLD)
        } else {
            default_trigger_threshold()
        };
        self.acceleration_exponent = if self.acceleration_exponent.is_finite() {
            self.acceleration_exponent
                .clamp(Self::MIN_ACCEL_EXP, Self::MAX_ACCEL_EXP)
        } else {
            default_accel_exponent()
        };
        // Gyro is not yet implemented; keep false when normalizing.
        self.gyro_enabled = false;
    }
}

/// Normalize a signed 16-bit XInput thumbstick axis into `-1.0..=1.0`.
/// Positive Y means up.
pub fn normalize_i16_axis(raw: i16) -> f32 {
    if raw >= 0 {
        (raw as f32 / 32767.0).clamp(0.0, 1.0)
    } else {
        (raw as f32 / 32768.0).clamp(-1.0, 0.0)
    }
}

/// Normalize an 8-bit trigger value into `0.0..=1.0`.
pub fn normalize_u8_trigger(raw: u8) -> f32 {
    (raw as f32 / 255.0).clamp(0.0, 1.0)
}

/// Apply scaled inner + outer radial dead zones so movement begins smoothly past the
/// inner threshold and reaches full output at the outer threshold.
pub fn apply_radial_dead_zones(stick: AnalogStick, inner: f32, outer: f32) -> AnalogStick {
    let dz_in = inner.clamp(0.0, 0.85);
    let dz_out = outer.clamp(dz_in + 0.05, 1.0);
    let mag = (stick.x * stick.x + stick.y * stick.y).sqrt();
    if mag <= dz_in || mag <= f32::EPSILON {
        return AnalogStick::default();
    }
    let clamped_mag = mag.min(dz_out);
    let scaled_mag = ((clamped_mag - dz_in) / (dz_out - dz_in)).clamp(0.0, 1.0);
    let scale = scaled_mag / mag;
    AnalogStick {
        x: (stick.x * scale).clamp(-1.0, 1.0),
        y: (stick.y * scale).clamp(-1.0, 1.0),
    }
}

/// Convert a normalized stick reading into screen pointer velocity (pixels/second).
/// Screen coordinates have positive X right and positive Y down, so canonical
/// positive Y (up) is negated unless `invert_y` is enabled.
pub fn compute_pointer_velocity(stick: AnalogStick, settings: PointerSettings) -> (f32, f32) {
    let filtered = apply_radial_dead_zones(stick, settings.dead_zone, settings.outer_dead_zone);
    let mag = filtered.magnitude();
    if mag <= f32::EPSILON {
        return (0.0, 0.0);
    }

    let curved_mag = if settings.acceleration_enabled {
        mag.powf(settings.acceleration_exponent)
    } else {
        mag
    };

    let dir_x = filtered.x / mag;
    let dir_y = filtered.y / mag;

    let mut vx = dir_x * curved_mag * PointerSettings::BASE_SPEED_PX_PER_SEC * settings.sensitivity;
    let mut vy = -dir_y * curved_mag * PointerSettings::BASE_SPEED_PX_PER_SEC * settings.sensitivity;

    if settings.invert_x {
        vx = -vx;
    }
    if settings.invert_y {
        vy = -vy;
    }
    (vx, vy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_axes_and_triggers() {
        assert_eq!(normalize_i16_axis(0), 0.0);
        assert!((normalize_i16_axis(32767) - 1.0).abs() < 1e-6);
        assert!((normalize_i16_axis(-32768) + 1.0).abs() < 1e-6);
        assert_eq!(normalize_u8_trigger(0), 0.0);
        assert!((normalize_u8_trigger(255) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn radial_dead_zones_suppress_jitter_and_rescale_outer_edge() {
        let inside = AnalogStick { x: 0.08, y: 0.08 };
        assert_eq!(
            apply_radial_dead_zones(inside, 0.15, 0.98),
            AnalogStick::default()
        );

        let outer_hit = AnalogStick { x: 0.85, y: 0.0 };
        let res = apply_radial_dead_zones(outer_hit, 0.15, 0.85);
        assert!((res.x - 1.0).abs() < 1e-5);

        let mid = AnalogStick { x: 0.6, y: 0.0 };
        let res_mid = apply_radial_dead_zones(mid, 0.2, 1.0);
        assert!((res_mid.x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn pointer_velocity_respects_inversion_and_acceleration() {
        let stick = AnalogStick { x: 0.5, y: 0.5 };
        let base = PointerSettings {
            sensitivity: 1.0,
            dead_zone: 0.0,
            outer_dead_zone: 1.0,
            invert_x: false,
            invert_y: false,
            acceleration_enabled: false,
            ..Default::default()
        };
        let (vx, vy) = compute_pointer_velocity(stick, base);
        assert!(vx > 0.0);
        assert!(vy < 0.0);

        let inv = PointerSettings {
            invert_x: true,
            invert_y: true,
            ..base
        };
        let (ivx, ivy) = compute_pointer_velocity(stick, inv);
        assert!((ivx + vx).abs() < 1e-3);
        assert!((ivy + vy).abs() < 1e-3);

        let accel = PointerSettings {
            acceleration_enabled: true,
            acceleration_exponent: 2.0,
            ..base
        };
        let (avx, avy) = compute_pointer_velocity(stick, accel);
        assert!(avx.abs() < vx.abs());
        assert!(avy.abs() < vy.abs());
    }
}
