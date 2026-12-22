//! Root keyboard shortcuts and the global-hotkey poll loop.

use std::time::Duration;

use gpui::{ClipboardItem, Context, Focusable, KeyDownEvent, Window};

use super::{FILE_EXPLORER, OopsLauncher, SettingsTab};
use crate::model::ALL_FILES;
use crate::platform;

impl OopsLauncher {
    pub(super) fn spawn_hotkey_poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(110))
                    .await;
                let counts = crate::hotkeys::take_counts();
                let show_from_tray = crate::tray::take_show_request();
                let exit_from_tray = crate::tray::take_exit_request();
                let updated = this.update(cx, |this, cx| {
                    if exit_from_tray {
                        this.quit_app(cx);
                        return;
                    }
                    if show_from_tray {
                        platform::show_and_focus_hwnd(this.hwnd);
                    }
                    let previous = this.hotkey_seen;
                    let counts_changed = counts != previous;
                    let mut notify = show_from_tray;
                    if counts_changed {
                        this.hotkey_seen = counts;
                        let fired = |index: usize| counts[index] > previous[index];
                        if fired(crate::hotkeys::SHOW_HIDE) {
                            if platform::is_hwnd_visible(this.hwnd) {
                                platform::hide_hwnd(this.hwnd);
                            } else {
                                platform::show_and_focus_hwnd(this.hwnd);
                            }
                            notify = true;
                        }
                        if fired(crate::hotkeys::COPY_TIME) {
                            let text = chrono::Local::now()
                                .format("%Y-%m-%d_%H-%M-%S")
                                .to_string();
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                            this.toast_success(format!("时间已复制: {text}"), cx);
                            notify = true;
                        }
                        if fired(crate::hotkeys::TEST_NOTIFICATION) {
                            this.toast_info(
                                format!(
                                    "OopsLauncher 通知测试 · {}",
                                    chrono::Local::now().format("%H:%M:%S")
                                ),
                                cx,
                            );
                            notify = true;
                        }
                    }
                    if notify {
                        cx.notify();
                    }
                });
                if updated.is_err() || exit_from_tray {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn move_search_selection(
        &mut self,
        delta: i32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.search_input.read(cx).content().to_string();
        let len = self.search_results(&query).len().min(15);
        if len == 0 {
            self.search_selected = 0;
            return;
        }
        let current = self.search_selected.min(len - 1) as i32;
        let next = (current + delta).clamp(0, len as i32 - 1) as usize;
        if next != self.search_selected {
            self.search_selected = next;
            cx.notify();
        }
    }

    pub(super) fn open_selected_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.search_input.read(cx).content().to_string();
        let hits = self.search_results(&query);
        let limit = hits.len().min(15);
        if limit == 0 {
            return;
        }
        let index = self.search_selected.min(limit - 1);
        let file_id = hits[index].file.id.clone();
        self.close_search(window, cx);
        self.open_library_file(&file_id, cx);
    }

    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let plain = !modifiers.control && !modifiers.alt && !modifiers.shift && !modifiers.platform;

        // Open context menu: Escape closes it; any other key dismisses it and
        // continues to normal handling.
        if self.context_menu.is_some() {
            if key == "escape" {
                self.close_context_menu(cx);
                cx.stop_propagation();
                return;
            }
            self.context_menu = None;
        }

        if key == "escape" {
            if self.modal.is_some() {
                self.close_modal(window, cx);
                cx.stop_propagation();
                return;
            }
            if self.settings_open {
                self.close_settings(window, cx);
                cx.stop_propagation();
                return;
            }
            if self.search_open {
                self.close_search(window, cx);
                cx.stop_propagation();
                return;
            }
            if self.explorer_renaming.is_some() {
                self.cancel_explorer_rename(window, cx);
                cx.stop_propagation();
                return;
            }
        }

        if self.search_open {
            match key {
                "down" => {
                    self.move_search_selection(1, window, cx);
                    cx.stop_propagation();
                    return;
                }
                "up" => {
                    self.move_search_selection(-1, window, cx);
                    cx.stop_propagation();
                    return;
                }
                "enter" => {
                    self.open_selected_search(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        if self.modal.is_some() {
            if key == "enter" {
                self.confirm_modal(window, cx);
                cx.stop_propagation();
            }
            return;
        }

        // Global: Tab toggles search, Ctrl+F focuses search.
        if (plain && key == "tab") || (modifiers.control && !modifiers.alt && key == "f") {
            if !self.settings_open && self.explorer_renaming.is_none() {
                self.open_search(window, cx);
                cx.stop_propagation();
            }
            return;
        }

        if !self.settings_open && self.state.current_category == FILE_EXPLORER {
            let typing = self.address_input.focus_handle(cx).is_focused(window)
                || self.rename_input.focus_handle(cx).is_focused(window);
            if typing {
                return;
            }
            let selected = self.explorer_selected.clone();
            if key == "f2" && plain {
                if let Some(path) = selected {
                    self.start_explorer_rename(&path, window, cx);
                    cx.stop_propagation();
                }
                return;
            }
            if key == "delete" && plain {
                if let Some(path) = selected {
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    self.open_delete_explorer_confirm(path, name, cx);
                    cx.stop_propagation();
                }
                return;
            }
            if key == "enter" && plain {
                if selected.is_some() {
                    self.explorer_open_selected(cx);
                    cx.stop_propagation();
                }
                return;
            }
            if key == "left" && modifiers.alt {
                self.explorer_go_back(cx);
                cx.stop_propagation();
                return;
            }
            if key == "right" && modifiers.alt {
                self.explorer_go_forward(cx);
                cx.stop_propagation();
                return;
            }
            if key == "up" && modifiers.alt {
                self.explorer_go_up(cx);
                cx.stop_propagation();
                return;
            }
            if key == "backspace" && modifiers.alt {
                self.explorer_go_up(cx);
                cx.stop_propagation();
                return;
            }
            if modifiers.control && !modifiers.alt {
                match key {
                    "c" => {
                        if let Some(path) = selected {
                            self.explorer_copy(path, false, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    "x" => {
                        if let Some(path) = selected {
                            self.explorer_copy(path, true, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    "v" => {
                        self.explorer_paste(cx);
                        cx.stop_propagation();
                        return;
                    }
                    "r" => {
                        self.navigate_explorer_current(cx);
                        cx.stop_propagation();
                        return;
                    }
                    _ => {}
                }
            }
        }

        // Library convenience: plain Enter opens the first pinned/visible item?
        // Keep explicit clicks to avoid accidental launches.
        let _ = (ALL_FILES, SettingsTab::General);
    }
}
