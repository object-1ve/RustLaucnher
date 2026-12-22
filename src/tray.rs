//! System tray icon on a dedicated Win32 message-loop thread.
//!
//! The tray thread owns a hidden host window that receives `Shell_NotifyIconW`
//! callbacks. Left click toggles the main window; right click opens a small
//! native menu with "显示主窗口" / "退出 OopsLauncher". GPUI polls the atomic
//! flags in `spawn_hotkey_poll` and performs window/UI actions safely on the
//! main thread. `notify` reuses the same icon for native balloon notifications.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
static TOGGLE_REQUESTED: AtomicBool = AtomicBool::new(false);
static EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);
static SPAWNED: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

const TRAY_CALLBACK: u32 = 0x8000 + 0x42;

pub fn spawn(_main_hwnd: isize) {
    if SPAWNED.swap(true, Ordering::AcqRel) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        if let Err(err) = std::thread::Builder::new()
            .name("oopslauncher-tray".to_string())
            .spawn(|| windows_tray_thread())
        {
            eprintln!("[tray] failed to spawn tray thread: {err}");
            SPAWNED.store(false, Ordering::Release);
        }
    }
}

pub fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Release);
}

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn take_toggle_request() -> bool {
    TOGGLE_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn take_exit_request() -> bool {
    EXIT_REQUESTED.swap(false, Ordering::AcqRel)
}

/// Show a native notification balloon through the existing tray icon.
pub fn notify(title: &str, body: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::{
            NIF_INFO, NIIF_INFO, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
        };
        let raw = TRAY_HWND.load(Ordering::Acquire);
        if raw == 0 {
            return false;
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(raw),
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        let title_wide: Vec<u16> = title.encode_utf16().take(63).collect();
        let body_wide: Vec<u16> = body.encode_utf16().take(255).collect();
        nid.szInfoTitle[..title_wide.len()].copy_from_slice(&title_wide);
        nid.szInfo[..body_wide.len()].copy_from_slice(&body_wide);
        let shown = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool() };
        if !shown {
            eprintln!("[tray] Shell_NotifyIconW(NIM_MODIFY/NIF_INFO) failed");
        }
        shown
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, body);
        false
    }
}

#[cfg(target_os = "windows")]
fn windows_tray_thread() {
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
        GetCursorPos, GetMessageW, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW,
        LoadImageW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, RegisterClassW, SetForegroundWindow,
        TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_COMMAND, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == TRAY_CALLBACK {
            let mouse_msg = (lparam.0 as u32) & 0xFFFF;
            if mouse_msg == WM_LBUTTONUP {
                TOGGLE_REQUESTED.store(true, Ordering::Release);
                return LRESULT(0);
            }
            if mouse_msg == WM_RBUTTONUP {
                unsafe {
                    let menu = match CreatePopupMenu() {
                        Ok(menu) => menu,
                        Err(_) => return LRESULT(0),
                    };
                    let show_label = wide("显示主窗口");
                    let exit_label = wide("退出 OopsLauncher");
                    let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(show_label.as_ptr()));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(exit_label.as_ptr()));
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(hwnd);
                    let _ = TrackPopupMenu(
                        menu,
                        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        None,
                    );
                    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
                    let _ = DestroyMenu(menu);
                }
                return LRESULT(0);
            }
            return LRESULT(0);
        }
        if msg == WM_COMMAND {
            match wparam.0 & 0xFFFF {
                1 => SHOW_REQUESTED.store(true, Ordering::Release),
                2 => EXIT_REQUESTED.store(true, Ordering::Release),
                _ => {}
            }
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    unsafe {
        let module = GetModuleHandleW(None).map(|m| m.0).unwrap_or(0);
        let hinstance = HINSTANCE(module);
        let class_name = wide("OopsLauncherTrayHost");
        let window_title = wide("OopsLauncher Tray Host");

        let wc = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: HICON::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        );
        if hwnd.0 == 0 {
            eprintln!("[tray] failed to create tray host window");
            return;
        }
        TRAY_HWND.store(hwnd.0, Ordering::Release);

        // Prefer the embedded application icon (resource id 1 from build.rs),
        // falling back to the generic application icon.
        let icon = LoadImageW(
            hinstance,
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTCOLOR | windows::Win32::UI::WindowsAndMessaging::LR_DEFAULTSIZE,
        )
        .map(|handle| HICON(handle.0))
        .or_else(|_| LoadIconW(None, IDI_APPLICATION))
        .unwrap_or_default();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_CALLBACK,
            hIcon: icon,
            ..Default::default()
        };
        let tip = wide("OopsLauncher");
        for (slot, unit) in nid.szTip.iter_mut().zip(tip.iter()) {
            *slot = *unit;
        }
        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
            eprintln!("[tray] Shell_NotifyIconW(NIM_ADD) failed");
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, hwnd, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        TRAY_HWND.store(0, Ordering::Release);
        let _ = hinstance;
    }
}
