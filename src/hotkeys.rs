//! Global hotkeys via a dedicated Win32 message-loop thread.
//!
//! `RegisterHotKey(NULL, ...)` binds hotkeys to the calling thread's message
//! queue, so registrations live on a small background thread and bump atomic
//! counters. The GPUI view polls those counters and performs UI work (clipboard,
//! show/hide) on the main thread.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};

use crate::model::ShortcutsSettings;

pub const SHOW_HIDE: usize = 0;
pub const COPY_TIME: usize = 1;
pub const TEST_NOTIFICATION: usize = 2;

static COUNTERS: [AtomicU64; 3] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

static SENDER: LazyLock<Sender<EngineMessage>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel::<EngineMessage>();
    std::thread::Builder::new()
        .name("oopslauncher-hotkeys".to_string())
        .spawn(move || engine_thread(rx))
        .expect("spawn hotkey thread");
    tx
});

enum EngineMessage {
    Reconfigure {
        shortcuts: ShortcutsSettings,
        reply: SyncSender<Vec<(usize, Result<(), String>)>>,
    },
}

pub fn take_counts() -> [u64; 3] {
    [
        COUNTERS[SHOW_HIDE].load(Ordering::Relaxed),
        COUNTERS[COPY_TIME].load(Ordering::Relaxed),
        COUNTERS[TEST_NOTIFICATION].load(Ordering::Relaxed),
    ]
}

fn bump(action: usize) {
    if let Some(counter) = COUNTERS.get(action) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

/// Parse strings like `Alt+Shift+Q`, `Ctrl+Alt+N`, `Alt+T` into
/// `(modifier_bits, virtual_key)`.
pub fn parse_chord(chord: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = chord
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("快捷键为空".to_string());
    }
    let mut modifiers = 0u32;
    for part in &parts[..parts.len() - 1] {
        match part.to_lowercase().as_str() {
            "alt" => modifiers |= 0x0001,     // MOD_ALT
            "ctrl" | "control" => modifiers |= 0x0002, // MOD_CONTROL
            "shift" => modifiers |= 0x0004,   // MOD_SHIFT
            "win" | "super" | "meta" => modifiers |= 0x0008, // MOD_WIN
            other => return Err(format!("未知修饰键: {other}")),
        }
    }
    let key = parts[parts.len() - 1].to_uppercase();
    let vk = match key.as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "BACKSPACE" => 0x08,
        "DELETE" | "DEL" => 0x2E,
        "INSERT" | "INS" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        k if k.len() == 1 => {
            let ch = k.chars().next().unwrap();
            if ch.is_ascii_alphanumeric() {
                ch as u32
            } else {
                return Err(format!("不支持的按键: {key}"));
            }
        }
        k if k.starts_with('F') => {
            let n: u32 = k[1..].parse().map_err(|_| format!("不支持的按键: {key}"))?;
            if (1..=24).contains(&n) {
                0x70 + (n - 1)
            } else {
                return Err(format!("不支持的按键: {key}"));
            }
        }
        _ => return Err(format!("不支持的按键: {key}")),
    };
    Ok((modifiers, vk))
}

/// Apply a new shortcut configuration. Returns per-action registration results.
pub fn reconfigure(shortcuts: &ShortcutsSettings) -> Vec<(usize, Result<(), String>)> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if SENDER
        .send(EngineMessage::Reconfigure {
            shortcuts: shortcuts.clone(),
            reply: reply_tx,
        })
        .is_err()
    {
        return vec![
            (SHOW_HIDE, Err("快捷键线程不可用".to_string())),
            (COPY_TIME, Err("快捷键线程不可用".to_string())),
            (TEST_NOTIFICATION, Err("快捷键线程不可用".to_string())),
        ];
    }
    reply_rx.recv().unwrap_or_else(|_| {
        vec![
            (SHOW_HIDE, Err("快捷键线程未响应".to_string())),
            (COPY_TIME, Err("快捷键线程未响应".to_string())),
            (TEST_NOTIFICATION, Err("快捷键线程未响应".to_string())),
        ]
    })
}

#[cfg(target_os = "windows")]
fn engine_thread(receiver: mpsc::Receiver<EngineMessage>) {
    use std::time::Duration;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};

    // Force creation of this thread's message queue.
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, HWND(0), 0, 0, PM_REMOVE);
    }

    let apply = |shortcuts: &ShortcutsSettings| -> Vec<(usize, Result<(), String>)> {
        let chords = [
            (SHOW_HIDE, shortcuts.show_hide.as_str()),
            (COPY_TIME, shortcuts.copy_time.as_str()),
            (TEST_NOTIFICATION, shortcuts.test_notification.as_str()),
        ];
        unsafe {
            for action in 0..3usize {
                let _ = UnregisterHotKey(HWND(0), (action + 1) as i32);
            }
        }
        chords
            .into_iter()
            .map(|(action, chord)| {
                if chord.trim().is_empty() {
                    return (action, Ok(()));
                }
                match parse_chord(chord) {
                    Ok((modifiers, vk)) => unsafe {
                        let result = RegisterHotKey(
                            HWND(0),
                            (action + 1) as i32,
                            windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS(
                                modifiers | 0x4000, // MOD_NOREPEAT
                            ),
                            vk,
                        );
                        match result {
                            Ok(()) => (action, Ok(())),
                            Err(_) => (
                                action,
                                Err(format!("{chord} 已被其他程序占用，请换一个预设")),
                            ),
                        }
                    },
                    Err(e) => (action, Err(e)),
                }
            })
            .collect()
    };

    let mut msg = MSG::default();
    loop {
        match receiver.recv_timeout(Duration::from_millis(30)) {
            Ok(EngineMessage::Reconfigure { shortcuts, reply }) => {
                let _ = reply.send(apply(&shortcuts));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        unsafe {
            while PeekMessageW(&mut msg, HWND(0), 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_HOTKEY {
                    let id = msg.wParam.0 as usize;
                    if (1..=3).contains(&id) {
                        bump(id - 1);
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn engine_thread(receiver: mpsc::Receiver<EngineMessage>) {
    while let Ok(EngineMessage::Reconfigure { reply, .. }) = receiver.recv() {
        let _ = reply.send(vec![(SHOW_HIDE, Err("仅 Windows 支持全局快捷键".to_string()))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_chords() {
        assert_eq!(parse_chord("Alt+T").unwrap(), (0x0001, b'T' as u32));
        assert_eq!(
            parse_chord("Alt+Shift+Q").unwrap(),
            (0x0001 | 0x0004, b'Q' as u32)
        );
        assert_eq!(
            parse_chord("Ctrl+Alt+N").unwrap(),
            (0x0002 | 0x0001, b'N' as u32)
        );
        assert_eq!(parse_chord("Ctrl+Shift+F12").unwrap(), (0x0002 | 0x0004, 0x7B));
    }

    #[test]
    fn rejects_unknown_keys_and_modifiers() {
        assert!(parse_chord("").is_err());
        assert!(parse_chord("Hyper+Q").is_err());
        assert!(parse_chord("Alt+").is_err());
        assert!(parse_chord("Alt+NotAKey").is_err());
        assert!(parse_chord("Alt+F25").is_err());
    }
}
