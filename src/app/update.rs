//! In-app software update: startup auto-check, Settings → 更新 tab state,
//! download progress / cancel and quit-to-apply.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{App, ClickEvent, Context, Div, FontWeight, Stateful, Window, div, prelude::*, px, relative, rgb};

use super::OopsLauncher;
use super::settings::card;
use crate::theme::Theme;
use crate::updater::{self, UpdateInfo};

#[derive(Clone, Debug, Default)]
pub(crate) enum UpdateStage {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading {
        version: String,
        downloaded: u64,
        total: u64,
    },
    Ready {
        version: String,
    },
    Failed(String),
}

fn action_button(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    primary: bool,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex_none()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD);
    if !enabled {
        return button
            .bg(rgb(theme.card))
            .border_1()
            .border_color(rgb(theme.border))
            .text_color(rgb(theme.text_dim))
            .opacity(0.6)
            .child(label.into());
    }
    if primary {
        button = button
            .bg(rgb(theme.accent))
            .text_color(rgb(theme.on_accent))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.accent_hover)));
    } else {
        button = button
            .border_1()
            .border_color(rgb(theme.border))
            .bg(rgb(theme.card))
            .text_color(rgb(theme.text_muted))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)));
    }
    button.on_click(on_click).child(label.into())
}

fn muted_line(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(19.))
        .text_color(rgb(0x8A919D))
        .child(text.into())
}

impl OopsLauncher {
    pub(super) fn update_available(&self) -> bool {
        matches!(self.update_stage, UpdateStage::Available(_))
    }

    /// Check the release manifest. `manual = false` is the silent startup
    /// check (failures stay hidden); manual checks always report a result.
    pub(super) fn start_update_check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update_stage,
            UpdateStage::Checking | UpdateStage::Downloading { .. } | UpdateStage::Ready { .. }
        ) {
            return;
        }
        self.update_generation = self.update_generation.wrapping_add(1);
        let generation = self.update_generation;
        self.update_stage = UpdateStage::Checking;
        if manual {
            self.update_apply_error = None;
        }
        cx.notify();

        let url = updater::manifest_url();
        let current = env!("CARGO_PKG_VERSION").to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { updater::check_from_url(&url, &current) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.update_generation != generation {
                    return;
                }
                this.update_stage = match result {
                    Ok(Some(info)) => UpdateStage::Available(info),
                    Ok(None) => UpdateStage::UpToDate,
                    Err(err) => {
                        if manual {
                            UpdateStage::Failed(err)
                        } else {
                            UpdateStage::Idle
                        }
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Download the available update, verify its SHA-256 and start the MSI
    /// install helper. Progress is polled from an atomic counter while a worker
    /// thread streams the file.
    pub(super) fn start_update_download(&mut self, cx: &mut Context<Self>) {
        let UpdateStage::Available(info) = &self.update_stage else {
            return;
        };
        let info = info.clone();
        let Some(dir) = updater::update_dir() else {
            self.update_stage = UpdateStage::Failed("无法确定更新目录".to_string());
            cx.notify();
            return;
        };
        let _ = updater::take_apply_error();
        self.update_apply_error = None;
        self.update_generation = self.update_generation.wrapping_add(1);
        let generation = self.update_generation;
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_cancel = Some(cancel.clone());
        let downloaded = Arc::new(AtomicU64::new(0));
        let total = info.asset.size.unwrap_or(0);
        self.update_stage = UpdateStage::Downloading {
            version: info.version.clone(),
            downloaded: 0,
            total,
        };
        cx.notify();

        let worker_downloaded = downloaded.clone();
        let worker_cancel = cancel.clone();
        let slot: Arc<Mutex<Option<Result<PathBuf, String>>>> = Arc::new(Mutex::new(None));
        let worker_slot = slot.clone();
        let worker_info = info.clone();
        std::thread::spawn(move || {
            let result =
                updater::download_update(&worker_info, &dir, &worker_cancel, |bytes| {
                    worker_downloaded.store(bytes, Ordering::SeqCst);
                });
            if let Ok(mut guard) = worker_slot.lock() {
                *guard = Some(result);
            }
        });

        let version = info.version.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let result = slot.lock().ok().and_then(|mut guard| guard.take());
                let progressed = downloaded.load(Ordering::SeqCst);
                let outcome = this.update(cx, |this, cx| {
                    if this.update_generation != generation {
                        return Some(false);
                    }
                    match result {
                        Some(Ok(path)) => {
                            this.update_cancel = None;
                            match updater::spawn_apply(&path) {
                                Ok(()) => {
                                    this.update_stage = UpdateStage::Ready {
                                        version: version.clone(),
                                    };
                                    cx.notify();
                                    this.quit_app(cx);
                                    Some(true)
                                }
                                Err(err) => {
                                    this.update_stage = UpdateStage::Failed(err);
                                    cx.notify();
                                    Some(false)
                                }
                            }
                        }
                        Some(Err(err)) => {
                            this.update_cancel = None;
                            this.update_stage = if err == updater::CANCELLED {
                                UpdateStage::Idle
                            } else {
                                UpdateStage::Failed(err)
                            };
                            cx.notify();
                            Some(false)
                        }
                        None => {
                            if let UpdateStage::Downloading { downloaded, .. } =
                                &mut this.update_stage
                            {
                                *downloaded = progressed;
                            }
                            cx.notify();
                            None
                        }
                    }
                });
                match outcome {
                    Ok(Some(true)) | Ok(Some(false)) | Err(_) => break,
                    Ok(None) => continue,
                }
            }
        })
        .detach();
    }

    /// Cancel an in-flight download; the worker stops at the next chunk and
    /// removes its partial file. Results from the cancelled worker are ignored.
    pub(super) fn cancel_update_download(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.update_cancel.take() {
            cancel.store(true, Ordering::SeqCst);
        }
        self.update_generation = self.update_generation.wrapping_add(1);
        self.update_stage = UpdateStage::Idle;
        cx.notify();
    }

    fn render_update_stage(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let current = env!("CARGO_PKG_VERSION");
        match &self.update_stage {
            UpdateStage::Idle => muted_line("尚未检查更新。启动时会自动检查，也可以点击「检查更新」。"),
            UpdateStage::Checking => muted_line("正在检查更新…"),
            UpdateStage::UpToDate => div()
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(rgb(theme.success))
                .child(format!("已是最新版本（v{current}）。")),
            UpdateStage::Failed(message) => div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.danger))
                        .child("更新失败"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(19.))
                        .text_color(rgb(theme.danger))
                        .child(message.clone()),
                ),
            UpdateStage::Available(info) => {
                let notes = info.notes.trim();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(theme.accent))
                    .bg(rgb(theme.bg))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_bright))
                                            .child(format!("发现新版本 v{}", info.version)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(rgb(theme.text_dim))
                                            .child(match &info.pub_date {
                                                Some(date) => format!(
                                                    "当前 v{current} · 发布时间 {}",
                                                    date.get(0..10).unwrap_or(date)
                                                ),
                                                None => format!("当前 v{current}"),
                                            }),
                                    ),
                            )
                            .child(action_button(
                                "update-install-button",
                                "立即更新",
                                true,
                                true,
                                theme,
                                cx.listener(|this, _, _, cx| this.start_update_download(cx)),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_muted))
                                    .child("更新说明"),
                            )
                            .child(
                                div()
                                    .id("update-notes")
                                    .max_h(px(170.))
                                    .overflow_y_scroll()
                                    .rounded(px(6.))
                                    .bg(rgb(theme.card))
                                    .px(px(10.))
                                    .py(px(8.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .when(notes.is_empty(), |element| {
                                        element.child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.text_dim))
                                                .child("该版本没有提供更新说明。"),
                                        )
                                    })
                                    .children(notes.lines().map(|line| {
                                        if line.trim().is_empty() {
                                            div().h(px(4.))
                                        } else {
                                            div()
                                                .text_size(px(12.))
                                                .line_height(px(19.))
                                                .text_color(rgb(theme.text))
                                                .child(line.to_string())
                                        }
                                    })),
                            ),
                    )
            }
            UpdateStage::Downloading {
                version,
                downloaded,
                total,
            } => {
                let fraction = if *total > 0 {
                    (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let percent = (fraction * 100.0).round() as u32;
                let status = if *total > 0 {
                    format!("正在下载 v{version}… {percent}%")
                } else {
                    format!(
                        "正在下载 v{version}… {:.1} MB",
                        *downloaded as f64 / (1024.0 * 1024.0)
                    )
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.bg))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_bright))
                                    .child(status),
                            )
                            .child(action_button(
                                "update-cancel-button",
                                "中断更新",
                                false,
                                true,
                                theme,
                                cx.listener(|this, _, _, cx| this.cancel_update_download(cx)),
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(8.))
                            .rounded_full()
                            .bg(rgb(theme.hover))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction))
                                    .rounded_full()
                                    .bg(rgb(theme.accent)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme.text_dim))
                            .child("下载完成后会自动校验 SHA-256，退出应用并安装新版本。"),
                    )
            }
            UpdateStage::Ready { version } => div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.success))
                        .child(format!("v{version} 已下载并校验通过")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme.text_muted))
                        .child("正在退出应用并安装新版本…"),
                ),
        }
    }

    /// Settings → 更新 tab content.
    pub(super) fn render_settings_update_tab(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let busy = matches!(
            self.update_stage,
            UpdateStage::Checking | UpdateStage::Downloading { .. } | UpdateStage::Ready { .. }
        );
        let check_label = if matches!(self.update_stage, UpdateStage::Checking) {
            "检查中…"
        } else {
            "检查更新"
        };
        let version = env!("CARGO_PKG_VERSION");
        let repo_url = format!("https://github.com/{}/releases", updater::RELEASE_REPO);

        let header = div()
            .py(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_bright))
                            .child(format!("OopsLauncher v{version}")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme.text_dim))
                            .child("从 GitHub Releases 检查并安装新版本"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(action_button(
                        "update-open-releases",
                        "发布页",
                        false,
                        true,
                        theme,
                        cx.listener(move |this, _, _, cx| {
                            cx.open_url(&repo_url);
                            this.toast_info("已在浏览器打开 Releases 页面", cx);
                        }),
                    ))
                    .child(action_button(
                        "update-check-button",
                        check_label,
                        true,
                        !busy,
                        theme,
                        cx.listener(|this, _, _, cx| this.start_update_check(true, cx)),
                    )),
            );

        let mut content = div()
            .flex()
            .flex_col()
            .child(card(
                theme,
                "软件更新",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(header)
                    .child(self.render_update_stage(theme, cx)),
            ))
            .child(card(
                theme,
                "更新机制",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .line_height(px(19.))
                    .text_color(rgb(theme.text_muted))
                    .child("• 启动时后台检查 latest.json；发现新版本会在标题栏设置按钮与「更新」页显示提示。")
                    .child("• 下载 MSI 安装包时校验文件大小和 SHA-256，可随时中断；更新包来自本仓库的 GitHub Release。")
                    .child("• 安装时启动临时更新助手，等待旧进程退出后静默安装到当前用户目录并自动重启。"),
            ));

        if let Some(error) = &self.update_apply_error {
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(12.))
                    .mb(px(12.))
                    .rounded(px(8.))
                    .bg(rgb(theme.danger_soft))
                    .border_1()
                    .border_color(rgb(theme.danger))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.danger))
                            .child("上次更新安装失败"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(17.))
                            .text_color(rgb(theme.text_muted))
                            .child(error.clone()),
                    ),
            );
        }
        content
    }
}
