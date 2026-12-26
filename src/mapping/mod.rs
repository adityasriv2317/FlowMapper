use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use crate::controller::{ControlId, StickId, StickMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    // Common letters
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    // Digits
    Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
    // Navigation & editing
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    // Modifiers
    Shift,
    Ctrl,
    Alt,
    Win,
    // Punctuation & system keys
    CapsLock,
    PrintScreen,
    OemPlus,
    OemMinus,
    OemPeriod,
    OemComma,
    OemSlash,
    OemSemicolon,
    OemQuote,
    OemBracketLeft,
    OemBracketRight,
    OemBackslash,
    OemGrave,
    // Function keys
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    // Media & volume
    VolumeMute,
    VolumeDown,
    VolumeUp,
    MediaPlayPause,
    MediaNextTrack,
    MediaPrevTrack,
    MediaStop,
}

impl KeyCode {
    pub const ALL: &'static [KeyCode] = &[
        KeyCode::Space,
        KeyCode::Enter,
        KeyCode::Escape,
        KeyCode::Tab,
        KeyCode::Backspace,
        KeyCode::Delete,
        KeyCode::Insert,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Shift,
        KeyCode::Ctrl,
        KeyCode::Alt,
        KeyCode::Win,
        KeyCode::CapsLock,
        KeyCode::PrintScreen,
        KeyCode::A, KeyCode::B, KeyCode::C, KeyCode::D, KeyCode::E, KeyCode::F, KeyCode::G,
        KeyCode::H, KeyCode::I, KeyCode::J, KeyCode::K, KeyCode::L, KeyCode::M, KeyCode::N,
        KeyCode::O, KeyCode::P, KeyCode::Q, KeyCode::R, KeyCode::S, KeyCode::T, KeyCode::U,
        KeyCode::V, KeyCode::W, KeyCode::X, KeyCode::Y, KeyCode::Z,
        KeyCode::Num0, KeyCode::Num1, KeyCode::Num2, KeyCode::Num3, KeyCode::Num4,
        KeyCode::Num5, KeyCode::Num6, KeyCode::Num7, KeyCode::Num8, KeyCode::Num9,
        KeyCode::OemPlus, KeyCode::OemMinus, KeyCode::OemPeriod, KeyCode::OemComma,
        KeyCode::OemSlash, KeyCode::OemSemicolon, KeyCode::OemQuote,
        KeyCode::OemBracketLeft, KeyCode::OemBracketRight, KeyCode::OemBackslash, KeyCode::OemGrave,
        KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4, KeyCode::F5, KeyCode::F6,
        KeyCode::F7, KeyCode::F8, KeyCode::F9, KeyCode::F10, KeyCode::F11, KeyCode::F12,
        KeyCode::VolumeMute,
        KeyCode::VolumeDown,
        KeyCode::VolumeUp,
        KeyCode::MediaPlayPause,
        KeyCode::MediaNextTrack,
        KeyCode::MediaPrevTrack,
        KeyCode::MediaStop,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            KeyCode::A => "A", KeyCode::B => "B", KeyCode::C => "C", KeyCode::D => "D",
            KeyCode::E => "E", KeyCode::F => "F", KeyCode::G => "G", KeyCode::H => "H",
            KeyCode::I => "I", KeyCode::J => "J", KeyCode::K => "K", KeyCode::L => "L",
            KeyCode::M => "M", KeyCode::N => "N", KeyCode::O => "O", KeyCode::P => "P",
            KeyCode::Q => "Q", KeyCode::R => "R", KeyCode::S => "S", KeyCode::T => "T",
            KeyCode::U => "U", KeyCode::V => "V", KeyCode::W => "W", KeyCode::X => "X",
            KeyCode::Y => "Y", KeyCode::Z => "Z",
            KeyCode::Num0 => "0", KeyCode::Num1 => "1", KeyCode::Num2 => "2", KeyCode::Num3 => "3",
            KeyCode::Num4 => "4", KeyCode::Num5 => "5", KeyCode::Num6 => "6", KeyCode::Num7 => "7",
            KeyCode::Num8 => "8", KeyCode::Num9 => "9",
            KeyCode::Space => "Space",
            KeyCode::Enter => "Enter",
            KeyCode::Escape => "Escape",
            KeyCode::Tab => "Tab",
            KeyCode::Backspace => "Backspace",
            KeyCode::Delete => "Delete",
            KeyCode::Insert => "Insert",
            KeyCode::Home => "Home",
            KeyCode::End => "End",
            KeyCode::PageUp => "Page Up",
            KeyCode::PageDown => "Page Down",
            KeyCode::Up => "Arrow Up",
            KeyCode::Down => "Arrow Down",
            KeyCode::Left => "Arrow Left",
            KeyCode::Right => "Arrow Right",
            KeyCode::Shift => "Shift",
            KeyCode::Ctrl => "Ctrl",
            KeyCode::Alt => "Alt",
            KeyCode::Win => "Windows Key",
            KeyCode::CapsLock => "Caps Lock",
            KeyCode::PrintScreen => "Print Screen",
            KeyCode::OemPlus => "+ / =",
            KeyCode::OemMinus => "- / _",
            KeyCode::OemPeriod => ". / >",
            KeyCode::OemComma => ", / <",
            KeyCode::OemSlash => "/ / ?",
            KeyCode::OemSemicolon => "; / :",
            KeyCode::OemQuote => "' / \"",
            KeyCode::OemBracketLeft => "[ / {",
            KeyCode::OemBracketRight => "] / }",
            KeyCode::OemBackslash => "\\ / |",
            KeyCode::OemGrave => "` / ~",
            KeyCode::F1 => "F1", KeyCode::F2 => "F2", KeyCode::F3 => "F3", KeyCode::F4 => "F4",
            KeyCode::F5 => "F5", KeyCode::F6 => "F6", KeyCode::F7 => "F7", KeyCode::F8 => "F8",
            KeyCode::F9 => "F9", KeyCode::F10 => "F10", KeyCode::F11 => "F11", KeyCode::F12 => "F12",
            KeyCode::VolumeMute => "Volume Mute",
            KeyCode::VolumeDown => "Volume Down",
            KeyCode::VolumeUp => "Volume Up",
            KeyCode::MediaPlayPause => "Play / Pause",
            KeyCode::MediaNextTrack => "Next Track",
            KeyCode::MediaPrevTrack => "Previous Track",
            KeyCode::MediaStop => "Stop Media",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(KeyCode::Space)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }
}

/// Modifier flags for custom keyboard shortcut combos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct KeyModifiers {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub win: bool,
}

impl KeyModifiers {
    pub fn as_keys(self) -> Vec<KeyCode> {
        let mut keys = Vec::new();
        if self.ctrl {
            keys.push(KeyCode::Ctrl);
        }
        if self.shift {
            keys.push(KeyCode::Shift);
        }
        if self.alt {
            keys.push(KeyCode::Alt);
        }
        if self.win {
            keys.push(KeyCode::Win);
        }
        keys
    }

    pub fn format_prefix(self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.win {
            parts.push("Win");
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("{} + ", parts.join(" + "))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

impl MouseButton {
    pub const ALL: &'static [MouseButton] = &[
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::X1,
        MouseButton::X2,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            MouseButton::Left => "Left Click",
            MouseButton::Right => "Right Click",
            MouseButton::Middle => "Middle Click",
            MouseButton::X1 => "Mouse Back (X1)",
            MouseButton::X2 => "Mouse Forward (X2)",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(MouseButton::Left)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&b| b == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

impl ScrollDirection {
    pub const ALL: &'static [ScrollDirection] = &[
        ScrollDirection::Up,
        ScrollDirection::Down,
        ScrollDirection::Left,
        ScrollDirection::Right,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            ScrollDirection::Up => "Scroll Up",
            ScrollDirection::Down => "Scroll Down",
            ScrollDirection::Left => "Scroll Left",
            ScrollDirection::Right => "Scroll Right",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(ScrollDirection::Up)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
}

/// Built-in Windows shell, window management, editing, browser, media, and InputBeams actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemAction {
    // Windows shell sections
    StartMenu,
    ActionCenter,
    NotificationCenter,
    Search,
    Settings,
    FileExplorer,
    RunDialog,
    TaskView,
    ShowDesktop,
    LockPc,
    TaskManager,
    ClipboardHistory,
    EmojiPicker,
    Screenshot,
    VoiceTyping,
    GameBar,
    // InputBeams / OSK controls
    ToggleOnScreenKeyboard,
    ToggleMappingPause,
    // App & window management
    SwitchApp,
    CloseApp,
    MinimizeWindow,
    MaximizeWindow,
    SnapLeft,
    SnapRight,
    VirtualDesktopLeft,
    VirtualDesktopRight,
    VirtualDesktopNew,
    // Common keyboard editing
    Copy,
    Paste,
    Cut,
    Undo,
    Redo,
    SelectAll,
    Save,
    Find,
    // Browser & tabs
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PrevTab,
    Refresh,
    AddressBar,
    BrowserBack,
    BrowserForward,
    // Mouse & zoom & magnifier
    DoubleClickLeft,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    MagnifierIn,
    MagnifierOut,
    MagnifierClose,
    // Media & volume
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

impl SystemAction {
    pub const ALL: &'static [SystemAction] = &[
        // Shell & OSK
        SystemAction::ToggleOnScreenKeyboard,
        SystemAction::ToggleMappingPause,
        SystemAction::StartMenu,
        SystemAction::ActionCenter,
        SystemAction::NotificationCenter,
        SystemAction::Search,
        SystemAction::Settings,
        SystemAction::FileExplorer,
        SystemAction::RunDialog,
        SystemAction::TaskView,
        SystemAction::ShowDesktop,
        SystemAction::LockPc,
        SystemAction::TaskManager,
        SystemAction::ClipboardHistory,
        SystemAction::EmojiPicker,
        SystemAction::Screenshot,
        SystemAction::VoiceTyping,
        SystemAction::GameBar,
        // Window & App
        SystemAction::SwitchApp,
        SystemAction::CloseApp,
        SystemAction::MinimizeWindow,
        SystemAction::MaximizeWindow,
        SystemAction::SnapLeft,
        SystemAction::SnapRight,
        SystemAction::VirtualDesktopLeft,
        SystemAction::VirtualDesktopRight,
        SystemAction::VirtualDesktopNew,
        // Editing
        SystemAction::Copy,
        SystemAction::Paste,
        SystemAction::Cut,
        SystemAction::Undo,
        SystemAction::Redo,
        SystemAction::SelectAll,
        SystemAction::Save,
        SystemAction::Find,
        // Browser & Tabs
        SystemAction::NewTab,
        SystemAction::CloseTab,
        SystemAction::ReopenTab,
        SystemAction::NextTab,
        SystemAction::PrevTab,
        SystemAction::Refresh,
        SystemAction::AddressBar,
        SystemAction::BrowserBack,
        SystemAction::BrowserForward,
        // Mouse & Zoom
        SystemAction::DoubleClickLeft,
        SystemAction::ZoomIn,
        SystemAction::ZoomOut,
        SystemAction::ZoomReset,
        SystemAction::MagnifierIn,
        SystemAction::MagnifierOut,
        SystemAction::MagnifierClose,
        // Media
        SystemAction::MediaPlayPause,
        SystemAction::MediaNext,
        SystemAction::MediaPrev,
        SystemAction::VolumeUp,
        SystemAction::VolumeDown,
        SystemAction::VolumeMute,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            SystemAction::StartMenu => "Start Menu (Win)",
            SystemAction::ActionCenter => "Action Center / Quick Settings (Win+A)",
            SystemAction::NotificationCenter => "Notification Center (Win+N)",
            SystemAction::Search => "Windows Search (Win+S)",
            SystemAction::Settings => "Windows Settings (Win+I)",
            SystemAction::FileExplorer => "File Explorer (Win+E)",
            SystemAction::RunDialog => "Run Dialog (Win+R)",
            SystemAction::TaskView => "Task View (Win+Tab)",
            SystemAction::ShowDesktop => "Show Desktop (Win+D)",
            SystemAction::LockPc => "Lock PC (Win+L)",
            SystemAction::TaskManager => "Task Manager (Ctrl+Shift+Esc)",
            SystemAction::ClipboardHistory => "Clipboard History (Win+V)",
            SystemAction::EmojiPicker => "Emoji Picker (Win+.)",
            SystemAction::Screenshot => "Screenshot / Snip (Win+Shift+S)",
            SystemAction::VoiceTyping => "Voice Typing (Win+H)",
            SystemAction::GameBar => "Xbox Game Bar (Win+G)",
            SystemAction::ToggleOnScreenKeyboard => "Toggle On-Screen Keyboard",
            SystemAction::ToggleMappingPause => "Toggle Mapping Pause / Resume",
            SystemAction::SwitchApp => "Switch App (Alt+Tab)",
            SystemAction::CloseApp => "Close Active App (Alt+F4)",
            SystemAction::MinimizeWindow => "Minimize Window (Win+Down)",
            SystemAction::MaximizeWindow => "Maximize / Restore (Win+Up)",
            SystemAction::SnapLeft => "Snap Window Left (Win+Left)",
            SystemAction::SnapRight => "Snap Window Right (Win+Right)",
            SystemAction::VirtualDesktopLeft => "Previous Desktop (Ctrl+Win+Left)",
            SystemAction::VirtualDesktopRight => "Next Desktop (Ctrl+Win+Right)",
            SystemAction::VirtualDesktopNew => "New Virtual Desktop (Ctrl+Win+D)",
            SystemAction::Copy => "Copy (Ctrl+C)",
            SystemAction::Paste => "Paste (Ctrl+V)",
            SystemAction::Cut => "Cut (Ctrl+X)",
            SystemAction::Undo => "Undo (Ctrl+Z)",
            SystemAction::Redo => "Redo (Ctrl+Y)",
            SystemAction::SelectAll => "Select All (Ctrl+A)",
            SystemAction::Save => "Save (Ctrl+S)",
            SystemAction::Find => "Find (Ctrl+F)",
            SystemAction::NewTab => "New Tab (Ctrl+T)",
            SystemAction::CloseTab => "Close Tab (Ctrl+W)",
            SystemAction::ReopenTab => "Reopen Closed Tab (Ctrl+Shift+T)",
            SystemAction::NextTab => "Next Tab (Ctrl+Tab)",
            SystemAction::PrevTab => "Previous Tab (Ctrl+Shift+Tab)",
            SystemAction::Refresh => "Refresh Page (F5)",
            SystemAction::AddressBar => "Focus Address Bar (Ctrl+L)",
            SystemAction::BrowserBack => "Browser Back (Alt+Left)",
            SystemAction::BrowserForward => "Browser Forward (Alt+Right)",
            SystemAction::DoubleClickLeft => "Double Left Click",
            SystemAction::ZoomIn => "Zoom In (Ctrl++)",
            SystemAction::ZoomOut => "Zoom Out (Ctrl+-)",
            SystemAction::ZoomReset => "Reset Zoom (Ctrl+0)",
            SystemAction::MagnifierIn => "Magnifier Zoom In (Win++)",
            SystemAction::MagnifierOut => "Magnifier Zoom Out (Win+-)",
            SystemAction::MagnifierClose => "Close Magnifier (Win+Esc)",
            SystemAction::MediaPlayPause => "Media Play / Pause",
            SystemAction::MediaNext => "Media Next Track",
            SystemAction::MediaPrev => "Media Previous Track",
            SystemAction::VolumeUp => "Volume Up",
            SystemAction::VolumeDown => "Volume Down",
            SystemAction::VolumeMute => "Volume Mute",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            SystemAction::StartMenu => "Start Menu",
            SystemAction::ActionCenter => "Quick Settings",
            SystemAction::NotificationCenter => "Notifications",
            SystemAction::Search => "Search",
            SystemAction::Settings => "Win Settings",
            SystemAction::FileExplorer => "Explorer",
            SystemAction::RunDialog => "Run",
            SystemAction::TaskView => "Task View",
            SystemAction::ShowDesktop => "Show Desktop",
            SystemAction::LockPc => "Lock PC",
            SystemAction::TaskManager => "Task Manager",
            SystemAction::ClipboardHistory => "Clipboard",
            SystemAction::EmojiPicker => "Emoji Picker",
            SystemAction::Screenshot => "Screenshot",
            SystemAction::VoiceTyping => "Voice Typing",
            SystemAction::GameBar => "Game Bar",
            SystemAction::ToggleOnScreenKeyboard => "On-Screen KB",
            SystemAction::ToggleMappingPause => "Pause/Resume",
            SystemAction::SwitchApp => "Switch App",
            SystemAction::CloseApp => "Close App",
            SystemAction::MinimizeWindow => "Minimize",
            SystemAction::MaximizeWindow => "Maximize",
            SystemAction::SnapLeft => "Snap Left",
            SystemAction::SnapRight => "Snap Right",
            SystemAction::VirtualDesktopLeft => "Desk Left",
            SystemAction::VirtualDesktopRight => "Desk Right",
            SystemAction::VirtualDesktopNew => "New Desktop",
            SystemAction::Copy => "Copy",
            SystemAction::Paste => "Paste",
            SystemAction::Cut => "Cut",
            SystemAction::Undo => "Undo",
            SystemAction::Redo => "Redo",
            SystemAction::SelectAll => "Select All",
            SystemAction::Save => "Save",
            SystemAction::Find => "Find",
            SystemAction::NewTab => "New Tab",
            SystemAction::CloseTab => "Close Tab",
            SystemAction::ReopenTab => "Reopen Tab",
            SystemAction::NextTab => "Next Tab",
            SystemAction::PrevTab => "Prev Tab",
            SystemAction::Refresh => "Refresh",
            SystemAction::AddressBar => "Address Bar",
            SystemAction::BrowserBack => "Back",
            SystemAction::BrowserForward => "Forward",
            SystemAction::DoubleClickLeft => "Double Click",
            SystemAction::ZoomIn => "Zoom In",
            SystemAction::ZoomOut => "Zoom Out",
            SystemAction::ZoomReset => "Reset Zoom",
            SystemAction::MagnifierIn => "Mag +",
            SystemAction::MagnifierOut => "Mag -",
            SystemAction::MagnifierClose => "Mag Close",
            SystemAction::MediaPlayPause => "Play/Pause",
            SystemAction::MediaNext => "Next Track",
            SystemAction::MediaPrev => "Prev Track",
            SystemAction::VolumeUp => "Vol +",
            SystemAction::VolumeDown => "Vol -",
            SystemAction::VolumeMute => "Mute",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(SystemAction::StartMenu)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&a| a == self).unwrap_or(0)
    }

    /// Key chord sequence for standard keyboard shortcuts.
    /// Returns `None` for non-keyboard special actions handled separately (OSK, pause, double-click).
    pub fn key_sequence(self) -> Option<(KeyModifiers, KeyCode)> {
        let ctrl = KeyModifiers { ctrl: true, ..Default::default() };
        let alt = KeyModifiers { alt: true, ..Default::default() };
        let win = KeyModifiers { win: true, ..Default::default() };
        let ctrl_shift = KeyModifiers { ctrl: true, shift: true, ..Default::default() };
        let ctrl_win = KeyModifiers { ctrl: true, win: true, ..Default::default() };
        let win_shift = KeyModifiers { win: true, shift: true, ..Default::default() };
        let none = KeyModifiers::default();

        Some(match self {
            SystemAction::StartMenu => (none, KeyCode::Win),
            SystemAction::ActionCenter => (win, KeyCode::A),
            SystemAction::NotificationCenter => (win, KeyCode::N),
            SystemAction::Search => (win, KeyCode::S),
            SystemAction::Settings => (win, KeyCode::I),
            SystemAction::FileExplorer => (win, KeyCode::E),
            SystemAction::RunDialog => (win, KeyCode::R),
            SystemAction::TaskView => (win, KeyCode::Tab),
            SystemAction::ShowDesktop => (win, KeyCode::D),
            SystemAction::LockPc => (win, KeyCode::L),
            SystemAction::TaskManager => (ctrl_shift, KeyCode::Escape),
            SystemAction::ClipboardHistory => (win, KeyCode::V),
            SystemAction::EmojiPicker => (win, KeyCode::OemPeriod),
            SystemAction::Screenshot => (win_shift, KeyCode::S),
            SystemAction::VoiceTyping => (win, KeyCode::H),
            SystemAction::GameBar => (win, KeyCode::G),
            SystemAction::SwitchApp => (alt, KeyCode::Tab),
            SystemAction::CloseApp => (alt, KeyCode::F4),
            SystemAction::MinimizeWindow => (win, KeyCode::Down),
            SystemAction::MaximizeWindow => (win, KeyCode::Up),
            SystemAction::SnapLeft => (win, KeyCode::Left),
            SystemAction::SnapRight => (win, KeyCode::Right),
            SystemAction::VirtualDesktopLeft => (ctrl_win, KeyCode::Left),
            SystemAction::VirtualDesktopRight => (ctrl_win, KeyCode::Right),
            SystemAction::VirtualDesktopNew => (ctrl_win, KeyCode::D),
            SystemAction::Copy => (ctrl, KeyCode::C),
            SystemAction::Paste => (ctrl, KeyCode::V),
            SystemAction::Cut => (ctrl, KeyCode::X),
            SystemAction::Undo => (ctrl, KeyCode::Z),
            SystemAction::Redo => (ctrl, KeyCode::Y),
            SystemAction::SelectAll => (ctrl, KeyCode::A),
            SystemAction::Save => (ctrl, KeyCode::S),
            SystemAction::Find => (ctrl, KeyCode::F),
            SystemAction::NewTab => (ctrl, KeyCode::T),
            SystemAction::CloseTab => (ctrl, KeyCode::W),
            SystemAction::ReopenTab => (ctrl_shift, KeyCode::T),
            SystemAction::NextTab => (ctrl, KeyCode::Tab),
            SystemAction::PrevTab => (ctrl_shift, KeyCode::Tab),
            SystemAction::Refresh => (none, KeyCode::F5),
            SystemAction::AddressBar => (ctrl, KeyCode::L),
            SystemAction::BrowserBack => (alt, KeyCode::Left),
            SystemAction::BrowserForward => (alt, KeyCode::Right),
            SystemAction::ZoomIn => (ctrl, KeyCode::OemPlus),
            SystemAction::ZoomOut => (ctrl, KeyCode::OemMinus),
            SystemAction::ZoomReset => (ctrl, KeyCode::Num0),
            SystemAction::MagnifierIn => (win, KeyCode::OemPlus),
            SystemAction::MagnifierOut => (win, KeyCode::OemMinus),
            SystemAction::MagnifierClose => (win, KeyCode::Escape),
            SystemAction::MediaPlayPause => (none, KeyCode::MediaPlayPause),
            SystemAction::MediaNext => (none, KeyCode::MediaNextTrack),
            SystemAction::MediaPrev => (none, KeyCode::MediaPrevTrack),
            SystemAction::VolumeUp => (none, KeyCode::VolumeUp),
            SystemAction::VolumeDown => (none, KeyCode::VolumeDown),
            SystemAction::VolumeMute => (none, KeyCode::VolumeMute),
            SystemAction::ToggleOnScreenKeyboard
            | SystemAction::ToggleMappingPause
            | SystemAction::DoubleClickLeft => return None,
        })
    }

}

/// Typed output action assignable to any controller button, trigger, or combo chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OutputAction {
    Unassigned,
    Keyboard {
        key: KeyCode,
    },
    KeyCombo {
        #[serde(default)]
        modifiers: KeyModifiers,
        key: KeyCode,
    },
    MouseButton {
        button: MouseButton,
    },
    Scroll {
        direction: ScrollDirection,
    },
    SystemAction {
        action: SystemAction,
    },
}

impl Default for OutputAction {
    fn default() -> Self {
        OutputAction::Unassigned
    }
}

impl OutputAction {
    pub const KIND_LABELS: &'static [&'static str] = &[
        "Unassigned",
        "Keyboard Key",
        "Key Combo (Mods + Key)",
        "Mouse Button",
        "Mouse Scroll",
        "Windows / System Shortcut",
    ];

    pub fn display_name(self) -> String {
        match self {
            OutputAction::Unassigned => "Unassigned".to_string(),
            OutputAction::Keyboard { key } => format!("Key: {}", key.display_name()),
            OutputAction::KeyCombo { modifiers, key } => {
                format!("{}{}", modifiers.format_prefix(), key.display_name())
            }
            OutputAction::MouseButton { button } => format!("Mouse: {}", button.display_name()),
            OutputAction::Scroll { direction } => direction.display_name().to_string(),
            OutputAction::SystemAction { action } => action.short_label().to_string(),
        }
    }

    pub fn detail_name(self) -> String {
        match self {
            OutputAction::SystemAction { action } => action.display_name().to_string(),
            other => other.display_name(),
        }
    }

    pub fn is_assigned(self) -> bool {
        !matches!(self, OutputAction::Unassigned)
    }

    pub fn kind_index(self) -> usize {
        match self {
            OutputAction::Unassigned => 0,
            OutputAction::Keyboard { .. } => 1,
            OutputAction::KeyCombo { .. } => 2,
            OutputAction::MouseButton { .. } => 3,
            OutputAction::Scroll { .. } => 4,
            OutputAction::SystemAction { .. } => 5,
        }
    }
}

/// A multi-button controller chord (e.g. `LB + RB` -> `Switch App (Alt+Tab)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonCombo {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub buttons: Vec<ControlId>,
    pub action: OutputAction,
}

fn default_true() -> bool {
    true
}

impl ButtonCombo {
    pub fn buttons_label(&self) -> String {
        self.buttons
            .iter()
            .map(|c| c.short_label())
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

pub fn recommended_combos() -> Vec<ButtonCombo> {
    let combo = |id: &str, name: &str, buttons: &[ControlId], action: SystemAction| ButtonCombo {
        id: id.to_string(),
        name: name.to_string(),
        enabled: true,
        buttons: buttons.to_vec(),
        action: OutputAction::SystemAction { action },
    };

    vec![
        combo("switch_app", "Switch App", &[ControlId::LB, ControlId::RB], SystemAction::SwitchApp),
        combo("task_view", "Task View", &[ControlId::Back, ControlId::Start], SystemAction::TaskView),
        combo("start_menu", "Start Menu", &[ControlId::Back, ControlId::FaceA], SystemAction::StartMenu),
        combo("close_app", "Close Active App", &[ControlId::Back, ControlId::FaceB], SystemAction::CloseApp),
        combo("action_center", "Action Center / Quick Settings", &[ControlId::Back, ControlId::FaceX], SystemAction::ActionCenter),
        combo("toggle_osk", "On-Screen Keyboard", &[ControlId::Back, ControlId::FaceY], SystemAction::ToggleOnScreenKeyboard),
        combo("vol_up", "Volume Up", &[ControlId::Back, ControlId::DPadUp], SystemAction::VolumeUp),
        combo("vol_down", "Volume Down", &[ControlId::Back, ControlId::DPadDown], SystemAction::VolumeDown),
        combo("media_prev", "Previous Track", &[ControlId::Back, ControlId::DPadLeft], SystemAction::MediaPrev),
        combo("media_next", "Next Track", &[ControlId::Back, ControlId::DPadRight], SystemAction::MediaNext),
        combo("notifications", "Notification Center", &[ControlId::Start, ControlId::FaceA], SystemAction::NotificationCenter),
        combo("paste", "Paste", &[ControlId::Start, ControlId::FaceB], SystemAction::Paste),
        combo("copy", "Copy", &[ControlId::Start, ControlId::FaceX], SystemAction::Copy),
        combo("screenshot", "Screenshot / Snip", &[ControlId::Start, ControlId::FaceY], SystemAction::Screenshot),
        combo("browser_back", "Browser Back", &[ControlId::Start, ControlId::DPadLeft], SystemAction::BrowserBack),
        combo("browser_fwd", "Browser Forward", &[ControlId::Start, ControlId::DPadRight], SystemAction::BrowserForward),
        combo("snap_left", "Snap Window Left", &[ControlId::LB, ControlId::DPadLeft], SystemAction::SnapLeft),
        combo("snap_right", "Snap Window Right", &[ControlId::RB, ControlId::DPadRight], SystemAction::SnapRight),
        combo("toggle_pause", "Pause / Resume Mapping", &[ControlId::LeftStickClick, ControlId::RightStickClick], SystemAction::ToggleMappingPause),
    ]
}

/// Held digital output that must be explicitly released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DigitalOutput {
    Key(KeyCode),
    Mouse(MouseButton),
}

impl DigitalOutput {
    pub fn display_name(self) -> String {
        match self {
            DigitalOutput::Key(k) => format!("Key: {}", k.display_name()),
            DigitalOutput::Mouse(b) => format!("Mouse: {}", b.display_name()),
        }
    }
}

/// One-shot chord/action emitted on button press edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OneShotAction {
    KeyCombo {
        modifiers: KeyModifiers,
        key: KeyCode,
    },
    SystemAction(SystemAction),
}

/// Transition produced by evaluating a controller snapshot against active mappings and combos.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MappingDiff {
    pub press: Vec<DigitalOutput>,
    pub release: Vec<DigitalOutput>,
    pub active_scrolls: Vec<ScrollDirection>,
    pub one_shots: Vec<OneShotAction>,
    pub active_combos: Vec<String>,
}

/// Finds duplicate non-unassigned output actions so the UI can warn the user.
pub fn find_duplicate_mappings(
    mappings: &BTreeMap<ControlId, OutputAction>,
) -> Vec<(OutputAction, Vec<ControlId>)> {
    let mut by_action: BTreeMap<OutputAction, Vec<ControlId>> = BTreeMap::new();
    for (&control, &action) in mappings {
        if action.is_assigned() {
            by_action.entry(action).or_default().push(control);
        }
    }
    by_action
        .into_iter()
        .filter(|(_, controls)| controls.len() > 1)
        .collect()
}

/// Pure, UI-independent evaluator that computes deterministic press/release/combo transitions.
#[derive(Debug, Default)]
pub struct MappingEvaluator {
    held: BTreeSet<DigitalOutput>,
    active_combo_ids: BTreeSet<String>,
    active_single_one_shots: BTreeSet<ControlId>,
}

impl MappingEvaluator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluate currently pressed controls + combos + stick arrow mode into transitions.
    pub fn evaluate(
        &mut self,
        pressed_controls: &BTreeSet<ControlId>,
        mappings: &BTreeMap<ControlId, OutputAction>,
        combos: &[ButtonCombo],
        stick_arrow_keys: &[KeyCode],
    ) -> MappingDiff {
        let mut desired: BTreeSet<DigitalOutput> = BTreeSet::new();
        let mut active_scrolls: Vec<ScrollDirection> = Vec::new();
        let mut one_shots: Vec<OneShotAction> = Vec::new();
        let mut consumed_controls: BTreeSet<ControlId> = BTreeSet::new();
        let mut now_active_combo_ids: BTreeSet<String> = BTreeSet::new();
        let mut active_combos: Vec<String> = Vec::new();

        // 1. Evaluate multi-button combos first (longest chords win over shorter overlapping ones).
        let mut sorted_combos: Vec<&ButtonCombo> = combos
            .iter()
            .filter(|c| c.enabled && c.buttons.len() >= 2 && c.action.is_assigned())
            .collect();
        sorted_combos.sort_by_key(|c| std::cmp::Reverse(c.buttons.len()));

        for combo in sorted_combos {
            let all_held = combo.buttons.iter().all(|b| pressed_controls.contains(b));
            if !all_held {
                continue;
            }
            // Don't double-fire overlapping sub-chords whose buttons are already consumed by a longer chord.
            if combo.buttons.iter().any(|b| consumed_controls.contains(b)) {
                continue;
            }
            for &b in &combo.buttons {
                consumed_controls.insert(b);
            }
            now_active_combo_ids.insert(combo.id.clone());
            active_combos.push(format!("{} → {}", combo.buttons_label(), combo.action.display_name()));

            let is_new = !self.active_combo_ids.contains(&combo.id);
            match combo.action {
                OutputAction::Unassigned => {}
                OutputAction::Keyboard { key } => {
                    desired.insert(DigitalOutput::Key(key));
                }
                OutputAction::MouseButton { button } => {
                    desired.insert(DigitalOutput::Mouse(button));
                }
                OutputAction::Scroll { direction } => {
                    active_scrolls.push(direction);
                }
                OutputAction::KeyCombo { modifiers, key } => {
                    if is_new {
                        one_shots.push(OneShotAction::KeyCombo { modifiers, key });
                    }
                }
                OutputAction::SystemAction { action } => {
                    if is_new {
                        one_shots.push(OneShotAction::SystemAction(action));
                    }
                }
            }
        }
        self.active_combo_ids = now_active_combo_ids;

        // 2. Evaluate single-button bindings for unconsumed controls.
        let mut now_single_one_shots: BTreeSet<ControlId> = BTreeSet::new();
        for control in pressed_controls {
            if consumed_controls.contains(control) {
                continue;
            }
            if let Some(action) = mappings.get(control) {
                match *action {
                    OutputAction::Unassigned => {}
                    OutputAction::Keyboard { key } => {
                        desired.insert(DigitalOutput::Key(key));
                    }
                    OutputAction::MouseButton { button } => {
                        desired.insert(DigitalOutput::Mouse(button));
                    }
                    OutputAction::Scroll { direction } => {
                        active_scrolls.push(direction);
                    }
                    OutputAction::KeyCombo { modifiers, key } => {
                        now_single_one_shots.insert(*control);
                        if !self.active_single_one_shots.contains(control) {
                            one_shots.push(OneShotAction::KeyCombo { modifiers, key });
                        }
                    }
                    OutputAction::SystemAction { action } => {
                        now_single_one_shots.insert(*control);
                        if !self.active_single_one_shots.contains(control) {
                            one_shots.push(OneShotAction::SystemAction(action));
                        }
                    }
                }
            }
        }
        self.active_single_one_shots = now_single_one_shots;

        // 3. Stick arrow keys.
        for &key in stick_arrow_keys {
            desired.insert(DigitalOutput::Key(key));
        }

        let release: Vec<DigitalOutput> = self.held.difference(&desired).copied().collect();
        let press: Vec<DigitalOutput> = desired.difference(&self.held).copied().collect();
        self.held = desired;

        MappingDiff {
            press,
            release,
            active_scrolls,
            one_shots,
            active_combos,
        }
    }

    /// Force-release every tracked output (used on disconnect, pause, apply, shutdown).
    pub fn release_all(&mut self) -> Vec<DigitalOutput> {
        let released: Vec<DigitalOutput> = self.held.iter().copied().collect();
        self.held.clear();
        self.active_combo_ids.clear();
        self.active_single_one_shots.clear();
        released
    }

    /// Detect edge-triggered safe actions (like `ToggleMappingPause`) even when mapping is paused.
    pub fn check_pause_toggle_combos(
        prev_pressed: &BTreeSet<ControlId>,
        curr_pressed: &BTreeSet<ControlId>,
        mappings: &BTreeMap<ControlId, OutputAction>,
        combos: &[ButtonCombo],
    ) -> bool {
        for combo in combos {
            if !combo.enabled || combo.buttons.len() < 2 {
                continue;
            }
            if matches!(
                combo.action,
                OutputAction::SystemAction {
                    action: SystemAction::ToggleMappingPause
                }
            ) {
                let was_held = combo.buttons.iter().all(|b| prev_pressed.contains(b));
                let now_held = combo.buttons.iter().all(|b| curr_pressed.contains(b));
                if now_held && !was_held {
                    return true;
                }
            }
        }
        for (&control, &action) in mappings {
            if matches!(
                action,
                OutputAction::SystemAction {
                    action: SystemAction::ToggleMappingPause
                }
            ) {
                if curr_pressed.contains(&control) && !prev_pressed.contains(&control) {
                    return true;
                }
            }
        }
        false
    }

    #[cfg(test)]
    pub fn held_outputs(&self) -> &BTreeSet<DigitalOutput> {
        &self.held
    }
}

/// Convert stick deflections into discrete arrow key holds when a stick is in `ArrowKeys` mode.
pub fn stick_to_arrow_keys(
    stick_id: StickId,
    mode: StickMode,
    x: f32,
    y: f32,
    threshold: f32,
) -> Vec<KeyCode> {
    let _ = stick_id;
    if mode != StickMode::ArrowKeys {
        return Vec::new();
    }
    let t = threshold.clamp(0.15, 0.85);
    let mut keys = Vec::new();
    if x <= -t {
        keys.push(KeyCode::Left);
    } else if x >= t {
        keys.push(KeyCode::Right);
    }
    if y >= t {
        keys.push(KeyCode::Up);
    } else if y <= -t {
        keys.push(KeyCode::Down);
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_and_release_transitions_are_deterministic() {
        let mut eval = MappingEvaluator::new();
        let mut mappings = BTreeMap::new();
        mappings.insert(ControlId::FaceA, OutputAction::Keyboard { key: KeyCode::Space });

        let pressed: BTreeSet<_> = [ControlId::FaceA].into_iter().collect();
        let d1 = eval.evaluate(&pressed, &mappings, &[], &[]);
        assert_eq!(d1.press, vec![DigitalOutput::Key(KeyCode::Space)]);
        assert!(d1.release.is_empty());

        let d2 = eval.evaluate(&pressed, &mappings, &[], &[]);
        assert!(d2.press.is_empty());
        assert!(d2.release.is_empty());

        let d3 = eval.evaluate(&BTreeSet::new(), &mappings, &[], &[]);
        assert_eq!(d3.release, vec![DigitalOutput::Key(KeyCode::Space)]);
    }

    #[test]
    fn combo_chord_suppresses_individual_buttons_and_fires_once() {
        let mut eval = MappingEvaluator::new();
        let mut mappings = BTreeMap::new();
        mappings.insert(ControlId::Back, OutputAction::Keyboard { key: KeyCode::Escape });
        mappings.insert(
            ControlId::FaceB,
            OutputAction::MouseButton {
                button: MouseButton::Right,
            },
        );
        let combos = recommended_combos();

        let pressed: BTreeSet<_> = [ControlId::Back, ControlId::FaceB].into_iter().collect();
        let d1 = eval.evaluate(&pressed, &mappings, &combos, &[]);
        assert!(d1.press.is_empty());
        assert_eq!(d1.one_shots, vec![OneShotAction::SystemAction(SystemAction::CloseApp)]);

        // Still held: does not re-fire one-shot
        let d2 = eval.evaluate(&pressed, &mappings, &combos, &[]);
        assert!(d2.one_shots.is_empty());
        assert_eq!(d2.active_combos.len(), 1);
    }

    #[test]
    fn duplicate_control_mapping_keeps_output_held_until_last_released() {
        let mut eval = MappingEvaluator::new();
        let mut mappings = BTreeMap::new();
        let space = OutputAction::Keyboard { key: KeyCode::Space };
        mappings.insert(ControlId::FaceA, space);
        mappings.insert(ControlId::FaceX, space);

        assert_eq!(find_duplicate_mappings(&mappings).len(), 1);

        let both: BTreeSet<_> = [ControlId::FaceA, ControlId::FaceX].into_iter().collect();
        eval.evaluate(&both, &mappings, &[], &[]);

        let one: BTreeSet<_> = [ControlId::FaceX].into_iter().collect();
        let diff = eval.evaluate(&one, &mappings, &[], &[]);
        assert!(diff.release.is_empty());

        let diff2 = eval.evaluate(&BTreeSet::new(), &mappings, &[], &[]);
        assert_eq!(diff2.release, vec![DigitalOutput::Key(KeyCode::Space)]);
    }

    #[test]
    fn release_all_clears_held_state() {
        let mut eval = MappingEvaluator::new();
        let mut mappings = BTreeMap::new();
        mappings.insert(ControlId::FaceA, OutputAction::Keyboard { key: KeyCode::Enter });
        let pressed: BTreeSet<_> = [ControlId::FaceA].into_iter().collect();
        eval.evaluate(&pressed, &mappings, &[], &[]);
        assert_eq!(eval.release_all(), vec![DigitalOutput::Key(KeyCode::Enter)]);
        assert!(eval.held_outputs().is_empty());
    }
}
