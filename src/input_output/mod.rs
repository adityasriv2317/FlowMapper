use std::collections::BTreeSet;
use std::mem::size_of;
use tracing::{debug, warn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    MOUSE_EVENT_FLAGS, VIRTUAL_KEY, VK_0, VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_9,
    VK_A, VK_B, VK_BACK, VK_C, VK_CAPITAL, VK_CONTROL, VK_D, VK_DELETE, VK_DOWN, VK_E, VK_END,
    VK_ESCAPE, VK_F, VK_F1, VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7,
    VK_F8, VK_F9, VK_G, VK_H, VK_HOME, VK_I, VK_INSERT, VK_J, VK_K, VK_L, VK_LEFT, VK_LWIN, VK_M,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP, VK_MENU, VK_N,
    VK_NEXT, VK_O, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7,
    VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS, VK_P, VK_PRIOR, VK_Q, VK_R, VK_RETURN,
    VK_RIGHT, VK_S, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_T, VK_TAB, VK_U, VK_UP, VK_V,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, VK_W, VK_X, VK_Y, VK_Z,
};

use crate::mapping::{DigitalOutput, KeyCode, KeyModifiers, MouseButton, ScrollDirection, SystemAction};

const XBUTTON1: u32 = 0x0001;
const XBUTTON2: u32 = 0x0002;
const WHEEL_DELTA: f32 = 120.0;

/// Win32 `SendInput` sink that tracks all currently held synthetic keys/buttons
/// so they are always released on disconnect, pause, config swap, or shutdown.
#[derive(Default)]
pub struct InputOutputService {
    held: BTreeSet<DigitalOutput>,
    move_accum_x: f32,
    move_accum_y: f32,
    scroll_accum_y: f32,
    scroll_accum_x: f32,
    last_send_warning_logged: bool,
}

impl InputOutputService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn held_outputs(&self) -> Vec<DigitalOutput> {
        self.held.iter().copied().collect()
    }

    pub fn press(&mut self, output: DigitalOutput) {
        if self.held.insert(output) {
            self.send_digital(output, true);
        }
    }

    pub fn release(&mut self, output: DigitalOutput) {
        if self.held.remove(&output) {
            self.send_digital(output, false);
        }
    }

    /// Fire a clean one-shot modifier + key chord (`mods down -> key down -> key up -> mods up`).
    pub fn send_key_combo(&mut self, modifiers: KeyModifiers, key: KeyCode) {
        let mods = modifiers.as_keys();
        let mut batch = Vec::with_capacity(mods.len() * 2 + 2);
        for &m in &mods {
            batch.push(key_input(m, true));
        }
        batch.push(key_input(key, true));
        batch.push(key_input(key, false));
        for &m in mods.iter().rev() {
            batch.push(key_input(m, false));
        }
        self.send_batch(&batch);
    }

    /// Execute a built-in Windows/mouse system action.
    /// Returns `true` if handled as an OS input, or `false` if caller handles it (e.g. OSK, pause toggle).
    pub fn execute_system_action(&mut self, action: SystemAction) -> bool {
        if action == SystemAction::DoubleClickLeft {
            let batch = [
                mouse_button_input(MouseButton::Left, true),
                mouse_button_input(MouseButton::Left, false),
                mouse_button_input(MouseButton::Left, true),
                mouse_button_input(MouseButton::Left, false),
            ];
            self.send_batch(&batch);
            return true;
        }
        if let Some((mods, key)) = action.key_sequence() {
            self.send_key_combo(mods, key);
            return true;
        }
        false
    }

    /// Accumulate fractional pointer deltas and emit integer `MOUSEEVENTF_MOVE` events.
    pub fn move_pointer(&mut self, dx: f32, dy: f32) {
        self.move_accum_x += dx;
        self.move_accum_y += dy;
        let ix = self.move_accum_x.trunc() as i32;
        let iy = self.move_accum_y.trunc() as i32;
        if ix == 0 && iy == 0 {
            return;
        }
        self.move_accum_x -= ix as f32;
        self.move_accum_y -= iy as f32;

        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: ix,
                    dy: iy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        self.send_batch(&[input]);
    }

    /// Accumulate smooth scroll deltas (in wheel notches, where 1.0 = one detent = 120 units).
    pub fn scroll(&mut self, dx_notches: f32, dy_notches: f32) {
        self.scroll_accum_x += dx_notches * WHEEL_DELTA;
        self.scroll_accum_y += dy_notches * WHEEL_DELTA;
        let mut batch = Vec::new();

        let iy = self.scroll_accum_y.trunc() as i32;
        if iy != 0 {
            self.scroll_accum_y -= iy as f32;
            batch.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: iy as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        let ix = self.scroll_accum_x.trunc() as i32;
        if ix != 0 {
            self.scroll_accum_x -= ix as f32;
            batch.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: ix as u32,
                        dwFlags: MOUSEEVENTF_HWHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        if !batch.is_empty() {
            self.send_batch(&batch);
        }
    }

    pub fn scroll_direction_step(&mut self, dir: ScrollDirection, notches: f32) {
        match dir {
            ScrollDirection::Up => self.scroll(0.0, notches),
            ScrollDirection::Down => self.scroll(0.0, -notches),
            ScrollDirection::Left => self.scroll(-notches, 0.0),
            ScrollDirection::Right => self.scroll(notches, 0.0),
        }
    }

    /// Release all currently held synthetic keys and mouse buttons and reset accumulators.
    pub fn release_all(&mut self) {
        if !self.held.is_empty() {
            let to_release: Vec<DigitalOutput> = self.held.iter().copied().collect();
            debug!(count = to_release.len(), "Releasing all held synthetic inputs");
            for output in to_release {
                self.send_digital(output, false);
            }
            self.held.clear();
        }
        self.move_accum_x = 0.0;
        self.move_accum_y = 0.0;
        self.scroll_accum_x = 0.0;
        self.scroll_accum_y = 0.0;
    }

    fn send_digital(&mut self, output: DigitalOutput, down: bool) {
        let input = match output {
            DigitalOutput::Key(key) => key_input(key, down),
            DigitalOutput::Mouse(button) => mouse_button_input(button, down),
        };
        self.send_batch(&[input]);
    }

    fn send_batch(&mut self, inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        // Safety: inputs is a valid slice of initialized Win32 INPUT structs.
        let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
        if sent != inputs.len() as u32 {
            if !self.last_send_warning_logged {
                warn!(
                    expected = inputs.len(),
                    sent,
                    "SendInput was blocked (target window may be elevated / UIPI protected)"
                );
                self.last_send_warning_logged = true;
            }
        } else {
            self.last_send_warning_logged = false;
        }
    }
}

impl Drop for InputOutputService {
    fn drop(&mut self) {
        self.release_all();
    }
}

/// Send a single virtual key press + release via `SendInput`.
pub fn tap_key(key: KeyCode) {
    let inputs = [key_input(key, true), key_input(key, false)];
    unsafe {
        let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// Send Unicode text (letters, digits, symbols) via `KEYEVENTF_UNICODE` so output
/// matches the displayed keycap regardless of physical keyboard CapsLock/layout state.
pub fn send_unicode_text(text: &str) {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
        }
    }
}

fn key_input(key: KeyCode, down: bool) -> INPUT {
    let flags = if down {
        KEYBD_EVENT_FLAGS(0)
    } else {
        KEYEVENTF_KEYUP
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: to_virtual_key(key),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse_button_input(button: MouseButton, down: bool) -> INPUT {
    let (flags, data): (MOUSE_EVENT_FLAGS, u32) = match (button, down) {
        (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
        (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::X1, true) => (MOUSEEVENTF_XDOWN, XBUTTON1),
        (MouseButton::X1, false) => (MOUSEEVENTF_XUP, XBUTTON1),
        (MouseButton::X2, true) => (MOUSEEVENTF_XDOWN, XBUTTON2),
        (MouseButton::X2, false) => (MOUSEEVENTF_XUP, XBUTTON2),
    };
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn to_virtual_key(key: KeyCode) -> VIRTUAL_KEY {
    match key {
        KeyCode::A => VK_A, KeyCode::B => VK_B, KeyCode::C => VK_C, KeyCode::D => VK_D,
        KeyCode::E => VK_E, KeyCode::F => VK_F, KeyCode::G => VK_G, KeyCode::H => VK_H,
        KeyCode::I => VK_I, KeyCode::J => VK_J, KeyCode::K => VK_K, KeyCode::L => VK_L,
        KeyCode::M => VK_M, KeyCode::N => VK_N, KeyCode::O => VK_O, KeyCode::P => VK_P,
        KeyCode::Q => VK_Q, KeyCode::R => VK_R, KeyCode::S => VK_S, KeyCode::T => VK_T,
        KeyCode::U => VK_U, KeyCode::V => VK_V, KeyCode::W => VK_W, KeyCode::X => VK_X,
        KeyCode::Y => VK_Y, KeyCode::Z => VK_Z,
        KeyCode::Num0 => VK_0, KeyCode::Num1 => VK_1, KeyCode::Num2 => VK_2, KeyCode::Num3 => VK_3,
        KeyCode::Num4 => VK_4, KeyCode::Num5 => VK_5, KeyCode::Num6 => VK_6, KeyCode::Num7 => VK_7,
        KeyCode::Num8 => VK_8, KeyCode::Num9 => VK_9,
        KeyCode::Space => VK_SPACE,
        KeyCode::Enter => VK_RETURN,
        KeyCode::Escape => VK_ESCAPE,
        KeyCode::Tab => VK_TAB,
        KeyCode::Backspace => VK_BACK,
        KeyCode::Delete => VK_DELETE,
        KeyCode::Insert => VK_INSERT,
        KeyCode::Home => VK_HOME,
        KeyCode::End => VK_END,
        KeyCode::PageUp => VK_PRIOR,
        KeyCode::PageDown => VK_NEXT,
        KeyCode::Up => VK_UP,
        KeyCode::Down => VK_DOWN,
        KeyCode::Left => VK_LEFT,
        KeyCode::Right => VK_RIGHT,
        KeyCode::Shift => VK_SHIFT,
        KeyCode::Ctrl => VK_CONTROL,
        KeyCode::Alt => VK_MENU,
        KeyCode::Win => VK_LWIN,
        KeyCode::CapsLock => VK_CAPITAL,
        KeyCode::PrintScreen => VK_SNAPSHOT,
        KeyCode::OemPlus => VK_OEM_PLUS,
        KeyCode::OemMinus => VK_OEM_MINUS,
        KeyCode::OemPeriod => VK_OEM_PERIOD,
        KeyCode::OemComma => VK_OEM_COMMA,
        KeyCode::OemSlash => VK_OEM_2,
        KeyCode::OemSemicolon => VK_OEM_1,
        KeyCode::OemQuote => VK_OEM_7,
        KeyCode::OemBracketLeft => VK_OEM_4,
        KeyCode::OemBracketRight => VK_OEM_6,
        KeyCode::OemBackslash => VK_OEM_5,
        KeyCode::OemGrave => VK_OEM_3,
        KeyCode::F1 => VK_F1, KeyCode::F2 => VK_F2, KeyCode::F3 => VK_F3, KeyCode::F4 => VK_F4,
        KeyCode::F5 => VK_F5, KeyCode::F6 => VK_F6, KeyCode::F7 => VK_F7, KeyCode::F8 => VK_F8,
        KeyCode::F9 => VK_F9, KeyCode::F10 => VK_F10, KeyCode::F11 => VK_F11, KeyCode::F12 => VK_F12,
        KeyCode::VolumeMute => VK_VOLUME_MUTE,
        KeyCode::VolumeDown => VK_VOLUME_DOWN,
        KeyCode::VolumeUp => VK_VOLUME_UP,
        KeyCode::MediaPlayPause => VK_MEDIA_PLAY_PAUSE,
        KeyCode::MediaNextTrack => VK_MEDIA_NEXT_TRACK,
        KeyCode::MediaPrevTrack => VK_MEDIA_PREV_TRACK,
        KeyCode::MediaStop => VK_MEDIA_STOP,
    }
}
