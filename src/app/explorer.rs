//! Native file explorer: navigation toolbar with editable address bar,
//! favorites bar, sortable list view, grid view, inline rename and context menus.

use gpui::{
    App, ClickEvent, Context, Div, ExternalPaths, FontWeight, KeyDownEvent, MouseButton,
    SharedString, Stateful, Window, div, prelude::*, px, rgb,
};

use super::drag::{LauncherDrag, LauncherDragPreview};
use super::explorer_actions::format_size;
use super::widgets::format_date;
use super::{ContextTarget, ExplorerCreateKind, ExplorerSort, OopsLauncher};
use crate::theme::Theme;

fn explorer_button(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex_none()
        .h(px(28.))
        .min_w(px(28.))
        .px(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(if enabled {
            rgb(theme.text_muted)
        } else {
            rgb(theme.text_dim)
        })
        .child(label.into());
    if enabled {
        button = button
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
            .on_click(on_click);
    } else {
        button = button.opacity(0.5);
    }
    button
}

impl OopsLauncher {
    pub(super) fn render_explorer(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let root = div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.open_context_menu(event.position, ContextTarget::ExplorerEmpty, cx);
                }),
            )
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                this.handle_external_drop(paths, cx);
            }));

        let toolbar = self.render_explorer_toolbar(cx);
        let favorites_bar = self.render_explorer_favorites(cx);
        let content = self.render_explorer_content(cx);
        root.child(toolbar)
            .when_some(favorites_bar, |el, bar| el.child(bar))
            .child(content)
    }

    fn render_explorer_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let can_back = self.explorer_history_idx > 0;
        let can_forward = self.explorer_history_idx + 1 < self.explorer_history.len();
        let can_up = !self.explorer.current_path.is_empty();
        let is_fav = !self.explorer.current_path.is_empty()
            && self
                .favorites
                .iter()
                .any(|f| f.path.eq_ignore_ascii_case(&self.explorer.current_path));
        let has_current = !self.explorer.current_path.is_empty();

        div()
            .flex_none()
            .px(px(10.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .bg(rgb(theme.bg))
            .border_b_1()
            .border_color(rgb(theme.border_soft))
            .child(explorer_button(
                "explorer-back",
                "←",
                can_back,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_go_back(cx)),
            ))
            .child(explorer_button(
                "explorer-forward",
                "→",
                can_forward,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_go_forward(cx)),
            ))
            .child(explorer_button(
                "explorer-up",
                "↑",
                can_up,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_go_up(cx)),
            ))
            .child(explorer_button(
                "explorer-refresh",
                "↻",
                true,
                theme,
                cx.listener(|this, _, _, cx| this.navigate_explorer_current(cx)),
            ))
            .child(explorer_button(
                "explorer-home",
                "🏠",
                can_up,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.navigate_explorer(String::new(), true, cx);
                }),
            ))
            .child(explorer_button(
                "explorer-favorites-toggle",
                if self.explorer_favorites_open {
                    "★ 收藏 ▴"
                } else {
                    "★ 收藏 ▾"
                },
                true,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.explorer_favorites_open = !this.explorer_favorites_open;
                    cx.notify();
                }),
            ))
            .child(explorer_button(
                "explorer-toggle-favorite",
                if is_fav { "取消收藏" } else { "收藏当前" },
                has_current,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_toggle_favorite(cx)),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .h(px(30.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.card))
                    .on_key_down(cx.listener(
                        |this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "enter" {
                                this.explorer_submit_address(window, cx);
                                cx.stop_propagation();
                            }
                        },
                    ))
                    .child(self.address_input.clone()),
            )
            .child(explorer_button(
                "explorer-open-system",
                "↗",
                has_current,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_open_current_in_system(cx)),
            ))
            .child(explorer_button(
                "explorer-terminal",
                ">_",
                has_current,
                theme,
                cx.listener(|this, _, _, cx| this.explorer_open_terminal_current(cx)),
            ))
            .child(explorer_button(
                "explorer-new-file",
                "＋文件",
                has_current,
                theme,
                cx.listener(|this, _, window, cx| {
                    let parent = this.explorer.current_path.clone();
                    this.open_create_explorer_item(ExplorerCreateKind::File, parent, window, cx);
                }),
            ))
            .child(explorer_button(
                "explorer-new-folder",
                "＋文件夹",
                has_current,
                theme,
                cx.listener(|this, _, window, cx| {
                    let parent = this.explorer.current_path.clone();
                    this.open_create_explorer_item(ExplorerCreateKind::Folder, parent, window, cx);
                }),
            ))
            .child(explorer_button(
                "explorer-view-toggle",
                if self.explorer_view_grid {
                    "▦ 网格"
                } else {
                    "☰ 列表"
                },
                true,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.explorer_view_grid = !this.explorer_view_grid;
                    cx.notify();
                }),
            ))
    }

    fn render_explorer_favorites(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.explorer_favorites_open {
            return None;
        }
        let theme = self.theme();
        let mut bar = div()
            .flex_none()
            .px(px(12.))
            .py(px(7.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .bg(rgb(theme.sidebar))
            .border_b_1()
            .border_color(rgb(theme.border_soft));
        if self.favorites.is_empty() {
            bar = bar.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(theme.text_dim))
                    .child("暂无收藏的路径，点击「收藏当前」添加"),
            );
        } else {
            for fav in &self.favorites {
                let path = fav.path.clone();
                let remove_path = fav.path.clone();
                bar = bar.child(
                    div()
                        .id(SharedString::from(format!("fav-{}", fav.id)))
                        .h(px(24.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(theme.border_soft))
                        .bg(rgb(theme.card))
                        .text_size(px(11.))
                        .text_color(rgb(theme.text_muted))
                        .child(
                            div()
                                .id(SharedString::from(format!("fav-open-{}", fav.id)))
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(theme.accent)))
                                .child(fav.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.explorer_jump_favorite(path.clone(), cx);
                                })),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("fav-remove-{}", fav.id)))
                                .cursor_pointer()
                                .text_color(rgb(theme.text_dim))
                                .hover(|style| style.text_color(rgb(theme.danger)))
                                .child("×")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.explorer_remove_favorite(remove_path.clone(), cx);
                                })),
                        ),
                );
            }
        }
        Some(bar)
    }

    fn render_explorer_content(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let container = div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col();

        if self.explorer.loading {
            return container
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme.text_muted))
                        .child("正在读取目录…"),
                );
        }
        if let Some(error) = self.explorer.error.clone() {
            return container
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.danger))
                        .child("无法打开这个目录"),
                )
                .child(
                    div()
                        .max_w(px(460.))
                        .text_size(px(12.))
                        .line_height(px(19.))
                        .text_center()
                        .text_color(rgb(theme.text_muted))
                        .child(error),
                )
                .child(
                    div()
                        .id("explorer-retry")
                        .h(px(30.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .bg(rgb(theme.accent))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.on_accent))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme.accent_hover)))
                        .child("重试")
                        .on_click(cx.listener(|this, _, _, cx| this.navigate_explorer_current(cx))),
                );
        }

        let entries = self.explorer_entries_sorted();
        if entries.is_empty() {
            let hint = if self.explorer.current_path.is_empty() {
                "没有检测到磁盘驱动器"
            } else {
                "右键空白处可新建文件或文件夹，Ctrl+V 粘贴"
            };
            return container
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(div().text_size(px(42.)).child("📁"))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text))
                        .child("空文件夹"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme.text_muted))
                        .child(hint),
                );
        }

        if self.explorer_view_grid {
            container.child(
                div()
                    .id("explorer-grid-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p(px(12.))
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(6.))
                    .children(
                        entries
                            .into_iter()
                            .map(|entry| self.render_explorer_grid_item(entry, cx)),
                    ),
            )
        } else {
            container
                .child(self.render_explorer_list_header(cx))
                .child(
                    div()
                        .id("explorer-list-scroll")
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_y_scroll()
                        .children(
                            entries
                                .into_iter()
                                .map(|entry| self.render_explorer_list_row(entry, cx)),
                        ),
                )
        }
    }

    fn sort_header(&self, label: &'static str, sort: ExplorerSort, width: f32, theme: Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.explorer_sort == sort;
        let arrow = if active {
            if self.explorer_sort_asc { " ↑" } else { " ↓" }
        } else {
            ""
        };
        div()
            .id(SharedString::from(format!("explorer-sort-{}", label)))
            .flex_none()
            .w(px(width))
            .flex()
            .items_center()
            .justify_end()
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active {
                rgb(theme.accent)
            } else {
                rgb(theme.text_dim)
            })
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(theme.text)))
            .child(format!("{label}{arrow}"))
            .on_click(cx.listener(move |this, _, _, cx| this.explorer_toggle_sort(sort, cx)))
    }

    fn render_explorer_list_header(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        div()
            .flex_none()
            .h(px(30.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(rgb(theme.border_soft))
            .bg(rgb(theme.bg))
            .child(
                div()
                    .id("explorer-sort-name")
                    .flex_1()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if self.explorer_sort == ExplorerSort::Name {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.text_dim)
                    })
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme.text)))
                    .child("名称")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.explorer_toggle_sort(ExplorerSort::Name, cx)
                    })),
            )
            .child(self.sort_header("大小", ExplorerSort::Size, 82., theme, cx))
            .child(self.sort_header(
                "修改时间",
                ExplorerSort::Modified,
                136.,
                theme,
                cx,
            ))
            .child(self.sort_header("类型", ExplorerSort::Kind, 62., theme, cx))
    }

    fn inline_rename_editor(
        &self,
        path: &str,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let path_for_key = path.to_string();
        let input = self.rename_input.clone();
        div()
            .flex_1()
            .min_w(px(0.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => {
                        this.confirm_explorer_rename(&path_for_key, window, cx);
                        cx.stop_propagation();
                    }
                    "escape" => {
                        this.cancel_explorer_rename(window, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(div().w_full().child(input))
            .child(
                div()
                    .mt(px(2.))
                    .text_size(px(10.))
                    .text_color(rgb(theme.text_dim))
                    .child("Enter 确认 · Esc 取消"),
            )
    }

    fn render_explorer_list_row(&self, entry: crate::model::FileInfo, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme();
        let path = entry.path.clone();
        let path_click = entry.path.clone();
        let path_ctx = entry.path.clone();
        let is_dir = entry.is_dir();
        let selected = self.explorer_selected.as_deref() == Some(path.as_str());
        let highlighted = self.explorer_highlight.as_deref() == Some(path.as_str());
        let is_renaming = self.explorer_renaming.as_deref() == Some(path.as_str());
        let icon = self.file_icon_for(&entry, 24.);
        let drag = (!is_renaming && !entry.path.trim().is_empty()).then(|| LauncherDrag {
            file_id: None,
            path: entry.path.clone(),
            title: entry.name.clone(),
            icon: self.icon_cache.get(&entry.path).cloned(),
            is_dir,
            source_category: None,
            theme,
        });
        let size_label = if entry.is_dir() {
            if entry.dir_size_calculated.unwrap_or(false) {
                format_size(entry.size)
            } else {
                "—".to_string()
            }
        } else {
            format_size(entry.size)
        };
        let date_label = format_date(entry.modified());
        let kind_label = if entry.is_dir() {
            "文件夹".to_string()
        } else if entry.kind.is_empty() {
            "文件".to_string()
        } else {
            entry.kind.to_uppercase()
        };

        let mut row = div()
            .id(SharedString::from(format!("explorer-row-{path}")))
            .h(px(38.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(rgb(theme.border_soft))
            .text_size(px(12.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.hover)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if is_renaming {
                    return;
                }
                this.explorer_select(path_click.clone(), cx);
                if event.click_count() >= 2 {
                    this.explorer_open_item(&path_click, is_dir, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.explorer_select(path_ctx.clone(), cx);
                    this.open_context_menu(
                        event.position,
                        ContextTarget::ExplorerItem {
                            path: path_ctx.clone(),
                            is_dir,
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }),
            );
        if selected {
            row = row.bg(rgb(theme.active));
        } else if highlighted {
            row = row.bg(rgb(theme.accent_soft));
        }
        let row = row.when_some(drag, |el, drag| {
            el.on_drag(drag, |drag: &LauncherDrag, position, _, cx| {
                cx.new(|_| LauncherDragPreview::new(drag, position))
            })
        });
        row            .child(icon)
            .child(if is_renaming {
                self.inline_rename_editor(&path, theme, cx).into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w(px(0.))
                            .truncate()
                            .text_color(if entry.is_reparse_point.unwrap_or(false) {
                                rgb(theme.text_muted)
                            } else {
                                rgb(theme.text)
                            })
                            .child(entry.name.clone()),
                    )
                    .when(entry.is_reparse_point.unwrap_or(false), |el| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(4.))
                                .rounded(px(4.))
                                .bg(rgb(theme.hover))
                                .text_size(px(9.))
                                .text_color(rgb(theme.text_dim))
                                .child("链接"),
                        )
                    })
                    .into_any_element()
            })
            .child(
                div()
                    .flex_none()
                    .w(px(82.))
                    .flex()
                    .justify_end()
                    .text_color(rgb(theme.text_muted))
                    .child(size_label),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(136.))
                    .flex()
                    .justify_end()
                    .text_color(rgb(theme.text_dim))
                    .child(date_label),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(62.))
                    .flex()
                    .justify_end()
                    .truncate()
                    .text_color(rgb(theme.text_dim))
                    .child(kind_label),
            )
    }

    fn render_explorer_grid_item(&self, entry: crate::model::FileInfo, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme();
        let path = entry.path.clone();
        let path_click = entry.path.clone();
        let path_ctx = entry.path.clone();
        let is_dir = entry.is_dir();
        let selected = self.explorer_selected.as_deref() == Some(path.as_str());
        let highlighted = self.explorer_highlight.as_deref() == Some(path.as_str());
        let is_renaming = self.explorer_renaming.as_deref() == Some(path.as_str());
        let icon = self.file_icon_for(&entry, 56.);
        let drag = (!is_renaming && !entry.path.trim().is_empty()).then(|| LauncherDrag {
            file_id: None,
            path: entry.path.clone(),
            title: entry.name.clone(),
            icon: self.icon_cache.get(&entry.path).cloned(),
            is_dir,
            source_category: None,
            theme,
        });
        let mut card = div()
            .id(SharedString::from(format!("explorer-card-{path}")))
            .relative()
            .w(px(116.))
            .h(px(112.))
            .px(px(6.))
            .pt(px(10.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.))
            .rounded(px(10.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.hover)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if is_renaming {
                    return;
                }
                this.explorer_select(path_click.clone(), cx);
                if event.click_count() >= 2 {
                    this.explorer_open_item(&path_click, is_dir, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.explorer_select(path_ctx.clone(), cx);
                    this.open_context_menu(
                        event.position,
                        ContextTarget::ExplorerItem {
                            path: path_ctx.clone(),
                            is_dir,
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }),
            );
        if selected {
            card = card.bg(rgb(theme.active));
        } else if highlighted {
            card = card.bg(rgb(theme.accent_soft));
        }
        let card = card.when_some(drag, |el, drag| {
            el.on_drag(drag, |drag: &LauncherDrag, position, _, cx| {
                cx.new(|_| LauncherDragPreview::new(drag, position))
            })
        });
        if is_renaming {
            card.child(icon).child(div().w_full().child(self.rename_input.clone())).child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(theme.text_dim))
                    .child("Enter 确认 · Esc 取消"),
            )
        } else {
            card.child(icon).child(
                div()
                    .w_full()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_center()
                    .text_color(rgb(theme.text))
                    .line_clamp(2)
                    .child(entry.name.clone()),
            )
        }
    }

}
