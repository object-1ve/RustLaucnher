//! Main window layout: titlebar + sidebar + main column + status bar, plus
//! overlays (search, settings, modal, context menu, toast) and drop feedback.

use gpui::{
    Context, Div, DragMoveEvent, ExternalPaths, FontWeight, Render, Window, div, prelude::*, px,
    rgb, rgba,
};

use super::{FILE_EXPLORER, OopsLauncher};

impl OopsLauncher {
    fn render_status_bar(&self) -> Div {
        let theme = self.theme();
        let total_files = self.files.len();
        let custom_cats = self.categories.len();
        let left = if self.refreshing_start_menu {
            "正在扫描开始菜单…".to_string()
        } else if self.state.current_category == FILE_EXPLORER {
            format!(
                "资源管理器 · {} 项{}",
                self.explorer.entries.len(),
                self.explorer
                    .current_path
                    .is_empty()
                    .then_some("")
                    .unwrap_or("")
            )
        } else {
            format!(
                "{} 个启动项 · {} 个分类",
                total_files, custom_cats
            )
        };
        div()
            .flex_none()
            .h(px(26.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .bg(rgb(theme.sidebar))
            .border_t_1()
            .border_color(rgb(theme.border_soft))
            .text_size(px(11.))
            .text_color(rgb(theme.text_dim))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(6.)).rounded_full().bg(rgb(theme.accent)))
                    .child(left),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .child("Tab 搜索 · 右键查看更多操作 · Rust + GPUI 原生"),
            )
    }

    pub(super) fn render_main_column(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let current = self.state.current_category.clone();
        let toolbar = self.render_library_toolbar(cx);
        let content = if current == FILE_EXPLORER {
            self.render_explorer(cx)
        } else {
            self.render_library(cx)
        };
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .child(toolbar)
            .child(content)
    }

    fn render_drop_overlay(&self) -> Div {
        let theme = self.theme();
        div()
            .absolute()
            .top(px(10.))
            .left(px(10.))
            .right(px(10.))
            .bottom(px(10.))
            .rounded(px(12.))
            .border_2()
            .border_color(rgb(theme.accent))
            .bg(rgba((theme.accent << 8) | 0x14))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .px(px(18.))
                    .py(px(10.))
                    .rounded(px(10.))
                    .bg(rgb(theme.popup))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.accent))
                    .child("释放以添加文件到当前分类"),
            )
    }
}

impl Render for OopsLauncher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_icons(cx);
        let theme = self.theme();
        let maximized = window.is_maximized();

        let mut root = div()
            .id("oopslauncher-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .text_color(rgb(theme.text))
            .text_size(px(13.))
            .track_focus(&self.root_focus)
            .key_context("OopsLauncher")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                this.handle_external_drop(paths, cx);
            }))
            .on_drag_move::<ExternalPaths>(cx.listener(
                |this, _: &DragMoveEvent<ExternalPaths>, _, cx| {
                    if !this.drag_over {
                        this.drag_over = true;
                        cx.notify();
                    }
                },
            ))
            .on_file_drop_exit(cx.listener(|this, _, _, cx| {
                if this.drag_over {
                    this.drag_over = false;
                    cx.notify();
                }
            }))
            .child(self.render_titlebar(maximized, cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .flex_row()
                    .child(self.render_sidebar(cx))
                    .child(self.render_main_column(cx)),
            )
            .child(self.render_status_bar());

        if self.drag_over {
            root = root.child(self.render_drop_overlay());
        }
        if let Some(search) = self.render_search_overlay(window, cx) {
            root = root.child(search);
        }
        if let Some(menu) = self.render_context_menu(window, cx) {
            root = root.child(menu);
        }
        if let Some(modal) = self.render_modal(window, cx) {
            root = root.child(modal);
        }
        if let Some(settings) = self.render_settings(window, cx) {
            root = root.child(settings);
        }
        if let Some(toast) = self.render_toast() {
            root = root.child(toast);
        }
        root
    }
}
