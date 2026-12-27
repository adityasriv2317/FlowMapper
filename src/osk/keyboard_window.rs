use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject,
    InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DEFAULT_PITCH, DT_CENTER,
    DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FF_SWISS, FONT_CHARSET, FONT_CLIP_PRECISION,
    FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, NULL_BRUSH, PAINTSTRUCT,
    PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetCursor, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT,
    GWLP_USERDATA, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_SIZEALL, LWA_ALPHA,
    MA_NOACTIVATE, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_APP, WM_CAPTURECHANGED, WM_CREATE, WM_DESTROY, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST,
    WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::input_output::{send_unicode_text, tap_key};
use crate::mapping::KeyCode;

const WM_APP_SHOW: u32 = WM_APP + 1;
const WM_APP_HIDE: u32 = WM_APP + 2;
const WM_APP_REFRESH: u32 = WM_APP + 3;
const WM_APP_CLOSE: u32 = WM_APP + 4;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const HEADER_HEIGHT_LOGICAL: f32 = 34.0;
const LEGEND_HEIGHT_LOGICAL: f32 = 26.0;
const PADDING_LOGICAL: f32 = 10.0;
const KEY_GAP_LOGICAL: f32 = 5.0;
const KEY_HEIGHT_LOGICAL: f32 = 44.0;
const ROW_UNITS: f32 = 14.5;
const BASE_WIDTH_LOGICAL: f32 = 760.0;
const KEY_ROWS: usize = 5;
const DRAG_THRESHOLD_LOGICAL: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Char { normal: char, shifted: char },
    Text(&'static str),
    VirtualKey(KeyCode),
    Shift,
    CapsLock,
    Close,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub label: &'static str,
    pub shifted_label: &'static str,
    pub width_units: f32,
    pub action: KeyAction,
}

impl KeyDef {
    const fn ch(normal: char, shifted: char, label: &'static str, shifted_label: &'static str) -> Self {
        Self {
            label,
            shifted_label,
            width_units: 1.0,
            action: KeyAction::Char { normal, shifted },
        }
    }

    const fn vk(label: &'static str, width_units: f32, key: KeyCode) -> Self {
        Self {
            label,
            shifted_label: label,
            width_units,
            action: KeyAction::VirtualKey(key),
        }
    }

    fn display_label(&self, shift_effective: bool, caps_lock: bool) -> &'static str {
        match self.action {
            KeyAction::Char { normal, .. } if normal.is_ascii_alphabetic() => {
                if shift_effective ^ caps_lock {
                    self.shifted_label
                } else {
                    self.label
                }
            }
            _ => {
                if shift_effective {
                    self.shifted_label
                } else {
                    self.label
                }
            }
        }
    }

    fn is_accent_key(&self) -> bool {
        matches!(
            self.action,
            KeyAction::VirtualKey(KeyCode::Enter)
                | KeyAction::VirtualKey(KeyCode::Backspace)
                | KeyAction::Shift
                | KeyAction::CapsLock
                | KeyAction::Close
        )
    }
}

pub fn keyboard_layout() -> &'static [&'static [KeyDef]] {
    const ROW0: &[KeyDef] = &[
        KeyDef::ch('`', '~', "`", "~"),
        KeyDef::ch('1', '!', "1", "!"),
        KeyDef::ch('2', '@', "2", "@"),
        KeyDef::ch('3', '#', "3", "#"),
        KeyDef::ch('4', '$', "4", "$"),
        KeyDef::ch('5', '%', "5", "%"),
        KeyDef::ch('6', '^', "6", "^"),
        KeyDef::ch('7', '&', "7", "&"),
        KeyDef::ch('8', '*', "8", "*"),
        KeyDef::ch('9', '(', "9", "("),
        KeyDef::ch('0', ')', "0", ")"),
        KeyDef::ch('-', '_', "-", "_"),
        KeyDef::ch('=', '+', "=", "+"),
        KeyDef::vk("⌫ Back", 1.5, KeyCode::Backspace),
    ];

    const ROW1: &[KeyDef] = &[
        KeyDef::vk("Tab", 1.5, KeyCode::Tab),
        KeyDef::ch('q', 'Q', "q", "Q"),
        KeyDef::ch('w', 'W', "w", "W"),
        KeyDef::ch('e', 'E', "e", "E"),
        KeyDef::ch('r', 'R', "r", "R"),
        KeyDef::ch('t', 'T', "t", "T"),
        KeyDef::ch('y', 'Y', "y", "Y"),
        KeyDef::ch('u', 'U', "u", "U"),
        KeyDef::ch('i', 'I', "i", "I"),
        KeyDef::ch('o', 'O', "o", "O"),
        KeyDef::ch('p', 'P', "p", "P"),
        KeyDef::ch('[', '{', "[", "{"),
        KeyDef::ch(']', '}', "]", "}"),
        KeyDef::ch('\\', '|', "\\", "|"),
    ];

    const ROW2: &[KeyDef] = &[
        KeyDef {
            label: "Caps",
            shifted_label: "CAPS",
            width_units: 1.75,
            action: KeyAction::CapsLock,
        },
        KeyDef::ch('a', 'A', "a", "A"),
        KeyDef::ch('s', 'S', "s", "S"),
        KeyDef::ch('d', 'D', "d", "D"),
        KeyDef::ch('f', 'F', "f", "F"),
        KeyDef::ch('g', 'G', "g", "G"),
        KeyDef::ch('h', 'H', "h", "H"),
        KeyDef::ch('j', 'J', "j", "J"),
        KeyDef::ch('k', 'K', "k", "K"),
        KeyDef::ch('l', 'L', "l", "L"),
        KeyDef::ch(';', ':', ";", ":"),
        KeyDef::ch('\'', '"', "'", "\""),
        KeyDef::vk("↵ Enter", 1.75, KeyCode::Enter),
    ];

    const ROW3: &[KeyDef] = &[
        KeyDef {
            label: "⇧ Shift",
            shifted_label: "⇧ SHIFT",
            width_units: 2.25,
            action: KeyAction::Shift,
        },
        KeyDef::ch('z', 'Z', "z", "Z"),
        KeyDef::ch('x', 'X', "x", "X"),
        KeyDef::ch('c', 'C', "c", "C"),
        KeyDef::ch('v', 'V', "v", "V"),
        KeyDef::ch('b', 'B', "b", "B"),
        KeyDef::ch('n', 'N', "n", "N"),
        KeyDef::ch('m', 'M', "m", "M"),
        KeyDef::ch(',', '<', ",", "<"),
        KeyDef::ch('.', '>', ".", ">"),
        KeyDef::ch('/', '?', "/", "?"),
        KeyDef {
            label: "⇧ Shift",
            shifted_label: "⇧ SHIFT",
            width_units: 2.25,
            action: KeyAction::Shift,
        },
    ];

    const ROW4: &[KeyDef] = &[
        KeyDef::vk("Esc", 1.5, KeyCode::Escape),
        KeyDef::vk("←", 1.0, KeyCode::Left),
        KeyDef::vk("↑", 1.0, KeyCode::Up),
        KeyDef::vk("↓", 1.0, KeyCode::Down),
        KeyDef::vk("→", 1.0, KeyCode::Right),
        KeyDef::vk("Space", 4.5, KeyCode::Space),
        KeyDef::ch('@', '@', "@", "@"),
        KeyDef {
            label: ".com",
            shifted_label: ".COM",
            width_units: 1.5,
            action: KeyAction::Text(".com"),
        },
        KeyDef {
            label: "✕ Hide",
            shifted_label: "✕ Hide",
            width_units: 2.0,
            action: KeyAction::Close,
        },
    ];

    &[ROW0, ROW1, ROW2, ROW3, ROW4]
}

#[derive(Debug, Clone)]
pub struct KeyboardOverlayState {
    pub visible: bool,
    pub selected_row: usize,
    pub selected_col: usize,
    pub hovered_key: Option<(usize, usize)>,
    pub pressed_key: Option<(usize, usize)>,
    pub close_btn_hovered: bool,
    pub close_btn_pressed: bool,
    pub lt_shift_held: bool,
    pub sticky_shift: bool,
    pub caps_lock: bool,
    pub dark_theme: bool,
    pub last_pressed_flash: Option<(usize, usize)>,
}

impl Default for KeyboardOverlayState {
    fn default() -> Self {
        Self {
            visible: false,
            selected_row: 2,
            selected_col: 4, // 'f' right near the middle
            hovered_key: None,
            pressed_key: None,
            close_btn_hovered: false,
            close_btn_pressed: false,
            lt_shift_held: false,
            sticky_shift: false,
            caps_lock: false,
            dark_theme: true,
            last_pressed_flash: None,
        }
    }
}

impl KeyboardOverlayState {
    pub fn shift_active(&self) -> bool {
        self.lt_shift_held || self.sticky_shift
    }

    pub fn current_key(&self) -> KeyDef {
        let rows = keyboard_layout();
        let row = rows[self.selected_row.min(rows.len() - 1)];
        row[self.selected_col.min(row.len() - 1)]
    }

    pub fn move_selection(&mut self, dir: NavDirection) {
        let rows = keyboard_layout();
        let row_idx = self.selected_row.min(rows.len() - 1);
        let col_idx = self.selected_col.min(rows[row_idx].len() - 1);

        match dir {
            NavDirection::Left => {
                let len = rows[row_idx].len();
                self.selected_col = if col_idx == 0 { len - 1 } else { col_idx - 1 };
            }
            NavDirection::Right => {
                let len = rows[row_idx].len();
                self.selected_col = (col_idx + 1) % len;
            }
            NavDirection::Up => {
                let target_row = if row_idx == 0 {
                    rows.len() - 1
                } else {
                    row_idx - 1
                };
                let cx = key_center_unit(rows[row_idx], col_idx);
                self.selected_row = target_row;
                self.selected_col = closest_col_for_center(rows[target_row], cx);
            }
            NavDirection::Down => {
                let target_row = (row_idx + 1) % rows.len();
                let cx = key_center_unit(rows[row_idx], col_idx);
                self.selected_row = target_row;
                self.selected_col = closest_col_for_center(rows[target_row], cx);
            }
        }
    }
}

#[derive(Debug, Default)]
struct DragState {
    active: bool,
    dragging_window: bool,
    start_cursor_x: i32,
    start_cursor_y: i32,
    start_win_x: i32,
    start_win_y: i32,
    origin_key: Option<(usize, usize)>,
    origin_close_btn: bool,
}

fn key_center_unit(row: &[KeyDef], target_col: usize) -> f32 {
    let mut x = 0.0f32;
    for (idx, k) in row.iter().enumerate() {
        if idx == target_col {
            return x + k.width_units * 0.5;
        }
        x += k.width_units;
    }
    x
}

fn closest_col_for_center(row: &[KeyDef], target_cx: f32) -> usize {
    let mut best_col = 0usize;
    let mut best_dist = f32::MAX;
    let mut x = 0.0f32;
    for (idx, k) in row.iter().enumerate() {
        let cx = x + k.width_units * 0.5;
        let dist = (cx - target_cx).abs();
        if dist < best_dist {
            best_dist = dist;
            best_col = idx;
        }
        x += k.width_units;
    }
    best_col
}

fn resolve_char(normal: char, shifted: char, shift_active: bool, caps_lock: bool) -> char {
    if normal.is_ascii_alphabetic() {
        if shift_active ^ caps_lock {
            shifted
        } else {
            normal
        }
    } else if shift_active {
        shifted
    } else {
        normal
    }
}

fn clamp_pos_to_bounds(x: i32, y: i32, w: i32, h: i32, bounds: RECT) -> (i32, i32) {
    let min_x = bounds.left;
    let max_x = (bounds.right - w).max(min_x);
    let min_y = bounds.top;
    let max_y = (bounds.bottom - h).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

fn header_close_rect(width: i32, scale: f32) -> RECT {
    let header_h = (HEADER_HEIGHT_LOGICAL * scale).round() as i32;
    let btn_w = (36.0 * scale).round() as i32;
    let pad = (4.0 * scale).round() as i32;
    RECT {
        left: (width - btn_w - pad).max(0),
        top: pad,
        right: (width - pad).max(0),
        bottom: (header_h - pad).max(pad),
    }
}

fn point_in_rect(x: i32, y: i32, rc: RECT) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

/// Thread-safe handle to the built-in non-activating controller On-Screen Keyboard overlay.
pub struct ControllerKeyboardWindow {
    hwnd: Arc<AtomicIsize>,
    visible: Arc<AtomicBool>,
    state: Arc<Mutex<KeyboardOverlayState>>,
    on_dismiss_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
    worker: Option<JoinHandle<()>>,
}

struct WindowUserData {
    state: Arc<Mutex<KeyboardOverlayState>>,
    visible: Arc<AtomicBool>,
    on_dismiss_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
    drag: Mutex<DragState>,
    tracking_mouse_leave: AtomicBool,
    user_moved: AtomicBool,
    saved_pos: Mutex<Option<(i32, i32)>>,
}

impl ControllerKeyboardWindow {
    pub fn start(on_dismiss: impl Fn() + Send + Sync + 'static) -> Self {
        let hwnd = Arc::new(AtomicIsize::new(0));
        let visible = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(KeyboardOverlayState::default()));
        let on_dismiss_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>> =
            Arc::new(Mutex::new(Some(Box::new(on_dismiss))));

        let t_hwnd = Arc::clone(&hwnd);
        let t_vis = Arc::clone(&visible);
        let t_state = Arc::clone(&state);
        let t_cb = Arc::clone(&on_dismiss_cb);

        let worker = thread::Builder::new()
            .name("flow-mapper-osk-ui".to_string())
            .spawn(move || {
                run_keyboard_window_thread(t_hwnd, t_vis, t_state, t_cb);
            })
            .expect("failed to spawn controller keyboard UI thread");

        Self {
            hwnd,
            visible,
            state,
            on_dismiss_cb,
            worker: Some(worker),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Acquire)
    }

    pub fn show(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.visible = true;
            st.lt_shift_held = false;
            st.pressed_key = None;
            st.close_btn_pressed = false;
        }
        self.visible.store(true, Ordering::Release);
        self.post_msg(WM_APP_SHOW);
    }

    pub fn hide(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.visible = false;
            st.lt_shift_held = false;
            st.sticky_shift = false;
            st.hovered_key = None;
            st.pressed_key = None;
            st.close_btn_hovered = false;
            st.close_btn_pressed = false;
        }
        self.visible.store(false, Ordering::Release);
        self.post_msg(WM_APP_HIDE);
    }

    pub fn set_dark_theme(&self, dark: bool) {
        let changed = if let Ok(mut st) = self.state.lock() {
            if st.dark_theme != dark {
                st.dark_theme = dark;
                true
            } else {
                false
            }
        } else {
            false
        };
        if changed && self.is_visible() {
            self.post_msg(WM_APP_REFRESH);
        }
    }

    pub fn move_selection(&self, dir: NavDirection) {
        if let Ok(mut st) = self.state.lock() {
            st.move_selection(dir);
            st.last_pressed_flash = None;
        }
        self.post_msg(WM_APP_REFRESH);
    }

    pub fn set_lt_shift(&self, held: bool) {
        let changed = if let Ok(mut st) = self.state.lock() {
            if st.lt_shift_held != held {
                st.lt_shift_held = held;
                true
            } else {
                false
            }
        } else {
            false
        };
        if changed && self.is_visible() {
            self.post_msg(WM_APP_REFRESH);
        }
    }

    pub fn press_selected(&self) {
        let (key, shift_active, caps_lock, row, col) = match self.state.lock() {
            Ok(mut st) => {
                let k = st.current_key();
                let sa = st.shift_active();
                let cl = st.caps_lock;
                let r = st.selected_row;
                let c = st.selected_col;
                st.last_pressed_flash = Some((r, c));
                (k, sa, cl, r, c)
            }
            Err(_) => return,
        };
        self.execute_key(key, shift_active, caps_lock, row, col);
    }

    fn execute_key(&self, key: KeyDef, shift_active: bool, caps_lock: bool, _row: usize, _col: usize) {
        match key.action {
            KeyAction::Char { normal, shifted } => {
                let ch = resolve_char(normal, shifted, shift_active, caps_lock);
                let mut buf = [0u8; 4];
                send_unicode_text(ch.encode_utf8(&mut buf));
                if let Ok(mut st) = self.state.lock() {
                    if st.sticky_shift {
                        st.sticky_shift = false;
                    }
                }
            }
            KeyAction::Text(s) => {
                if shift_active {
                    send_unicode_text(&s.to_uppercase());
                } else {
                    send_unicode_text(s);
                }
                if let Ok(mut st) = self.state.lock() {
                    st.sticky_shift = false;
                }
            }
            KeyAction::VirtualKey(vk) => {
                tap_key(vk);
            }
            KeyAction::Shift => {
                if let Ok(mut st) = self.state.lock() {
                    st.sticky_shift = !st.sticky_shift;
                }
            }
            KeyAction::CapsLock => {
                if let Ok(mut st) = self.state.lock() {
                    st.caps_lock = !st.caps_lock;
                }
            }
            KeyAction::Close => {
                self.hide();
                if let Ok(cb) = self.on_dismiss_cb.lock() {
                    if let Some(ref f) = *cb {
                        f();
                    }
                }
                return;
            }
        }
        self.post_msg(WM_APP_REFRESH);
    }

    fn post_msg(&self, msg: u32) {
        let raw = self.hwnd.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            unsafe {
                let _ = PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.post_msg(WM_APP_CLOSE);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ControllerKeyboardWindow {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

fn window_size_for_scale(scale: f32) -> (i32, i32) {
    let w = (BASE_WIDTH_LOGICAL * scale).round() as i32;
    let h = ((HEADER_HEIGHT_LOGICAL
        + PADDING_LOGICAL * 2.0
        + KEY_ROWS as f32 * KEY_HEIGHT_LOGICAL
        + (KEY_ROWS as f32 - 1.0) * KEY_GAP_LOGICAL
        + LEGEND_HEIGHT_LOGICAL)
        * scale)
        .round() as i32;
    (w, h)
}

fn compute_key_rect(row_idx: usize, col_idx: usize, width: i32, scale: f32) -> RECT {
    let rows = keyboard_layout();
    let row = rows[row_idx];
    let pad = PADDING_LOGICAL * scale;
    let gap = KEY_GAP_LOGICAL * scale;
    let header_h = HEADER_HEIGHT_LOGICAL * scale;
    let key_h = KEY_HEIGHT_LOGICAL * scale;
    let usable_w = width as f32 - pad * 2.0 - gap * (row.len() as f32 - 1.0);
    let unit_w = usable_w / ROW_UNITS;

    let mut x = pad;
    for (idx, k) in row.iter().enumerate() {
        let kw = k.width_units * unit_w;
        if idx == col_idx {
            let y = header_h + pad + row_idx as f32 * (key_h + gap);
            return RECT {
                left: x.round() as i32,
                top: y.round() as i32,
                right: (x + kw).round() as i32,
                bottom: (y + key_h).round() as i32,
            };
        }
        x += kw + gap;
    }
    RECT::default()
}

fn hit_test_key(x: i32, y: i32, width: i32, scale: f32) -> Option<(usize, usize)> {
    let rows = keyboard_layout();
    for (r_idx, row) in rows.iter().enumerate() {
        for c_idx in 0..row.len() {
            let rc = compute_key_rect(r_idx, c_idx, width, scale);
            if point_in_rect(x, y, rc) {
                return Some((r_idx, c_idx));
            }
        }
    }
    None
}

fn run_keyboard_window_thread(
    hwnd_out: Arc<AtomicIsize>,
    visible: Arc<AtomicBool>,
    state: Arc<Mutex<KeyboardOverlayState>>,
    on_dismiss_cb: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
) {
    static CLASS_INIT: OnceLock<()> = OnceLock::new();
    let class_name = w!("FlowMapperControllerKeyboard");
    let hinst: HINSTANCE = unsafe {
        GetModuleHandleW(None)
            .map(|m| HINSTANCE(m.0))
            .unwrap_or_default()
    };

    CLASS_INIT.get_or_init(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(keyboard_wnd_proc),
            hInstance: hinst,
            lpszClassName: class_name,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
    });

    let user_data = Box::new(WindowUserData {
        state,
        visible,
        on_dismiss_cb,
        drag: Mutex::new(DragState::default()),
        tracking_mouse_leave: AtomicBool::new(false),
        user_moved: AtomicBool::new(false),
        saved_pos: Mutex::new(None),
    });
    let user_ptr = Box::into_raw(user_data);

    let ex_style = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED;
    let hwnd = match unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("Flow Mapper Keyboard"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            294,
            None,
            None,
            Some(hinst),
            Some(user_ptr as *const core::ffi::c_void),
        )
    } {
        Ok(h) => h,
        Err(_) => {
            unsafe {
                drop(Box::from_raw(user_ptr));
            }
            return;
        }
    };

    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 246, LWA_ALPHA);
    }
    position_keyboard_window(hwnd, None);
    hwnd_out.store(hwnd.0 as isize, Ordering::Release);

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    hwnd_out.store(0, Ordering::Release);
}

fn position_keyboard_window(hwnd: HWND, saved_pos: Option<(i32, i32)>) {
    let scale = dpi_scale(hwnd);
    let (w, h) = window_size_for_scale(scale);

    let (x, y) = if let Some((sx, sy)) = saved_pos {
        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
        if vw > 0 && vh > 0 {
            let vbounds = RECT {
                left: vx,
                top: vy,
                right: vx + vw,
                bottom: vy + vh,
            };
            clamp_pos_to_bounds(sx, sy, w, h, vbounds)
        } else {
            (sx, sy)
        }
    } else {
        let mut work = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work as *mut RECT as *mut core::ffi::c_void),
                Default::default(),
            )
        };
        if ok.is_ok() {
            let work_w = work.right - work.left;
            let x = work.left + (work_w - w) / 2;
            let margin = (22.0 * scale).round() as i32;
            let y = (work.bottom - h - margin).max(work.top + margin);
            (x, y)
        } else {
            (200, 500)
        }
    };

    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

struct Palette {
    bg: COLORREF,
    border: COLORREF,
    header_bg: COLORREF,
    header_text: COLORREF,
    header_hint: COLORREF,
    close_hover_bg: COLORREF,
    key_bg: COLORREF,
    key_hover_bg: COLORREF,
    key_pressed_bg: COLORREF,
    key_special_bg: COLORREF,
    key_selected_bg: COLORREF,
    key_active_bg: COLORREF,
    key_border: COLORREF,
    key_hover_border: COLORREF,
    key_selected_border: COLORREF,
    key_text: COLORREF,
    key_selected_text: COLORREF,
    legend_text: COLORREF,
    accent_text: COLORREF,
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(26, 29, 36),
                border: rgb(66, 74, 88),
                header_bg: rgb(19, 22, 28),
                header_text: rgb(224, 230, 240),
                header_hint: rgb(134, 146, 166),
                close_hover_bg: rgb(196, 43, 28),
                key_bg: rgb(42, 47, 58),
                key_hover_bg: rgb(56, 63, 78),
                key_pressed_bg: rgb(118, 210, 255),
                key_special_bg: rgb(35, 39, 49),
                key_selected_bg: rgb(76, 194, 255),
                key_active_bg: rgb(46, 140, 210),
                key_border: rgb(62, 68, 82),
                key_hover_border: rgb(104, 152, 190),
                key_selected_border: rgb(166, 226, 255),
                key_text: rgb(242, 245, 250),
                key_selected_text: rgb(10, 18, 28),
                legend_text: rgb(156, 168, 186),
                accent_text: rgb(76, 194, 255),
            }
        } else {
            Self {
                bg: rgb(242, 245, 250),
                border: rgb(196, 204, 218),
                header_bg: rgb(226, 232, 242),
                header_text: rgb(28, 34, 44),
                header_hint: rgb(104, 114, 130),
                close_hover_bg: rgb(196, 43, 28),
                key_bg: rgb(255, 255, 255),
                key_hover_bg: rgb(235, 242, 252),
                key_pressed_bg: rgb(0, 82, 158),
                key_special_bg: rgb(232, 237, 245),
                key_selected_bg: rgb(0, 103, 192),
                key_active_bg: rgb(0, 82, 158),
                key_border: rgb(204, 212, 224),
                key_hover_border: rgb(96, 154, 212),
                key_selected_border: rgb(0, 74, 140),
                key_text: rgb(24, 30, 38),
                key_selected_text: rgb(255, 255, 255),
                legend_text: rgb(88, 98, 114),
                accent_text: rgb(0, 103, 192),
            }
        }
    }
}

fn draw_keyboard(hwnd: HWND, state: &KeyboardOverlayState) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.0.is_null() {
        return;
    }

    let mut rc = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
    let width = rc.right - rc.left;
    let height = rc.bottom - rc.top;
    if width <= 0 || height <= 0 {
        unsafe {
            let _ = EndPaint(hwnd, &ps);
        }
        return;
    }

    let scale = dpi_scale(hwnd);
    let pal = Palette::for_theme(state.dark_theme);

    let mem_dc = unsafe { CreateCompatibleDC(Some(hdc)) };
    let mem_bmp = unsafe { CreateCompatibleBitmap(hdc, width, height) };
    let old_bmp = unsafe { SelectObject(mem_dc, mem_bmp.into()) };

    // Background
    let bg_brush = unsafe { CreateSolidBrush(pal.bg) };
    unsafe {
        FillRect(mem_dc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush.into());
    }

    // Header bar
    let header_h = (HEADER_HEIGHT_LOGICAL * scale).round() as i32;
    let header_rc = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: header_h,
    };
    let hdr_brush = unsafe { CreateSolidBrush(pal.header_bg) };
    unsafe {
        FillRect(mem_dc, &header_rc, hdr_brush);
        let _ = DeleteObject(hdr_brush.into());
    }

    // Outer frame border
    let frame_pen = unsafe { CreatePen(PS_SOLID, 1, pal.border) };
    let old_pen = unsafe { SelectObject(mem_dc, frame_pen.into()) };
    let null_brush = unsafe { GetStockObject(NULL_BRUSH) };
    let old_brush = unsafe { SelectObject(mem_dc, null_brush) };
    let _ = unsafe { RoundRect(mem_dc, 0, 0, width, height, 10, 10) };
    unsafe {
        SelectObject(mem_dc, old_brush);
        SelectObject(mem_dc, old_pen);
        let _ = DeleteObject(frame_pen.into());
    }

    // Fonts
    let make_font = |size_px: f32, weight: i32| unsafe {
        CreateFontW(
            -(size_px * scale).round() as i32,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            FONT_CHARSET(0),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(0),
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(w!("Segoe UI").as_ptr()),
        )
    };
    let header_font = make_font(12.5, FW_SEMIBOLD.0 as i32);
    let hint_font = make_font(11.0, FW_NORMAL.0 as i32);
    let key_font = make_font(14.5, FW_SEMIBOLD.0 as i32);
    let small_key_font = make_font(12.0, FW_BOLD.0 as i32);
    let legend_font = make_font(10.5, FW_NORMAL.0 as i32);

    unsafe {
        SetBkMode(mem_dc, TRANSPARENT);
    }

    let close_rc = header_close_rect(width, scale);

    // Header title with drag grip
    let shift_effective = state.shift_active();
    let mode_tag = if state.lt_shift_held {
        "  ·  SHIFT (LT)"
    } else if state.sticky_shift {
        "  ·  SHIFT"
    } else if state.caps_lock {
        "  ·  CAPS"
    } else {
        ""
    };
    let title = format!("⋮⋮  Flow Mapper Keyboard{mode_tag}");
    let mut title_rc = RECT {
        left: (12.0 * scale).round() as i32,
        top: 0,
        right: close_rc.left - (120.0 * scale).round() as i32,
        bottom: header_h,
    };
    unsafe {
        let old_f = SelectObject(mem_dc, header_font.into());
        SetTextColor(
            mem_dc,
            if shift_effective || state.caps_lock {
                pal.accent_text
            } else {
                pal.header_text
            },
        );
        let mut title_buf: Vec<u16> = title.encode_utf16().collect();
        DrawTextW(
            mem_dc,
            &mut title_buf,
            &mut title_rc,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(mem_dc, old_f);
    }

    // Subtle "Drag to move" hint left of close button
    let mut hint_rc = RECT {
        left: close_rc.left - (130.0 * scale).round() as i32,
        top: 0,
        right: close_rc.left - (10.0 * scale).round() as i32,
        bottom: header_h,
    };
    let mut hint_buf: Vec<u16> = "Drag bar to move".encode_utf16().collect();
    unsafe {
        let old_f = SelectObject(mem_dc, hint_font.into());
        SetTextColor(mem_dc, pal.header_hint);
        DrawTextW(
            mem_dc,
            &mut hint_buf,
            &mut hint_rc,
            DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(mem_dc, old_f);
    }

    // Clickable header close button
    if state.close_btn_hovered || state.close_btn_pressed {
        let cb_brush = unsafe { CreateSolidBrush(pal.close_hover_bg) };
        let cb_pen = unsafe { CreatePen(PS_SOLID, 1, pal.close_hover_bg) };
        let cr = (5.0 * scale).round() as i32;
        unsafe {
            let ob = SelectObject(mem_dc, cb_brush.into());
            let op = SelectObject(mem_dc, cb_pen.into());
            let _ = RoundRect(
                mem_dc,
                close_rc.left,
                close_rc.top,
                close_rc.right,
                close_rc.bottom,
                cr,
                cr,
            );
            SelectObject(mem_dc, ob);
            SelectObject(mem_dc, op);
            let _ = DeleteObject(cb_brush.into());
            let _ = DeleteObject(cb_pen.into());
        }
    }
    let mut x_rc = close_rc;
    let mut x_buf: Vec<u16> = "✕".encode_utf16().collect();
    unsafe {
        let old_f = SelectObject(mem_dc, small_key_font.into());
        SetTextColor(
            mem_dc,
            if state.close_btn_hovered || state.close_btn_pressed {
                rgb(255, 255, 255)
            } else {
                pal.header_text
            },
        );
        DrawTextW(
            mem_dc,
            &mut x_buf,
            &mut x_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(mem_dc, old_f);
    }

    // Keys
    let rows = keyboard_layout();
    let corner = (6.0 * scale).round() as i32;
    for (r_idx, row) in rows.iter().enumerate() {
        for (c_idx, key) in row.iter().enumerate() {
            let mut key_rc = compute_key_rect(r_idx, c_idx, width, scale);
            let is_selected = r_idx == state.selected_row && c_idx == state.selected_col;
            let is_hovered = state.hovered_key == Some((r_idx, c_idx));
            let is_pressed = state.pressed_key == Some((r_idx, c_idx));
            let is_latched = match key.action {
                KeyAction::Shift => shift_effective,
                KeyAction::CapsLock => state.caps_lock,
                _ => false,
            };

            let fill = if is_pressed {
                pal.key_pressed_bg
            } else if is_selected {
                pal.key_selected_bg
            } else if is_latched {
                pal.key_active_bg
            } else if is_hovered {
                pal.key_hover_bg
            } else if key.is_accent_key() {
                pal.key_special_bg
            } else {
                pal.key_bg
            };
            let border = if is_selected || is_pressed {
                pal.key_selected_border
            } else if is_hovered {
                pal.key_hover_border
            } else {
                pal.key_border
            };

            let k_brush = unsafe { CreateSolidBrush(fill) };
            let k_pen = unsafe {
                CreatePen(
                    PS_SOLID,
                    if is_selected || is_pressed || is_hovered {
                        2
                    } else {
                        1
                    },
                    border,
                )
            };
            unsafe {
                let ob = SelectObject(mem_dc, k_brush.into());
                let op = SelectObject(mem_dc, k_pen.into());
                let _ = RoundRect(
                    mem_dc,
                    key_rc.left,
                    key_rc.top,
                    key_rc.right,
                    key_rc.bottom,
                    corner,
                    corner,
                );
                SelectObject(mem_dc, ob);
                SelectObject(mem_dc, op);
                let _ = DeleteObject(k_brush.into());
                let _ = DeleteObject(k_pen.into());
            }

            let label = key.display_label(shift_effective, state.caps_lock);
            let use_small = label.chars().count() > 2;
            let f = if use_small { small_key_font } else { key_font };
            let text_color = if is_selected || is_latched || is_pressed {
                pal.key_selected_text
            } else {
                pal.key_text
            };
            let mut label_buf: Vec<u16> = label.encode_utf16().collect();
            unsafe {
                let old_f = SelectObject(mem_dc, f.into());
                SetTextColor(mem_dc, text_color);
                DrawTextW(
                    mem_dc,
                    &mut label_buf,
                    &mut key_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                SelectObject(mem_dc, old_f);
            }
        }
    }

    // Bottom legend bar
    let legend_h = (LEGEND_HEIGHT_LOGICAL * scale).round() as i32;
    let mut legend_rc = RECT {
        left: 0,
        top: height - legend_h,
        right: width,
        bottom: height - (4.0 * scale).round() as i32,
    };
    let legend_text = "D-Pad: Select  ·  A: Type  ·  B: Back  ·  LT: Shift  ·  Y: Enter  ·  LT+Y: Hide  ·  Mouse: Click & Drag";
    let mut legend_buf: Vec<u16> = legend_text.encode_utf16().collect();
    unsafe {
        let old_f = SelectObject(mem_dc, legend_font.into());
        SetTextColor(mem_dc, pal.legend_text);
        DrawTextW(
            mem_dc,
            &mut legend_buf,
            &mut legend_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(mem_dc, old_f);
    }

    unsafe {
        let _ = BitBlt(hdc, 0, 0, width, height, Some(mem_dc), 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(mem_bmp.into());
        let _ = DeleteObject(header_font.into());
        let _ = DeleteObject(hint_font.into());
        let _ = DeleteObject(key_font.into());
        let _ = DeleteObject(small_key_font.into());
        let _ = DeleteObject(legend_font.into());
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn dismiss_from_wnd_proc(hwnd: HWND, data: &WindowUserData) {
    if let Ok(mut st) = data.state.lock() {
        st.visible = false;
        st.lt_shift_held = false;
        st.sticky_shift = false;
        st.hovered_key = None;
        st.pressed_key = None;
        st.close_btn_hovered = false;
        st.close_btn_pressed = false;
    }
    data.visible.store(false, Ordering::Release);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    if let Ok(cb) = data.on_dismiss_cb.lock() {
        if let Some(ref f) = *cb {
            f();
        }
    }
}

fn execute_key_from_wnd_proc(hwnd: HWND, data: &WindowUserData, r: usize, c: usize) {
    let exec = if let Ok(mut st) = data.state.lock() {
        st.selected_row = r;
        st.selected_col = c;
        let key = keyboard_layout()[r][c];
        let sa = st.shift_active();
        let cl = st.caps_lock;
        Some((key, sa, cl))
    } else {
        None
    };

    if let Some((key, sa, cl)) = exec {
        match key.action {
            KeyAction::Char { normal, shifted } => {
                let ch = resolve_char(normal, shifted, sa, cl);
                let mut buf = [0u8; 4];
                send_unicode_text(ch.encode_utf8(&mut buf));
                if let Ok(mut st) = data.state.lock() {
                    st.sticky_shift = false;
                }
            }
            KeyAction::Text(s) => {
                if sa {
                    send_unicode_text(&s.to_uppercase());
                } else {
                    send_unicode_text(s);
                }
                if let Ok(mut st) = data.state.lock() {
                    st.sticky_shift = false;
                }
            }
            KeyAction::VirtualKey(vk) => tap_key(vk),
            KeyAction::Shift => {
                if let Ok(mut st) = data.state.lock() {
                    st.sticky_shift = !st.sticky_shift;
                }
            }
            KeyAction::CapsLock => {
                if let Ok(mut st) = data.state.lock() {
                    st.caps_lock = !st.caps_lock;
                }
            }
            KeyAction::Close => {
                dismiss_from_wnd_proc(hwnd, data);
                return;
            }
        }
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

unsafe extern "system" fn keyboard_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        // Return HTCLIENT everywhere so manual SetCapture dragging works reliably
        // on WS_EX_NOACTIVATE popup windows and never steals focus or blocks clicks.
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SETCURSOR => {
            let mut pt = POINT::default();
            let mut wrc = RECT::default();
            let mut crc = RECT::default();
            if unsafe { GetCursorPos(&mut pt) }.is_ok()
                && unsafe { GetWindowRect(hwnd, &mut wrc) }.is_ok()
                && unsafe { GetClientRect(hwnd, &mut crc) }.is_ok()
            {
                let x = pt.x - wrc.left;
                let y = pt.y - wrc.top;
                let scale = dpi_scale(hwnd);
                let width = crc.right - crc.left;
                let close_rc = header_close_rect(width, scale);
                let header_h = (HEADER_HEIGHT_LOGICAL * scale).round() as i32;
                let cursor_id = if point_in_rect(x, y, close_rc)
                    || hit_test_key(x, y, width, scale).is_some()
                {
                    IDC_HAND
                } else if y >= 0 && y < header_h {
                    IDC_SIZEALL
                } else {
                    IDC_ARROW
                };
                if let Ok(cursor) = unsafe { LoadCursorW(None, cursor_id) } {
                    unsafe {
                        SetCursor(Some(cursor));
                    }
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_LBUTTONDOWN => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                let l = lparam.0 as u32;
                let x = (l & 0xFFFF) as i16 as i32;
                let y = ((l >> 16) & 0xFFFF) as i16 as i32;
                let mut rc = RECT::default();
                let mut wrc = RECT::default();
                let mut cursor = POINT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut rc) };
                let _ = unsafe { GetWindowRect(hwnd, &mut wrc) };
                let _ = unsafe { GetCursorPos(&mut cursor) };
                let scale = dpi_scale(hwnd);
                let width = rc.right - rc.left;
                let close_rc = header_close_rect(width, scale);
                let on_close = point_in_rect(x, y, close_rc);
                let on_key = if on_close {
                    None
                } else {
                    hit_test_key(x, y, width, scale)
                };

                if let Ok(mut drag) = data.drag.lock() {
                    drag.active = true;
                    // Drag immediately when clicking header, gaps, padding, or bottom bar.
                    drag.dragging_window = !on_close && on_key.is_none();
                    drag.start_cursor_x = cursor.x;
                    drag.start_cursor_y = cursor.y;
                    drag.start_win_x = wrc.left;
                    drag.start_win_y = wrc.top;
                    drag.origin_key = on_key;
                    drag.origin_close_btn = on_close;
                }

                if let Ok(mut st) = data.state.lock() {
                    st.close_btn_pressed = on_close;
                    st.pressed_key = on_key;
                    if let Some((r, c)) = on_key {
                        st.selected_row = r;
                        st.selected_col = c;
                    }
                }

                unsafe {
                    SetCapture(hwnd);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                if !data.tracking_mouse_leave.swap(true, Ordering::AcqRel) {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }

                let mut cursor = POINT::default();
                let _ = unsafe { GetCursorPos(&mut cursor) };
                let scale = dpi_scale(hwnd);

                let move_target = if let Ok(mut drag) = data.drag.lock() {
                    if drag.active {
                        let dx = cursor.x - drag.start_cursor_x;
                        let dy = cursor.y - drag.start_cursor_y;
                        let threshold = (DRAG_THRESHOLD_LOGICAL * scale).round() as i32;
                        if !drag.dragging_window
                            && (dx.abs() >= threshold || dy.abs() >= threshold)
                        {
                            drag.dragging_window = true;
                            if let Ok(mut st) = data.state.lock() {
                                st.pressed_key = None;
                                st.close_btn_pressed = false;
                            }
                        }
                        if drag.dragging_window {
                            Some((drag.start_win_x + dx, drag.start_win_y + dy))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };

                if let Some((nx, ny)) = move_target {
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            nx,
                            ny,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    data.user_moved.store(true, Ordering::Release);
                    if let Ok(mut saved) = data.saved_pos.lock() {
                        *saved = Some((nx, ny));
                    }
                    return LRESULT(0);
                }

                // Update hover feedback when not dragging the window
                let l = lparam.0 as u32;
                let x = (l & 0xFFFF) as i16 as i32;
                let y = ((l >> 16) & 0xFFFF) as i16 as i32;
                let mut rc = RECT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut rc) };
                let width = rc.right - rc.left;
                let close_hover = point_in_rect(x, y, header_close_rect(width, scale));
                let key_hover = if close_hover {
                    None
                } else {
                    hit_test_key(x, y, width, scale)
                };

                let changed = if let Ok(mut st) = data.state.lock() {
                    if st.hovered_key != key_hover || st.close_btn_hovered != close_hover {
                        st.hovered_key = key_hover;
                        st.close_btn_hovered = close_hover;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if changed {
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                let (was_active, was_dragging, origin_key, origin_close) =
                    if let Ok(mut drag) = data.drag.lock() {
                        let res = (
                            drag.active,
                            drag.dragging_window,
                            drag.origin_key,
                            drag.origin_close_btn,
                        );
                        *drag = DragState::default();
                        res
                    } else {
                        (false, false, None, false)
                    };

                unsafe {
                    let _ = ReleaseCapture();
                }

                if let Ok(mut st) = data.state.lock() {
                    st.pressed_key = None;
                    st.close_btn_pressed = false;
                }

                if was_active && !was_dragging {
                    let l = lparam.0 as u32;
                    let x = (l & 0xFFFF) as i16 as i32;
                    let y = ((l >> 16) & 0xFFFF) as i16 as i32;
                    let mut rc = RECT::default();
                    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
                    let scale = dpi_scale(hwnd);
                    let width = rc.right - rc.left;
                    let on_close = point_in_rect(x, y, header_close_rect(width, scale));

                    if origin_close && on_close {
                        dismiss_from_wnd_proc(hwnd, data);
                        return LRESULT(0);
                    }

                    let release_key = hit_test_key(x, y, width, scale);
                    if let Some((r, c)) = release_key.or(origin_key) {
                        execute_key_from_wnd_proc(hwnd, data, r, c);
                        return LRESULT(0);
                    }
                }

                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                if let Ok(mut drag) = data.drag.lock() {
                    *drag = DragState::default();
                }
                if let Ok(mut st) = data.state.lock() {
                    st.pressed_key = None;
                    st.close_btn_pressed = false;
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                data.tracking_mouse_leave.store(false, Ordering::Release);
                if let Ok(mut st) = data.state.lock() {
                    st.hovered_key = None;
                    st.close_btn_hovered = false;
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_APP_SHOW => {
            let saved = {
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
                if !ptr.is_null() {
                    let data = unsafe { &*ptr };
                    if data.user_moved.load(Ordering::Acquire) {
                        data.saved_pos.lock().ok().and_then(|g| *g)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            position_keyboard_window(hwnd, saved);
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_APP_HIDE => {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_APP_REFRESH => {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_APP_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                let data = unsafe { &*ptr };
                if let Ok(st) = data.state.lock() {
                    draw_keyboard(hwnd, &st);
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowUserData;
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
            }
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rows_sum_to_same_unit_width() {
        for (i, row) in keyboard_layout().iter().enumerate() {
            let sum: f32 = row.iter().map(|k| k.width_units).sum();
            assert!(
                (sum - ROW_UNITS).abs() < 1e-4,
                "Row {i} sums to {sum}, expected {ROW_UNITS}"
            );
        }
    }

    #[test]
    fn dpad_navigation_wraps_cleanly() {
        let mut st = KeyboardOverlayState::default();
        st.selected_row = 0;
        st.selected_col = 0;
        st.move_selection(NavDirection::Left);
        assert_eq!(st.selected_col, keyboard_layout()[0].len() - 1);
        st.move_selection(NavDirection::Right);
        assert_eq!(st.selected_col, 0);
        st.move_selection(NavDirection::Up);
        assert_eq!(st.selected_row, keyboard_layout().len() - 1);
        st.move_selection(NavDirection::Down);
        assert_eq!(st.selected_row, 0);
    }

    #[test]
    fn shift_and_caps_resolve_correctly() {
        assert_eq!(resolve_char('a', 'A', false, false), 'a');
        assert_eq!(resolve_char('a', 'A', true, false), 'A');
        assert_eq!(resolve_char('a', 'A', false, true), 'A');
        assert_eq!(resolve_char('a', 'A', true, true), 'a');
        assert_eq!(resolve_char('1', '!', true, false), '!');
        assert_eq!(resolve_char('1', '!', false, true), '1');
    }

    #[test]
    fn hit_testing_matches_keys_and_header_close() {
        let (w, _h) = window_size_for_scale(1.0);
        let first_key = compute_key_rect(0, 0, w, 1.0);
        assert_eq!(
            hit_test_key(first_key.left + 4, first_key.top + 4, w, 1.0),
            Some((0, 0))
        );
        // Header area must miss keys so dragging works.
        assert_eq!(hit_test_key(50, 10, w, 1.0), None);
        let close_rc = header_close_rect(w, 1.0);
        assert!(point_in_rect(close_rc.left + 4, close_rc.top + 4, close_rc));
    }

    #[test]
    fn clamps_saved_position_inside_virtual_screen() {
        let bounds = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(clamp_pos_to_bounds(-200, -100, 760, 294, bounds), (0, 0));
        assert_eq!(clamp_pos_to_bounds(2000, 1200, 760, 294, bounds), (1160, 786));
        assert_eq!(clamp_pos_to_bounds(400, 500, 760, 294, bounds), (400, 500));
    }
}
