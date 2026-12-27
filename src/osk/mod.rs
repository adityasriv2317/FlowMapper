pub mod keyboard_window;

use std::ffi::c_void;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use windows::core::{GUID, HRESULT, HSTRING, Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationValuePattern,
    UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
    UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetDesktopWindow, PostMessageW, SW_SHOWNORMAL, WM_SYSCOMMAND,
};

pub use keyboard_window::{ControllerKeyboardWindow, NavDirection};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

const SC_CLOSE: usize = 0xF060;
const CLSID_UI_HOST_NO_LAUNCH: GUID = GUID::from_u128(0x4ce576fa_83dc_4f88_951c_9d0782b4e376);
const IID_ITIP_INVOCATION: GUID = GUID::from_u128(0x37c994e7_432b_4834_a2f7_dce1f13b834b);

#[repr(C)]
struct ITipInvocationVtbl {
    query_interface: usize,
    add_ref: usize,
    release: usize,
    toggle: unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT,
}

#[repr(transparent)]
struct TipInvocation(windows::core::IUnknown);

impl TipInvocation {
    unsafe fn from_com(clsid: &GUID) -> Option<Self> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        let unk: windows::core::IUnknown = unsafe {
            windows::Win32::System::Com::CoCreateInstance(
                clsid,
                None,
                windows::Win32::System::Com::CLSCTX_LOCAL_SERVER,
            )
            .ok()?
        };
        let hr = unsafe { unk.query(&IID_ITIP_INVOCATION, &mut raw) };
        if hr.is_ok() && !raw.is_null() {
            let tip_unk = unsafe { windows::core::IUnknown::from_raw(raw) };
            Some(Self(tip_unk))
        } else {
            None
        }
    }

    unsafe fn toggle(&self, hwnd: HWND) -> bool {
        let this = self.0.as_raw();
        let vtbl_ptr = unsafe { *(this as *const *const ITipInvocationVtbl) };
        let hr = unsafe { ((*vtbl_ptr).toggle)(this, hwnd) };
        hr.is_ok()
    }
}

/// Which on-screen keyboard to launch/toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OskKeyboardKind {
    #[default]
    ControllerKeyboard,
    TouchKeyboard,
    ClassicOsk,
}

impl OskKeyboardKind {
    pub const ALL: &'static [OskKeyboardKind] = &[
        OskKeyboardKind::ControllerKeyboard,
        OskKeyboardKind::TouchKeyboard,
        OskKeyboardKind::ClassicOsk,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            OskKeyboardKind::ControllerKeyboard => "Flow Mapper Controller Keyboard (Recommended)",
            OskKeyboardKind::TouchKeyboard => "Windows Touch Keyboard (TabTip)",
            OskKeyboardKind::ClassicOsk => "Classic On-Screen Keyboard (osk.exe)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            OskKeyboardKind::ControllerKeyboard => "Controller Keyboard",
            OskKeyboardKind::TouchKeyboard => "Touch Keyboard",
            OskKeyboardKind::ClassicOsk => "Classic OSK",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            OskKeyboardKind::ControllerKeyboard => 0,
            OskKeyboardKind::TouchKeyboard => 1,
            OskKeyboardKind::ClassicOsk => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => OskKeyboardKind::TouchKeyboard,
            2 => OskKeyboardKind::ClassicOsk,
            _ => OskKeyboardKind::ControllerKeyboard,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OskSnapshot {
    pub auto_enabled: bool,
    pub kind: OskKeyboardKind,
    pub focused_is_editable: bool,
    pub focused_control_type: String,
    pub focused_name: String,
    pub keyboard_requested: bool,
    pub typing_mode_active: bool,
    pub last_event: String,
}

impl Default for OskSnapshot {
    fn default() -> Self {
        Self {
            auto_enabled: true,
            kind: OskKeyboardKind::ControllerKeyboard,
            focused_is_editable: false,
            focused_control_type: "Unknown".to_string(),
            focused_name: String::new(),
            keyboard_requested: false,
            typing_mode_active: false,
            last_event: "Idle — waiting for a text field".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OskConfig {
    pub auto_enabled: bool,
    pub kind: OskKeyboardKind,
    pub hide_on_blur: bool,
    pub ignore_self: bool,
}

impl Default for OskConfig {
    fn default() -> Self {
        Self {
            auto_enabled: true,
            kind: OskKeyboardKind::ControllerKeyboard,
            hide_on_blur: false,
            ignore_self: false,
        }
    }
}

/// Background service that monitors Windows UI Automation focus changes and automatically
/// opens the On-Screen Keyboard whenever a text field is focused.
pub struct OskService {
    stop_flag: Arc<AtomicBool>,
    auto_enabled: Arc<AtomicBool>,
    hide_on_blur: Arc<AtomicBool>,
    ignore_self: Arc<AtomicBool>,
    kind: Arc<AtomicU8>,
    click_hint: Arc<AtomicBool>,
    last_dismiss_ms: Arc<AtomicU64>,
    keyboard_window: Arc<ControllerKeyboardWindow>,
    snapshot: Arc<Mutex<OskSnapshot>>,
    worker: Option<JoinHandle<()>>,
}

impl OskService {
    pub fn start(initial: OskConfig) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let auto_enabled = Arc::new(AtomicBool::new(initial.auto_enabled));
        let hide_on_blur = Arc::new(AtomicBool::new(initial.hide_on_blur));
        let ignore_self = Arc::new(AtomicBool::new(initial.ignore_self));
        let kind = Arc::new(AtomicU8::new(initial.kind.to_u8()));
        let click_hint = Arc::new(AtomicBool::new(false));
        let last_dismiss_ms = Arc::new(AtomicU64::new(0));
        let snapshot = Arc::new(Mutex::new(OskSnapshot {
            auto_enabled: initial.auto_enabled,
            kind: initial.kind,
            ..Default::default()
        }));

        let dismiss_ts = Arc::clone(&last_dismiss_ms);
        let dismiss_snap = Arc::clone(&snapshot);
        let keyboard_window = Arc::new(ControllerKeyboardWindow::start(move || {
            dismiss_ts.store(now_epoch_ms(), Ordering::Release);
            if let Ok(mut snap) = dismiss_snap.lock() {
                snap.keyboard_requested = false;
                snap.typing_mode_active = false;
                snap.last_event = "Keyboard dismissed".to_string();
            }
        }));

        let w_stop = Arc::clone(&stop_flag);
        let w_auto = Arc::clone(&auto_enabled);
        let w_hide = Arc::clone(&hide_on_blur);
        let w_self = Arc::clone(&ignore_self);
        let w_kind = Arc::clone(&kind);
        let w_click = Arc::clone(&click_hint);
        let w_dismiss = Arc::clone(&last_dismiss_ms);
        let w_kb = Arc::clone(&keyboard_window);
        let w_snap = Arc::clone(&snapshot);

        let worker = thread::Builder::new()
            .name("flow-mapper-osk".to_string())
            .spawn(move || {
                run_osk_loop(
                    w_stop, w_auto, w_hide, w_self, w_kind, w_click, w_dismiss, w_kb, w_snap,
                );
            })
            .expect("failed to spawn OSK monitor thread");

        info!("Auto On-Screen Keyboard service started");
        Self {
            stop_flag,
            auto_enabled,
            hide_on_blur,
            ignore_self,
            kind,
            click_hint,
            last_dismiss_ms,
            keyboard_window,
            snapshot,
            worker: Some(worker),
        }
    }

    pub fn update_config(&self, cfg: OskConfig) {
        let prev_kind = self.current_kind();
        if prev_kind != cfg.kind && prev_kind == OskKeyboardKind::ControllerKeyboard {
            self.keyboard_window.hide();
        }
        self.auto_enabled.store(cfg.auto_enabled, Ordering::Release);
        self.hide_on_blur.store(cfg.hide_on_blur, Ordering::Release);
        self.ignore_self.store(cfg.ignore_self, Ordering::Release);
        self.kind.store(cfg.kind.to_u8(), Ordering::Release);
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.auto_enabled = cfg.auto_enabled;
            snap.kind = cfg.kind;
        }
    }

    pub fn current_kind(&self) -> OskKeyboardKind {
        OskKeyboardKind::from_u8(self.kind.load(Ordering::Acquire))
    }

    pub fn set_dark_theme(&self, dark: bool) {
        self.keyboard_window.set_dark_theme(dark);
    }

    /// True when the active keyboard is currently open and controller typing mode should handle input.
    pub fn is_typing_mode_active(&self) -> bool {
        match self.current_kind() {
            OskKeyboardKind::ControllerKeyboard => self.keyboard_window.is_visible(),
            OskKeyboardKind::TouchKeyboard | OskKeyboardKind::ClassicOsk => {
                self.snapshot
                    .lock()
                    .map(|s| s.keyboard_requested)
                    .unwrap_or(false)
            }
        }
    }

    pub fn kb_navigate(&self, dir: NavDirection) {
        self.keyboard_window.move_selection(dir);
    }

    pub fn kb_set_shift(&self, held: bool) {
        self.keyboard_window.set_lt_shift(held);
    }

    pub fn kb_press_selected(&self) {
        self.keyboard_window.press_selected();
    }

    /// Notify the monitor that the user just clicked with the controller so we inspect focus promptly.
    pub fn notify_pointer_click(&self) {
        self.click_hint.store(true, Ordering::Release);
    }

    /// Toggle the configured keyboard immediately (called from button/combo shortcut or UI button).
    pub fn toggle_keyboard(&self) {
        let kind = self.current_kind();
        let opened = match kind {
            OskKeyboardKind::ControllerKeyboard => {
                if self.keyboard_window.is_visible() {
                    self.keyboard_window.hide();
                    self.last_dismiss_ms.store(now_epoch_ms(), Ordering::Release);
                    false
                } else {
                    self.keyboard_window.show();
                    true
                }
            }
            OskKeyboardKind::TouchKeyboard | OskKeyboardKind::ClassicOsk => {
                let is_open = toggle_keyboard_now(kind);
                if !is_open {
                    self.last_dismiss_ms.store(now_epoch_ms(), Ordering::Release);
                }
                is_open
            }
        };
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.keyboard_requested = opened;
            snap.typing_mode_active = opened;
            snap.last_event = if opened {
                format!("Opened {} — D-Pad select, A type, B back, LT shift, Y enter, LT+Y dismiss", kind.short_name())
            } else {
                format!("Dismissed {}", kind.short_name())
            };
        }
    }

    /// Explicitly dismiss the active keyboard (used by `LT + Y` combo).
    pub fn dismiss_keyboard(&self) {
        let kind = self.current_kind();
        self.last_dismiss_ms.store(now_epoch_ms(), Ordering::Release);
        match kind {
            OskKeyboardKind::ControllerKeyboard => {
                self.keyboard_window.hide();
            }
            OskKeyboardKind::TouchKeyboard | OskKeyboardKind::ClassicOsk => {
                close_keyboard_now(kind);
            }
        }
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.keyboard_requested = false;
            snap.typing_mode_active = false;
            snap.last_event = format!("Dismissed {} (LT + Y)", kind.short_name());
        }
    }

    pub fn latest_snapshot(&self) -> OskSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        self.keyboard_window.hide();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for OskService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_osk_loop(
    stop_flag: Arc<AtomicBool>,
    auto_enabled: Arc<AtomicBool>,
    hide_on_blur: Arc<AtomicBool>,
    ignore_self: Arc<AtomicBool>,
    kind: Arc<AtomicU8>,
    click_hint: Arc<AtomicBool>,
    last_dismiss_ms: Arc<AtomicU64>,
    keyboard_window: Arc<ControllerKeyboardWindow>,
    snapshot: Arc<Mutex<OskSnapshot>>,
) {
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let self_pid = unsafe { GetCurrentProcessId() };

    let automation: Option<IUIAutomation> = unsafe {
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
    };

    if automation.is_none() {
        warn!("UI Automation unavailable; automatic OSK detection will be disabled (manual toggle still works)");
        if let Ok(mut s) = snapshot.lock() {
            s.last_event = "UI Automation unavailable (manual toggle still works)".to_string();
        }
    }

    let mut was_editable = false;
    let mut last_runtime_id: Vec<i32> = Vec::new();
    let mut last_open_time: Option<Instant> = None;
    let mut keyboard_opened_by_us = false;

    while !stop_flag.load(Ordering::Acquire) {
        let had_click = click_hint.swap(false, Ordering::AcqRel);
        let auto = auto_enabled.load(Ordering::Acquire);
        let cur_kind = OskKeyboardKind::from_u8(kind.load(Ordering::Acquire));

        if let Some(ref uia) = automation {
            let info = unsafe { inspect_focused_element(uia, self_pid) };
            let ignored_self = info.is_self && ignore_self.load(Ordering::Acquire);
            let is_editable = info.is_editable && !ignored_self;
            let same_element = !info.runtime_id.is_empty() && info.runtime_id == last_runtime_id;

            let now = Instant::now();
            let cooled_down = last_open_time
                .map(|t| now.duration_since(t) >= Duration::from_millis(650))
                .unwrap_or(true);
            let dismiss_cooled = now_epoch_ms().saturating_sub(last_dismiss_ms.load(Ordering::Acquire)) >= 1200;

            let is_open_now = is_keyboard_visible(cur_kind, &keyboard_window);
            let mut event_msg = None;

            if auto
                && is_editable
                && dismiss_cooled
                && (!was_editable || !same_element || (had_click && !is_open_now))
            {
                if cooled_down {
                    open_keyboard_for_kind(cur_kind, &keyboard_window);
                    last_open_time = Some(now);
                    keyboard_opened_by_us = true;
                    event_msg = Some(format!(
                        "Auto-opened {} for {}",
                        cur_kind.short_name(),
                        if info.name.is_empty() {
                            info.control_type.as_str()
                        } else {
                            info.name.as_str()
                        }
                    ));
                    debug!(control = %info.control_type, name = %info.name, "Auto-opened OSK");
                }
            } else if auto
                && !is_editable
                && was_editable
                && keyboard_opened_by_us
                && hide_on_blur.load(Ordering::Acquire)
            {
                close_keyboard_for_kind(cur_kind, &keyboard_window);
                keyboard_opened_by_us = false;
                event_msg = Some("Auto-hid keyboard (left text field)".to_string());
            }

            let visible_after = is_keyboard_visible(cur_kind, &keyboard_window);
            if !visible_after {
                keyboard_opened_by_us = false;
            }

            was_editable = is_editable;
            last_runtime_id = info.runtime_id;

            if let Ok(mut snap) = snapshot.lock() {
                snap.auto_enabled = auto;
                snap.kind = cur_kind;
                snap.focused_is_editable = is_editable;
                snap.focused_control_type = info.control_type;
                snap.focused_name = info.name;
                snap.keyboard_requested = visible_after;
                snap.typing_mode_active = visible_after;
                if let Some(msg) = event_msg {
                    snap.last_event = msg;
                }
            }
        }

        // Sleep briefly, waking early if a pointer click arrives.
        for _ in 0..4 {
            if stop_flag.load(Ordering::Acquire) || click_hint.load(Ordering::Acquire) {
                break;
            }
            thread::sleep(Duration::from_millis(35));
        }
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

struct FocusedInfo {
    is_editable: bool,
    is_self: bool,
    control_type: String,
    name: String,
    runtime_id: Vec<i32>,
}

unsafe fn inspect_focused_element(uia: &IUIAutomation, self_pid: u32) -> FocusedInfo {
    let Ok(el) = (unsafe { uia.GetFocusedElement() }) else {
        return FocusedInfo {
            is_editable: false,
            is_self: false,
            control_type: "None".to_string(),
            name: String::new(),
            runtime_id: Vec::new(),
        };
    };

    let pid = unsafe { el.CurrentProcessId().unwrap_or(0) } as u32;
    let is_self = pid == self_pid;

    let ctrl_type_id = unsafe { el.CurrentControlType().unwrap_or_default() };
    let control_type = control_type_label(ctrl_type_id.0).to_string();

    let name = unsafe { el.CurrentName().map(|b| b.to_string()).unwrap_or_default() };
    let name_short = if name.chars().count() > 42 {
        let truncated: String = name.chars().take(42).collect();
        format!("{truncated}…")
    } else {
        name
    };

    let mut is_editable = false;
    if ctrl_type_id == UIA_EditControlTypeId || ctrl_type_id == UIA_DocumentControlTypeId {
        is_editable = true;
        // Exclude read-only edit/document controls if ValuePattern reports read-only.
        if let Ok(pat_unk) = unsafe { el.GetCurrentPattern(UIA_ValuePatternId) } {
            if let Ok(val_pat) = pat_unk.cast::<IUIAutomationValuePattern>() {
                if let Ok(ro) = unsafe { val_pat.CurrentIsReadOnly() } {
                    if ro.as_bool() {
                        is_editable = false;
                    }
                }
            }
        }
        // Check if Document actually supports editable text rather than a static web page.
        if ctrl_type_id == UIA_DocumentControlTypeId && is_editable {
            if let Ok(pat_unk) = unsafe { el.GetCurrentPattern(UIA_TextPatternId) } {
                let has_text_pat = pat_unk.cast::<IUIAutomationTextPattern>().is_ok();
                if !has_text_pat {
                    is_editable = false;
                }
            }
        }
    } else if ctrl_type_id == UIA_ComboBoxControlTypeId {
        // Editable comboboxes expose a writable ValuePattern.
        if let Ok(pat_unk) = unsafe { el.GetCurrentPattern(UIA_ValuePatternId) } {
            if let Ok(val_pat) = pat_unk.cast::<IUIAutomationValuePattern>() {
                if let Ok(ro) = unsafe { val_pat.CurrentIsReadOnly() } {
                    is_editable = !ro.as_bool();
                }
            }
        }
    }

    // Grab stable identity (process + control type + native hwnd) so typing inside a text field
    // does not change its identity and erroneously re-open a dismissed keyboard.
    let hwnd_val = unsafe { el.CurrentNativeWindowHandle().map(|h| h.0 as isize).unwrap_or(0) } as i32;
    let runtime_id = if hwnd_val != 0 {
        vec![pid as i32, ctrl_type_id.0, hwnd_val]
    } else {
        vec![pid as i32, ctrl_type_id.0]
    };

    FocusedInfo {
        is_editable,
        is_self,
        control_type,
        name: name_short,
        runtime_id,
    }
}

fn control_type_label(id: i32) -> &'static str {
    match id {
        50000 => "Button",
        50001 => "Calendar",
        50002 => "CheckBox",
        50003 => "ComboBox",
        50004 => "Text Field (Edit)",
        50005 => "Hyperlink",
        50006 => "Image",
        50007 => "ListItem",
        50008 => "List",
        50009 => "Menu",
        50010 => "MenuBar",
        50011 => "MenuItem",
        50012 => "ProgressBar",
        50013 => "RadioButton",
        50014 => "ScrollBar",
        50015 => "Slider",
        50016 => "Spinner",
        50017 => "StatusBar",
        50018 => "Tab",
        50019 => "TabItem",
        50020 => "Text",
        50021 => "ToolBar",
        50022 => "ToolTip",
        50023 => "Tree",
        50024 => "TreeItem",
        50025 => "Custom",
        50026 => "Group",
        50027 => "Thumb",
        50028 => "DataGrid",
        50029 => "DataItem",
        50030 => "Document",
        50031 => "SplitButton",
        50032 => "Window",
        50033 => "Pane",
        _ => "Control",
    }
}

fn find_osk_hwnd() -> Option<HWND> {
    let cls = HSTRING::from("OSKMainClass");
    let hwnd = unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) }.ok()?;
    if hwnd.0.is_null() {
        None
    } else {
        Some(hwnd)
    }
}

fn is_touch_keyboard_open() -> bool {
    // On Windows 11 the Touch Keyboard host window uses class "IPTip_Main_Window" or CoreWindow inside TextInputHost.
    let mut found = false;
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let mut buf = [0u16; 64];
        let len = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetClassNameW(hwnd, &mut buf)
        };
        if len > 0 {
            let class_name = String::from_utf16_lossy(&buf[..len as usize]);
            if class_name == "IPTip_Main_Window" {
                let visible = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool()
                };
                if visible {
                    unsafe { *(lparam.0 as *mut bool) = true };
                    return false.into();
                }
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut found as *mut bool as isize));
    }
    found
}

fn is_keyboard_visible(kind: OskKeyboardKind, kb_win: &ControllerKeyboardWindow) -> bool {
    match kind {
        OskKeyboardKind::ControllerKeyboard => kb_win.is_visible(),
        OskKeyboardKind::TouchKeyboard => is_touch_keyboard_open(),
        OskKeyboardKind::ClassicOsk => find_osk_hwnd().is_some(),
    }
}

fn open_keyboard_for_kind(kind: OskKeyboardKind, kb_win: &ControllerKeyboardWindow) {
    match kind {
        OskKeyboardKind::ControllerKeyboard => kb_win.show(),
        other => open_keyboard_now(other),
    }
}

fn close_keyboard_for_kind(kind: OskKeyboardKind, kb_win: &ControllerKeyboardWindow) {
    match kind {
        OskKeyboardKind::ControllerKeyboard => kb_win.hide(),
        other => close_keyboard_now(other),
    }
}

fn invoke_tabtip_toggle() -> bool {
    unsafe {
        if let Some(tip) = TipInvocation::from_com(&CLSID_UI_HOST_NO_LAUNCH) {
            let desktop = GetDesktopWindow();
            return tip.toggle(desktop);
        }
    }
    false
}

fn launch_tabtip_exe() {
    let tabtip_path = HSTRING::from(r"C:\Program Files\Common Files\microsoft shared\ink\TabTip.exe");
    let open_verb = HSTRING::from("open");
    unsafe {
        let res = ShellExecuteW(
            None,
            PCWSTR(open_verb.as_ptr()),
            PCWSTR(tabtip_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            // Fallback to classic osk.exe if TabTip is unavailable.
            let _ = Command::new("osk.exe").spawn();
        }
    }
}

fn launch_osk_exe() {
    let osk = HSTRING::from("osk.exe");
    let open_verb = HSTRING::from("open");
    unsafe {
        let res = ShellExecuteW(
            None,
            PCWSTR(open_verb.as_ptr()),
            PCWSTR(osk.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            let _ = Command::new("osk.exe").spawn();
        }
    }
}

pub fn open_keyboard_now(kind: OskKeyboardKind) {
    match kind {
        OskKeyboardKind::ControllerKeyboard => {}
        OskKeyboardKind::TouchKeyboard => {
            if !is_touch_keyboard_open() {
                if !invoke_tabtip_toggle() {
                    launch_tabtip_exe();
                }
            }
        }
        OskKeyboardKind::ClassicOsk => {
            if find_osk_hwnd().is_none() {
                launch_osk_exe();
            }
        }
    }
}

pub fn close_keyboard_now(kind: OskKeyboardKind) {
    match kind {
        OskKeyboardKind::ControllerKeyboard => {}
        OskKeyboardKind::TouchKeyboard => {
            if is_touch_keyboard_open() {
                let _ = invoke_tabtip_toggle();
            }
        }
        OskKeyboardKind::ClassicOsk => {
            if let Some(hwnd) = find_osk_hwnd() {
                unsafe {
                    let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, windows::Win32::Foundation::WPARAM(SC_CLOSE), LPARAM(0));
                }
            }
        }
    }
}

pub fn toggle_keyboard_now(kind: OskKeyboardKind) -> bool {
    // Ensure COM is initialized if invoked from a thread without it (harmless if already init).
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let was_open = match kind {
        OskKeyboardKind::ControllerKeyboard => false,
        OskKeyboardKind::TouchKeyboard => is_touch_keyboard_open(),
        OskKeyboardKind::ClassicOsk => find_osk_hwnd().is_some(),
    };
    match kind {
        OskKeyboardKind::ControllerKeyboard => false,
        OskKeyboardKind::TouchKeyboard => {
            if !invoke_tabtip_toggle() {
                launch_tabtip_exe();
                return true;
            }
            !was_open
        }
        OskKeyboardKind::ClassicOsk => {
            if was_open {
                close_keyboard_now(kind);
                false
            } else {
                launch_osk_exe();
                true
            }
        }
    }
}

// Keep unused imports suppressed cleanly
#[allow(dead_code)]
fn _unused(_: *mut c_void) {}
