//! Search overlay and toast notification rendering.

use gpui::{
    Context, Div, FontWeight, KeyDownEvent, MouseButton, SharedString, Window, div, prelude::*,
    px, rgb, rgba,
};

use super::{ContextTarget, OopsLauncher, ToastKind};

impl OopsLauncher {
    pub(super) fn render_toast(&self) -> Option<Div> {
        let toast = self.toast.as_ref()?;
        let theme = self.theme();
        let (dot, label) = match toast.kind {
            ToastKind::Info => (theme.accent, ""),
            ToastKind::Success => (theme.success, "✓ "),
            ToastKind::Warning => (theme.warning, "! "),
            ToastKind::Error => (theme.danger, "✕ "),
        };
        Some(
            div()
                .absolute()
                .bottom(px(34.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .occlude()
                        .h(px(36.))
                        .max_w(px(640.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(px(9.))
                        .bg(rgb(theme.popup))
                        .border_1()
                        .border_color(rgb(theme.border))
                        .text_size(px(12.))
                        .text_color(rgb(theme.text))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(dot)))
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .child(format!("{label}{}", toast.message)),
                        ),
                ),
        )
    }

    fn kbd_chip(label: &'static str, theme: crate::theme::Theme) -> Div {
        div()
            .flex_none()
            .px(px(5.))
            .py(px(1.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme.border))
            .bg(rgb(theme.hover))
            .text_size(px(10.))
            .text_color(rgb(theme.text_muted))
            .child(label)
    }

    pub(super) fn render_search_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.search_open {
            return None;
        }
        let theme = self.theme();
        let query = self.search_input.read(cx).content().to_string();
        self.last_search_query = query.clone();
        let hits = self.search_results(&query);
        let total = hits.len();
        let shown: Vec<_> = hits.into_iter().take(15).collect();
        if self.search_selected >= shown.len() && !shown.is_empty() {
            self.search_selected = shown.len() - 1;
        }

        let mut rows = div().flex().flex_col().gap(px(1.)).px(px(6.)).py(px(5.));
        if let Some(header) = if query.trim().is_empty() {
            Some(if total == 0 {
                "最近打开".to_string()
            } else {
                format!("最近打开 · 显示 {} 条", shown.len())
            })
        } else if total > 0 {
            Some(if total > 15 {
                format!("搜索结果 · 共 {total} 条，显示前 15 条")
            } else {
                format!("搜索结果 · {total} 条")
            })
        } else {
            None
        } {
            rows = rows.child(
                div()
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text_dim))
                    .child(header),
            );
        }

        if shown.is_empty() {
            let message = if query.trim().is_empty() {
                "暂无最近打开的文件，输入关键字搜索所有分类"
            } else {
                "未找到相关文件"
            };
            rows = rows.child(
                div()
                    .py(px(36.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(30.)).child("🔍"))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme.text_muted))
                            .child(message),
                    ),
            );
        } else {
            for (index, hit) in shown.into_iter().enumerate() {
                let active = index == self.search_selected;
                let file_id_click = hit.file.id.clone();
                let file_id_ctx = hit.file.id.clone();
                let icon = self.file_icon_for(&hit.file, 28.);
                let mut row = div()
                    .id(SharedString::from(format!("search-hit-{}", hit.file.id)))
                    .h(px(48.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_search(window, cx);
                        this.open_library_file(&file_id_click, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                            this.open_context_menu(
                                event.position,
                                ContextTarget::SearchResult {
                                    file_id: file_id_ctx.clone(),
                                },
                                cx,
                            );
                            cx.stop_propagation();
                        }),
                    );
                if active {
                    row = row.bg(rgb(theme.active));
                }
                row = row
                    .child(icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if hit.file.exists {
                                        rgb(theme.text)
                                    } else {
                                        rgb(theme.danger)
                                    })
                                    .truncate()
                                    .child(hit.file.title().to_string()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_dim))
                                    .truncate()
                                    .child(if hit.file.exists {
                                        hit.file.path.clone()
                                    } else {
                                        format!("文件不存在 · {}", hit.file.path)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(rgb(theme.accent_soft))
                            .text_size(px(10.))
                            .text_color(rgb(theme.accent))
                            .child(hit.category_name),
                    );
                if !hit.reason.is_empty() {
                    row = row.child(
                        div()
                            .flex_none()
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child(hit.reason),
                    );
                }
                if !hit.file.exists {
                    row = row.child(
                        div()
                            .flex_none()
                            .text_size(px(10.))
                            .text_color(rgb(theme.danger))
                            .child("缺失"),
                    );
                }
                rows = rows.child(row);
            }
        }

        let panel = div()
            .w(px(640.))
            .occlude()
            .flex()
            .flex_col()
            .rounded(px(14.))
            .overflow_hidden()
            .bg(rgb(theme.popup))
            .border_1()
            .border_color(rgb(theme.border))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(54.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(rgb(theme.border_soft))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(20.))
                            .text_color(rgb(theme.text_muted))
                            .child("⌕"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(60.))
                            .on_key_down(cx.listener(
                                |this, event: &KeyDownEvent, window, cx| {
                                    match event.keystroke.key.as_str() {
                                        "enter" => {
                                            this.open_selected_search(window, cx);
                                            cx.stop_propagation();
                                        }
                                        "down" => {
                                            this.move_search_selection(1, window, cx);
                                            cx.stop_propagation();
                                        }
                                        "up" => {
                                            this.move_search_selection(-1, window, cx);
                                            cx.stop_propagation();
                                        }
                                        "escape" => {
                                            this.close_search(window, cx);
                                            cx.stop_propagation();
                                        }
                                        _ => {}
                                    }
                                },
                            ))
                            .child(self.search_input.clone()),
                    )
                    .child(Self::kbd_chip("ESC", theme)),
            )
            .child(
                div()
                    .id("search-results-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .max_h(px(430.))
                    .overflow_y_scroll()
                    .child(rows),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(34.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(theme.border_soft))
                    .bg(rgb(theme.bg))
                    .text_size(px(10.))
                    .text_color(rgb(theme.text_dim))
                    .child("↑↓ 选择 · Enter 打开 · 右键定位文件")
                    .child("跨分类全局搜索"),
            );

        let _ = window;
        Some(
            div()
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(84.))
                .bg(rgba(theme.overlay))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.close_search(window, cx);
                    }),
                )
                .child(panel),
        )
    }
}
