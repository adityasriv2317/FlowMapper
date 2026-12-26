use super::state::{BatteryInfo, ControllerCapabilities, ControllerState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub slot: u32,
    pub connected: bool,
    pub battery: BatteryInfo,
    pub capabilities: ControllerCapabilities,
}

/// Abstraction over a hardware controller backend (e.g., XInput).
pub trait ControllerBackend: Send {
    /// Discover all controller slots (0..4) with live connection & battery metadata.
    fn enumerate_devices(&mut self) -> Vec<DeviceInfo>;

    /// Poll the specified device (or auto-select the first connected device if `None`).
    fn poll(&mut self, preferred_device_id: Option<&str>, trigger_threshold: f32) -> ControllerState;

    /// Drive rumble/vibration motors on the given slot (`0.0..=1.0`).
    fn set_vibration(&mut self, slot: u32, left: f32, right: f32);
}
