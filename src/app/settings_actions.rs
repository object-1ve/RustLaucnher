//! Settings mutations, hotkey registration, window close/exit behavior.

use gpui::{Context, Window, prelude::*};

use super::{OopsLauncher, SettingsTab, ToastKind};
use crate::platform;

impl OopsLauncher {
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.search_open = false;
        self.modal = None;
        self.settings_open = true;
        self.settings_tab = SettingsTab::General;
        self.spawn_autostart_state_probe(cx);
        cx.notify();
    }

    pub(super) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
            self.save_settings(cx);
            self.focus_root(window, cx);
        }
    }

    pub(super) fn set_theme_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let theme = if name == "dark" { "dark" } else { "light" };
        if self.settings.appearance.theme != theme {
            self.settings.appearance.theme = theme.to_string();
            self.refresh_theme_inputs(cx);
            self.save_settings(cx);
            cx.notify();
        }
    }

    pub(super) fn set_accent(&mut self, hex: &str, cx: &mut Context<Self>) {
        if self.settings.appearance.css.primary_color != hex {
            self.settings.appearance.css.primary_color = hex.to_string();
            self.refresh_theme_inputs(cx);
            self.save_settings(cx);
            cx.notify();
        }
    }

    pub(super) fn set_icon_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let size = size.clamp(32.0, 128.0);
        if (self.settings.appearance.icon_size - size).abs() > 0.01 {
            self.settings.appearance.icon_size = size;
            self.save_settings(cx);
            cx.notify();
        }
    }

    pub(super) fn adjust_css_metric(&mut self, key: &'static str, delta: f32, cx: &mut Context<Self>) {
        use crate::model::{parse_css_number, parse_css_px};
        let css = &mut self.settings.appearance.css;
        match key {
            "border_radius" => {
                let next = (parse_css_px(&css.border_radius, 4.0) + delta).clamp(0.0, 12.0);
                css.border_radius = format!("{next:.0}px");
            }
            "item_margin" => {
                let next = (parse_css_px(&css.item_margin, 4.0) + delta).clamp(0.0, 16.0);
                css.item_margin = format!("{next:.0}px");
            }
            "item_padding" => {
                let next = (parse_css_px(&css.item_padding, 8.0) + delta).clamp(0.0, 16.0);
                css.item_padding = format!("{next:.0}px");
            }
            "font_size" => {
                let next = (parse_css_px(&css.font_size, 13.0) + delta).clamp(10.0, 18.0);
                css.font_size = format!("{next:.0}px");
            }
            "line_height" => {
                let next = (parse_css_number(&css.line_height, 1.4) + delta).clamp(1.0, 2.0);
                css.line_height = format!("{next:.1}");
            }
            _ => return,
        }
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = width.clamp(120.0, 260.0);
        if (self.settings.appearance.sidebar_width - width).abs() > 0.01 {
            self.settings.appearance.sidebar_width = width;
            self.save_settings(cx);
            cx.notify();
        }
    }

    pub(super) fn set_item_layout(&mut self, layout: &str, cx: &mut Context<Self>) {
        let layout = if layout == "list" { "list" } else { "tile" };
        if self.settings.appearance.item_layout != layout {
            self.settings.appearance.item_layout = layout.to_string();
            self.save_settings(cx);
            cx.notify();
        }
    }

    pub(super) fn toggle_show_file_name(&mut self, cx: &mut Context<Self>) {
        self.settings.appearance.show_file_name = !self.settings.appearance.show_file_name;
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn toggle_show_open_count(&mut self, cx: &mut Context<Self>) {
        self.settings.appearance.show_open_count = !self.settings.appearance.show_open_count;
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn adjust_recent_count(&mut self, delta: i64, cx: &mut Context<Self>) {
        self.settings.general.recent_count =
            (self.settings.general.recent_count + delta).clamp(0, 50);
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn autostart_args(&self) -> Vec<String> {
        if self.settings.general.auto_start_minimized {
            vec!["--minimized".to_string()]
        } else {
            Vec::new()
        }
    }

    pub(super) fn toggle_auto_start(&mut self, cx: &mut Context<Self>) {
        let desired = !self.settings.general.auto_start;
        self.settings.general.auto_start = desired;
        self.save_settings(cx);
        let args = self.autostart_args();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    if desired {
                        platform::autostart_enable(&args)
                    } else {
                        platform::autostart_disable()
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.autostart_task_present = desired;
                        this.toast_success(
                            if desired {
                                "已开启开机自启动"
                            } else {
                                "已关闭开机自启动"
                            },
                            cx,
                        );
                    }
                    Err(err) => {
                        this.settings.general.auto_start = !desired;
                        this.save_settings(cx);
                        this.toast_error(format!("自启动设置失败: {err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn toggle_auto_start_minimized(&mut self, cx: &mut Context<Self>) {
        if !self.settings.general.auto_start {
            return;
        }
        self.settings.general.auto_start_minimized = !self.settings.general.auto_start_minimized;
        self.save_settings(cx);
        let args = self.autostart_args();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::autostart_enable(&args) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.toast_error(format!("更新开机启动参数失败: {err}"), cx);
                } else {
                    this.toast_success("开机启动方式已更新", cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn toggle_minimize_to_tray(&mut self, cx: &mut Context<Self>) {
        self.settings.general.minimize_to_tray = !self.settings.general.minimize_to_tray;
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn toggle_hide_after_launch(&mut self, cx: &mut Context<Self>) {
        self.settings.general.hide_after_launch = !self.settings.general.hide_after_launch;
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn toggle_hide_taskbar(&mut self, cx: &mut Context<Self>) {
        let desired = !self.settings.general.hide_taskbar;
        match platform::set_skip_taskbar(self.hwnd, desired) {
            Ok(()) => {
                self.settings.general.hide_taskbar = desired;
                self.save_settings(cx);
                self.toast_success(
                    if desired {
                        "已隐藏任务栏图标"
                    } else {
                        "已恢复任务栏图标"
                    },
                    cx,
                );
            }
            Err(err) => self.toast_error(format!("切换任务栏图标失败: {err}"), cx),
        }
        cx.notify();
    }

    pub(super) fn set_transparency(&mut self, value: f64, cx: &mut Context<Self>) {
        let value = value.clamp(0.5, 1.0);
        self.settings.appearance.transparency = value;
        platform::set_window_opacity(self.hwnd, value);
        self.save_settings(cx);
        cx.notify();
    }

    pub(super) fn apply_hotkeys(&mut self, cx: &mut Context<Self>) {
        let results = crate::hotkeys::reconfigure(&self.settings.shortcuts);
        let mut errors = Vec::new();
        for (action, result) in results {
            if let Err(err) = result {
                let name = match action {
                    crate::hotkeys::SHOW_HIDE => "显示/隐藏",
                    crate::hotkeys::COPY_TIME => "复制时间",
                    _ => "测试通知",
                };
                let _ = crate::tray::notify(
                    "快捷键冲突",
                    &format!("{name}快捷键注册失败：{err}"),
                );
                errors.push(err);
            }
        }
        self.hotkey_errors = errors.clone();
        if let Some(first) = errors.first() {
            self.show_toast(format!("快捷键: {first}"), ToastKind::Warning, cx);
        }
        cx.notify();
    }

    pub(super) fn trigger_copy_time(&mut self, cx: &mut Context<Self>) {
        let text = chrono::Local::now()
            .format("%Y-%m-%d_%H-%M-%S")
            .to_string();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
        let _ = crate::tray::notify("时间已复制", &text);
        self.toast_success(format!("时间已复制: {text}"), cx);
    }

    pub(super) fn trigger_test_notification(&mut self, cx: &mut Context<Self>) {
        let now = chrono::Local::now();
        let _ = crate::tray::notify(
            "OopsLauncher 通知测试",
            &format!("触发时间：{}", now.format("%Y-%m-%d %H:%M:%S")),
        );
        self.toast_info(
            format!("OopsLauncher 通知测试 · {}", now.format("%H:%M:%S")),
            cx,
        );
    }

    pub(super) fn set_shortcut_preset(
        &mut self,
        action: usize,
        chord: &str,
        cx: &mut Context<Self>,
    ) {
        let target = match action {
            0 => &mut self.settings.shortcuts.show_hide,
            1 => &mut self.settings.shortcuts.copy_time,
            _ => &mut self.settings.shortcuts.test_notification,
        };
        if target == chord {
            return;
        }
        *target = chord.to_string();
        self.save_settings(cx);
        self.apply_hotkeys(cx);
    }

    pub(super) fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.force_exit = true;
        self.persist_all();
        cx.quit();
    }

    pub(super) fn request_close(&mut self, cx: &mut Context<Self>) {
        self.persist_all();
        if self.settings.general.minimize_to_tray {
            platform::hide_hwnd(self.hwnd);
        } else {
            self.force_exit = true;
            cx.quit();
        }
    }

    /// Called from `Window::on_window_should_close`. Returning false keeps the
    /// process alive while hidden in the background (same as the Tauri app).
    pub fn on_window_should_close(&mut self, cx: &mut Context<Self>) -> bool {
        self.persist_all();
        if self.settings.general.minimize_to_tray && !self.force_exit {
            platform::hide_hwnd(self.hwnd);
            false
        } else {
            cx.quit();
            false
        }
    }
}
