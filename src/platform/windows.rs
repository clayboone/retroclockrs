use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, Once, OnceLock};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW, LoadIconW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    TrackPopupMenu, CW_USEDEFAULT, GWL_EXSTYLE, IDC_ARROW, IDI_APPLICATION, MSG, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP,
    WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use crate::platform::TrayCommand;
use crate::style::{canvas_size_for_radius, DEFAULT_CIRCLE_RADIUS};

/// Current clock radius stored as f32 bits so the subclass proc can read it lock-free.
static CURRENT_RADIUS_BITS: AtomicU32 = AtomicU32::new(0);
static TRAY_INIT: Once = Once::new();
static TRAY_COMMAND_RX: OnceLock<Mutex<Receiver<TrayCommand>>> = OnceLock::new();
static TRAY_COMMAND_TX: OnceLock<Sender<TrayCommand>> = OnceLock::new();

const WM_TRAYICON: u32 = WM_APP + 1;
const TRAY_ICON_UID: u32 = 1;
const TRAY_MENU_TOGGLE: usize = 1001;
const TRAY_MENU_CONFIG: usize = 1002;
const TRAY_MENU_QUIT: usize = 1003;

/// Update the radius used by the WM_NCHITTEST subclass for click-through detection.
/// Call once per frame from the egui update loop before painting.
pub fn update_radius(radius: f32) {
    CURRENT_RADIUS_BITS.store(radius.to_bits(), Ordering::Relaxed);
}

/// Return the current cursor position in screen (physical pixel) coordinates.
pub fn get_cursor_screen_pos() -> Option<egui::Pos2> {
    use eframe::egui;
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        if GetCursorPos(&mut pt) != 0 {
            Some(egui::pos2(pt.x as f32, pt.y as f32))
        } else {
            None
        }
    }
}

/// Return true while the physical RMB is currently down.
pub fn is_secondary_button_down() -> bool {
    unsafe {
        // Negative return => high-order bit set => key/button currently down.
        windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
            windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RBUTTON as i32,
        ) < 0
    }
}

type SubclassProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hwnd: HWND,
        pfnsubclass: SubclassProc,
        uidsubclass: usize,
        dwrefdata: usize,
    ) -> BOOL;
    fn DefSubclassProc(hwnd: HWND, umsg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
}

const WM_NCHITTEST: u32 = 0x0084;
const HTTRANSPARENT: LRESULT = -1;
const SUBCLASS_ID: usize = 1;

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide_into<const N: usize>(dst: &mut [u16; N], src: &[u16]) {
    let len = src.len().min(N.saturating_sub(1));
    dst[..len].copy_from_slice(&src[..len]);
    dst[len] = 0;
}

unsafe fn send_tray_command(cmd: TrayCommand) {
    if let Some(tx) = TRAY_COMMAND_TX.get() {
        let _ = tx.send(cmd);
    }
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_UID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = LoadIconW(0, IDI_APPLICATION);
    copy_wide_into(&mut nid.szTip, &wide_null("RetroClock RS"));
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn delete_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_UID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }

    let toggle = wide_null("Show/Hide Clock");
    let config = wide_null("Open Config");
    let quit = wide_null("Quit");
    AppendMenuW(menu, 0x0000, TRAY_MENU_TOGGLE, toggle.as_ptr());
    AppendMenuW(menu, 0x0000, TRAY_MENU_CONFIG, config.as_ptr());
    AppendMenuW(menu, 0x0000, TRAY_MENU_QUIT, quit.as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut pt) != 0 {
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
    }

    DestroyMenu(menu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAYICON => {
            let mouse_msg = lparam as u32;
            if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            } else if mouse_msg == WM_LBUTTONDBLCLK {
                send_tray_command(TrayCommand::ToggleVisibility);
            }
            0
        }
        WM_COMMAND => {
            let menu_id = wparam & 0xFFFF;
            match menu_id {
                TRAY_MENU_TOGGLE => send_tray_command(TrayCommand::ToggleVisibility),
                TRAY_MENU_CONFIG => send_tray_command(TrayCommand::OpenConfig),
                TRAY_MENU_QUIT => {
                    send_tray_command(TrayCommand::Quit);
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            delete_tray_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn tray_thread_main() {
    let class_name = wide_null("RetroClockRsTrayWindowClass");
    let instance = GetModuleHandleW(std::ptr::null());
    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(tray_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: 0,
        hCursor: LoadIconW(0, IDC_ARROW),
        hbrBackground: 0,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&wc);

    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        class_name.as_ptr(),
        WS_OVERLAPPED,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        0,
        0,
        instance,
        std::ptr::null_mut(),
    );

    if hwnd == 0 {
        return;
    }

    add_tray_icon(hwnd);

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
        DispatchMessageW(&msg);
    }
}

pub fn install_tray() {
    TRAY_INIT.call_once(|| {
        let (tx, rx) = mpsc::channel();
        let _ = TRAY_COMMAND_TX.set(tx);
        let _ = TRAY_COMMAND_RX.set(Mutex::new(rx));
        std::thread::spawn(|| unsafe {
            tray_thread_main();
        });
    });
}

pub fn take_tray_commands() -> Vec<TrayCommand> {
    let mut out = Vec::new();
    if let Some(rx) = TRAY_COMMAND_RX.get() {
        if let Ok(guard) = rx.lock() {
            out.extend(guard.try_iter());
        }
    }
    out
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid_subclass: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        // ScreenToClient + GetClientRect operate in physical pixels, so derive
        // circle center/radius from the physical client rect to handle any DPI.
        let mut cr = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut cr);
        let phys_w = (cr.right - cr.left) as f32;
        let phys_h = (cr.bottom - cr.top) as f32;

        // Read the current logical radius from the atomic; fall back to default
        // on the very first frame before update_radius() has been called.
        let bits = CURRENT_RADIUS_BITS.load(Ordering::Relaxed);
        let logical_radius = if bits == 0 {
            DEFAULT_CIRCLE_RADIUS
        } else {
            f32::from_bits(bits)
        };
        let logical_canvas = canvas_size_for_radius(logical_radius);
        let dpi_scale = phys_w / logical_canvas;
        let phys_radius = logical_radius * dpi_scale;
        let cx = phys_w / 2.0;
        let cy = phys_h / 2.0;

        // lparam: low word = screen X, high word = screen Y
        let screen_x = (lparam as u32 & 0xFFFF) as i16 as i32;
        let screen_y = ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32;
        let mut pt = POINT {
            x: screen_x,
            y: screen_y,
        };
        ScreenToClient(hwnd, &mut pt);

        let dx = pt.x as f32 - cx;
        let dy = pt.y as f32 - cy;
        if dx * dx + dy * dy > phys_radius * phys_radius {
            return HTTRANSPARENT;
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe fn install_subclass(hwnd: HWND) {
    SetWindowSubclass(hwnd, subclass_proc, SUBCLASS_ID, 0);
}

unsafe fn configure_overlay_window(hwnd: HWND) {
    let current_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let updated_ex = (current_ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & !WS_EX_APPWINDOW;
    if updated_ex != current_ex {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated_ex as isize);
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
    }
}

pub fn install_overlay_hooks(frame: &mut eframe::Frame, installed: &mut bool) {
    if *installed {
        return;
    }

    if let Ok(handle) = frame.window_handle() {
        if let RawWindowHandle::Win32(h) = handle.as_raw() {
            unsafe {
                configure_overlay_window(h.hwnd.get() as _);
                install_subclass(h.hwnd.get() as _);
            }
            *installed = true;
        }
    }
}

/// Reassert top-most z-order without activating or moving the window.
/// Safe to call every frame; cost is a single Win32 call that is a no-op when
/// the window is already topmost.
pub fn reassert_topmost(frame: &mut eframe::Frame) {
    if let Ok(handle) = frame.window_handle() {
        if let RawWindowHandle::Win32(h) = handle.as_raw() {
            const HWND_TOPMOST: HWND = -1_isize as HWND;
            unsafe {
                SetWindowPos(
                    h.hwnd.get() as _,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}
