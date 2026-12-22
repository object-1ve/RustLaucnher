//! Single-instance guard: a named auto-reset Win32 event. A second launch
//! signals the event and exits immediately; the primary instance listens in a
//! background thread and asks the tray/hotkey poll loop to show its window.

const EVENT_NAME: &str = "Local\\OopsLauncherShowRequest";

/// Returns true when this process is the primary instance (continue startup),
/// false when an existing instance was signaled and this process should exit.
pub fn acquire_or_signal() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::sync::atomic::{AtomicIsize, Ordering};
        use std::thread;

        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::System::Threading::{
            CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
        };
        use windows::core::PCWSTR;

        unsafe extern "system" {
            fn GetLastError() -> u32;
        }

        let name: Vec<u16> = EVENT_NAME
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        const ERROR_ALREADY_EXISTS: u32 = 183;

        unsafe {
            let event = CreateEventW(None, false, false, PCWSTR(name.as_ptr()));
            let Ok(event) = event else {
                eprintln!("[single-instance] CreateEventW failed; continuing without guard");
                return true;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(event);
                if let Ok(existing) =
                    OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr()))
                {
                    let _ = SetEvent(existing);
                    let _ = CloseHandle(existing);
                }
                return false;
            }

            // Keep the event handle alive in a waiting thread. HANDLE is an
            // isize wrapper; move it as an integer so the closure is Send.
            static EVENT_RAW: AtomicIsize = AtomicIsize::new(0);
            EVENT_RAW.store(event.0, Ordering::Release);
            let spawned = thread::Builder::new()
                .name("oopslauncher-single-instance".to_string())
                .spawn(move || loop {
                    let handle = HANDLE(EVENT_RAW.load(Ordering::Acquire));
                    let wait = WaitForSingleObject(handle, INFINITE);
                    if wait.0 == 0 {
                        crate::tray::request_show();
                    } else {
                        break;
                    }
                });
            if let Err(err) = spawned {
                eprintln!("[single-instance] watcher thread failed: {err}");
            }
            true
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}
