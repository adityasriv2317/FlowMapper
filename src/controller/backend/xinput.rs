use std::time::{Duration, Instant};
use windows::Win32::UI::Input::XboxController::{
    XInputGetBatteryInformation, XInputGetState, XInputSetState, BATTERY_DEVTYPE_GAMEPAD,
    BATTERY_LEVEL_EMPTY, BATTERY_LEVEL_FULL, BATTERY_LEVEL_LOW, BATTERY_LEVEL_MEDIUM,
    BATTERY_TYPE_ALKALINE, BATTERY_TYPE_DISCONNECTED, BATTERY_TYPE_NIMH, BATTERY_TYPE_WIRED,
    XINPUT_BATTERY_INFORMATION, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE, XINPUT_VIBRATION,
};

use crate::controller::device::{ControllerBackend, DeviceInfo};
use crate::controller::state::{
    normalize_i16_axis, normalize_u8_trigger, AnalogStick, BatteryInfo, ControlId,
    ControllerCapabilities, ControllerState,
};

const MAX_SLOTS: usize = 4;
/// Avoid hammering disconnected XInput slots at 250 Hz (known Windows overhead).
const DISCONNECTED_PROBE_INTERVAL: Duration = Duration::from_millis(500);
const BATTERY_REFRESH_INTERVAL: Duration = Duration::from_secs(5);

pub struct XInputBackend {
    sequence: u64,
    last_slot_probe: [Option<Instant>; MAX_SLOTS],
    connected_slots: [bool; MAX_SLOTS],
    battery_cache: [BatteryInfo; MAX_SLOTS],
    last_battery_probe: [Option<Instant>; MAX_SLOTS],
}

impl Default for XInputBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl XInputBackend {
    pub fn new() -> Self {
        Self {
            sequence: 0,
            last_slot_probe: [None; MAX_SLOTS],
            connected_slots: [false; MAX_SLOTS],
            battery_cache: [
                BatteryInfo::disconnected(),
                BatteryInfo::disconnected(),
                BatteryInfo::disconnected(),
                BatteryInfo::disconnected(),
            ],
            last_battery_probe: [None; MAX_SLOTS],
        }
    }

    pub fn device_id_for_slot(slot: u32) -> String {
        format!("xinput:{slot}")
    }

    pub fn device_name_for_slot(slot: u32) -> String {
        format!("Xbox Controller (Slot {})", slot + 1)
    }

    fn read_slot(&mut self, slot: usize) -> Option<XINPUT_STATE> {
        let mut raw = XINPUT_STATE::default();
        // Safety: XInputGetState writes to a valid stack-allocated XINPUT_STATE for slot 0..4.
        let status = unsafe { XInputGetState(slot as u32, &mut raw) };
        self.last_slot_probe[slot] = Some(Instant::now());
        if status == 0 {
            self.connected_slots[slot] = true;
            Some(raw)
        } else {
            self.connected_slots[slot] = false;
            self.battery_cache[slot] = BatteryInfo::disconnected();
            self.last_battery_probe[slot] = None;
            None
        }
    }

    fn read_battery_cached(&mut self, slot: usize, now: Instant) -> BatteryInfo {
        let stale = match self.last_battery_probe[slot] {
            None => true,
            Some(last) => now.duration_since(last) >= BATTERY_REFRESH_INTERVAL,
        };
        if stale {
            let mut info = XINPUT_BATTERY_INFORMATION::default();
            // Safety: valid stack-allocated XINPUT_BATTERY_INFORMATION for slot 0..4.
            let res = unsafe {
                XInputGetBatteryInformation(slot as u32, BATTERY_DEVTYPE_GAMEPAD, &mut info)
            };
            self.last_battery_probe[slot] = Some(now);
            if res == 0 {
                let kind = match info.BatteryType {
                    BATTERY_TYPE_WIRED => "Wired",
                    BATTERY_TYPE_ALKALINE => "Alkaline",
                    BATTERY_TYPE_NIMH => "NiMH Rechargeable",
                    BATTERY_TYPE_DISCONNECTED => "Disconnected",
                    _ => "Unknown",
                }
                .to_string();
                let level = if info.BatteryType == BATTERY_TYPE_ALKALINE
                    || info.BatteryType == BATTERY_TYPE_NIMH
                {
                    match info.BatteryLevel {
                        BATTERY_LEVEL_EMPTY => "Empty",
                        BATTERY_LEVEL_LOW => "Low",
                        BATTERY_LEVEL_MEDIUM => "Medium",
                        BATTERY_LEVEL_FULL => "Full",
                        _ => "Unknown",
                    }
                    .to_string()
                } else {
                    "N/A".to_string()
                };
                self.battery_cache[slot] = BatteryInfo { kind, level };
            }
        }
        self.battery_cache[slot].clone()
    }

    fn should_probe_disconnected(&self, slot: usize, now: Instant) -> bool {
        match self.last_slot_probe[slot] {
            None => true,
            Some(last) => now.duration_since(last) >= DISCONNECTED_PROBE_INTERVAL,
        }
    }

    fn parse_state(
        &mut self,
        slot: u32,
        raw: XINPUT_STATE,
        trigger_threshold: f32,
        now: Instant,
    ) -> ControllerState {
        self.sequence = self.sequence.wrapping_add(1);
        let gp = raw.Gamepad;
        let buttons = gp.wButtons;
        let battery = self.read_battery_cached(slot as usize, now);

        let mut state = ControllerState {
            device_id: Some(Self::device_id_for_slot(slot)),
            device_name: Self::device_name_for_slot(slot),
            slot: Some(slot),
            connected: true,
            battery,
            capabilities: ControllerCapabilities::XINPUT,
            left_stick: AnalogStick {
                x: normalize_i16_axis(gp.sThumbLX),
                y: normalize_i16_axis(gp.sThumbLY),
            },
            right_stick: AnalogStick {
                x: normalize_i16_axis(gp.sThumbRX),
                y: normalize_i16_axis(gp.sThumbRY),
            },
            left_trigger: normalize_u8_trigger(gp.bLeftTrigger),
            right_trigger: normalize_u8_trigger(gp.bRightTrigger),
            sequence: self.sequence,
            ..Default::default()
        };

        let flag_map = [
            (XINPUT_GAMEPAD_A.0, ControlId::FaceA),
            (XINPUT_GAMEPAD_B.0, ControlId::FaceB),
            (XINPUT_GAMEPAD_X.0, ControlId::FaceX),
            (XINPUT_GAMEPAD_Y.0, ControlId::FaceY),
            (XINPUT_GAMEPAD_DPAD_UP.0, ControlId::DPadUp),
            (XINPUT_GAMEPAD_DPAD_DOWN.0, ControlId::DPadDown),
            (XINPUT_GAMEPAD_DPAD_LEFT.0, ControlId::DPadLeft),
            (XINPUT_GAMEPAD_DPAD_RIGHT.0, ControlId::DPadRight),
            (XINPUT_GAMEPAD_LEFT_SHOULDER.0, ControlId::LB),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER.0, ControlId::RB),
            (XINPUT_GAMEPAD_BACK.0, ControlId::Back),
            (XINPUT_GAMEPAD_START.0, ControlId::Start),
            (XINPUT_GAMEPAD_LEFT_THUMB.0, ControlId::LeftStickClick),
            (XINPUT_GAMEPAD_RIGHT_THUMB.0, ControlId::RightStickClick),
        ];

        for (mask, id) in flag_map {
            if (buttons.0 & mask) != 0 {
                state.pressed_buttons.insert(id);
            }
        }

        let thresh = trigger_threshold.clamp(0.05, 0.95);
        if state.left_trigger >= thresh {
            state.pressed_buttons.insert(ControlId::LT);
        }
        if state.right_trigger >= thresh {
            state.pressed_buttons.insert(ControlId::RT);
        }

        state
    }
}

impl ControllerBackend for XInputBackend {
    fn enumerate_devices(&mut self) -> Vec<DeviceInfo> {
        let now = Instant::now();
        let mut devices = Vec::with_capacity(MAX_SLOTS);
        for slot in 0..MAX_SLOTS {
            let connected = self.read_slot(slot).is_some();
            let battery = if connected {
                self.read_battery_cached(slot, now)
            } else {
                BatteryInfo::disconnected()
            };
            let s = slot as u32;
            devices.push(DeviceInfo {
                id: Self::device_id_for_slot(s),
                name: Self::device_name_for_slot(s),
                slot: s,
                connected,
                battery,
                capabilities: ControllerCapabilities::XINPUT,
            });
        }
        devices
    }

    fn poll(
        &mut self,
        preferred_device_id: Option<&str>,
        trigger_threshold: f32,
    ) -> ControllerState {
        let now = Instant::now();

        if let Some(pref) = preferred_device_id {
            if let Some(slot_str) = pref.strip_prefix("xinput:") {
                if let Ok(slot) = slot_str.parse::<usize>() {
                    if slot < MAX_SLOTS
                        && (self.connected_slots[slot] || self.should_probe_disconnected(slot, now))
                    {
                        if let Some(raw) = self.read_slot(slot) {
                            return self.parse_state(slot as u32, raw, trigger_threshold, now);
                        }
                    }
                    // Keep strictly targeting the selected slot when explicitly pinned.
                    if slot < MAX_SLOTS {
                        self.sequence = self.sequence.wrapping_add(1);
                        return ControllerState {
                            sequence: self.sequence,
                            ..Default::default()
                        };
                    }
                }
            }
        }

        // Auto mode: prefer already-connected slots, then periodically probe disconnected ones.
        for slot in 0..MAX_SLOTS {
            if self.connected_slots[slot] {
                if let Some(raw) = self.read_slot(slot) {
                    return self.parse_state(slot as u32, raw, trigger_threshold, now);
                }
            }
        }

        for slot in 0..MAX_SLOTS {
            if !self.connected_slots[slot] && self.should_probe_disconnected(slot, now) {
                if let Some(raw) = self.read_slot(slot) {
                    return self.parse_state(slot as u32, raw, trigger_threshold, now);
                }
            }
        }

        self.sequence = self.sequence.wrapping_add(1);
        ControllerState {
            sequence: self.sequence,
            ..Default::default()
        }
    }

    fn set_vibration(&mut self, slot: u32, left: f32, right: f32) {
        if slot >= MAX_SLOTS as u32 {
            return;
        }
        let vib = XINPUT_VIBRATION {
            wLeftMotorSpeed: (left.clamp(0.0, 1.0) * 65535.0) as u16,
            wRightMotorSpeed: (right.clamp(0.0, 1.0) * 65535.0) as u16,
        };
        // Safety: XInputSetState writes motor speeds for a valid slot index 0..4.
        unsafe {
            let _ = XInputSetState(slot, &vib);
        }
    }
}
