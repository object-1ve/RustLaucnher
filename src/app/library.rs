//! Launcher toolbar + main tile/list view (pinned, grouped, empty state,
//! external file drop target and context menus).

use gpui::{
    Context, Div, ExternalPaths, FontWeight, MouseButton, SharedString, div, prelude::*, px, rgb,
};

use super::drag::{LauncherDrag, LauncherDragPreview};
use super::{ContextTarget, OopsLauncher};
use crate::model::{
    FILE_EXPLORER, FileInfo, START_MENU, parse_css_number, parse_css_px,
};
use crate::theme::Theme;

impl OopsLauncher {
    fn sort_label(&self) -> String {
        let method = match self.state.sort_method.as_str() {
            "name" => "按名称",
            "created_at" => "按创建时间",
            _ => "按打开次数",
        };
        let arrow = if self.state.sort_order == "desc" {
            "↓"
        } else {
            "↑"
        };
        format!("{method} {arrow}")
    }

    fn classify_label(&self) -> &'static str {
        match self.state.classify_method.as_str() {
            "type" => "按类型",
            "letter" => "按首字母",
            _ => "不分类",
        }
    }

    pub(super) fn render_library_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let count = self.current_category_files().len();
        let current = self.state.current_category.clone();
        let is_explorer = current == FILE_EXPLORER;

        let mut left = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .min_w(px(0.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text_bright))
                    .truncate()
                    .child(self.current_title()),
            );
        if !is_explorer {
            left = left.child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(10.))
                    .bg(rgb(theme.hover))
                    .text_size(px(11.))
                    .text_color(rgb(theme.text_muted))
                    .child(format!("{count} 项")),
            );
        }

        let toolbar = div()
            .flex_none()
            .h(px(52.))
            .px(px(18.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .bg(rgb(theme.bg))
            .border_b_1()
            .border_color(rgb(theme.border_soft))
            .child(left);

        if is_explorer {
            return toolbar.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("toolbar-search")
                            .h(px(28.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .bg(rgb(theme.card))
                            .text_size(px(12.))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                            .child("⌕ 搜索")
                            .child(
                                div()
                                    .px(px(4.))
                                    .rounded(px(3.))
                                    .bg(rgb(theme.hover))
                                    .text_size(px(10.))
                                    .text_color(rgb(theme.text_dim))
                                    .child("Tab"),
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
                    )
                    .child(
                        div()
                            .id("toolbar-settings")
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .bg(rgb(theme.card))
                            .text_size(px(13.))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                            .child("⚙")
                            .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                    ),
            );
        }

        let refresh_button = if current == START_MENU {
            Some(
                div()
                    .id("toolbar-refresh-start-menu")
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.card))
                    .text_size(px(12.))
                    .text_color(if self.refreshing_start_menu {
                        rgb(theme.text_dim)
                    } else {
                        rgb(theme.text_muted)
                    })
                    .when(!self.refreshing_start_menu, |el| {
                        el.cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.refresh_start_menu(cx)),
                            )
                    })
                    .child(if self.refreshing_start_menu {
                        "扫描中…"
                    } else {
                        "↻ 刷新"
                    }),
            )
        } else {
            None
        };

        let layout_label = if self.settings.appearance.item_layout == "tile" {
            "▦ 网格"
        } else {
            "☰ 列表"
        };
        let next_layout = if self.settings.appearance.item_layout == "tile" {
            "list"
        } else {
            "tile"
        };

        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .id("toolbar-search")
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.card))
                    .text_size(px(12.))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                    .child("⌕ 搜索")
                    .child(
                        div()
                            .px(px(4.))
                            .rounded(px(3.))
                            .bg(rgb(theme.hover))
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child("Tab"),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
            )
            .child(
                div()
                    .id("toolbar-sort")
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                    .child(self.sort_label())
                    .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                        this.open_context_menu(event.position(), ContextTarget::ToolbarSort, cx);
                    })),
            )
            .child(
                div()
                    .id("toolbar-classify")
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                    .child(self.classify_label())
                    .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                        this.open_context_menu(event.position(), ContextTarget::ToolbarClassify, cx);
                    })),
            )
            .when_some(refresh_button, |el, button| el.child(button))
            .child(
                div()
                    .id("toolbar-layout")
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.card))
                    .text_size(px(12.))
                    .text_color(rgb(theme.text_muted))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                    .child(layout_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_item_layout(next_layout, cx);
                    })),
            )
            .child(
                div()
                    .id("toolbar-add")
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(6.))
                    .bg(rgb(theme.accent))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.on_accent))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.accent_hover)))
                    .child("＋ 添加")
                    .on_click(cx.listener(|this, _, _, cx| this.spawn_pick_paths(false, cx))),
            );

        toolbar.child(controls)
    }

    pub(super) fn render_library(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let (pinned, groups) = self.visible_sections();
        let total_visible = pinned.len() + groups.iter().map(|g| g.files.len()).sum::<usize>();
        let current = self.state.current_category.clone();

        let mut scroll = div()
            .id("library-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.content_scroll)
            .p(px(16.))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths: Vec<String> = paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                this.handle_external_drop(paths, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.open_context_menu(event.position, ContextTarget::LibraryEmpty, cx);
                }),
            );

        if self.refreshing_start_menu && current == START_MENU {
            scroll = scroll.child(
                div()
                    .mb(px(10.))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(7.))
                    .bg(rgb(theme.accent_soft))
                    .text_size(px(12.))
                    .text_color(rgb(theme.accent))
                    .child("正在扫描开始菜单程序，请稍候…"),
            );
        }

        if total_visible == 0 && !(self.refreshing_start_menu && current == START_MENU) {
            scroll = scroll.child(self.render_library_empty(&current, cx));
        } else {
            if !pinned.is_empty() {
                scroll = scroll.child(self.render_group(
                    Some("📌 置顶".to_string()),
                    pinned,
                    true,
                    cx,
                ));
            }
            for group in groups {
                if group.files.is_empty() {
                    continue;
                }
                scroll = scroll.child(self.render_group(group.label, group.files, false, cx));
            }
            scroll = scroll.child(div().h(px(12.)));
        }

        div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .child(scroll)
    }

    fn render_library_empty(&self, current: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let (glyph, title, hint) = if current == START_MENU {
            if self.refreshing_start_menu {
                ("⏳", "正在扫描开始菜单…", "首次进入会自动枚举开始菜单快捷方式和打包应用")
            } else {
                ("▤", "开始菜单为空", "点击工具栏「刷新」重新扫描开始菜单程序")
            }
        } else if current == crate::model::ALL_FILES {
            ("📂", "还没有启动项", "把文件或快捷方式拖进窗口，或点击「添加」选择文件")
        } else {
            ("🗂", "这个分类还是空的", "拖拽文件到窗口，或点击「添加」/右键添加文件与文件夹")
        };
        let can_add = current != START_MENU;
        div()
            .w_full()
            .h(px(430.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .child(div().text_size(px(48.)).child(glyph))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text))
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(420.))
                    .text_size(px(12.))
                    .line_height(px(19.))
                    .text_center()
                    .text_color(rgb(theme.text_muted))
                    .child(hint),
            )
            .when(can_add, |el| {
                el.child(
                    div()
                        .mt(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("empty-add-files")
                                .h(px(32.))
                                .px(px(14.))
                                .flex()
                                .items_center()
                                .rounded(px(7.))
                                .bg(rgb(theme.accent))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.on_accent))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(theme.accent_hover)))
                                .child("＋ 添加文件")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.spawn_pick_paths(false, cx)
                                })),
                        )
                        .child(
                            div()
                                .id("empty-add-folder")
                                .h(px(32.))
                                .px(px(14.))
                                .flex()
                                .items_center()
                                .rounded(px(7.))
                                .border_1()
                                .border_color(rgb(theme.border))
                                .bg(rgb(theme.card))
                                .text_size(px(12.))
                                .text_color(rgb(theme.text_muted))
                                .cursor_pointer()
                                .hover(|style| {
                                    style.bg(rgb(theme.hover)).text_color(rgb(theme.text))
                                })
                                .child("添加文件夹")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.spawn_pick_paths(true, cx)
                                })),
                        ),
                )
            })
    }

    fn render_group(
        &self,
        label: Option<String>,
        files: Vec<FileInfo>,
        pinned: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme();
        let is_list = self.settings.appearance.item_layout == "list";
        let item_margin = parse_css_px(&self.settings.appearance.css.item_margin, 4.0).clamp(0., 16.);
        let mut section = div().flex().flex_col().mb(px(14.));
        if let Some(label) = label {
            section = section.child(
                div()
                    .mb(px(6.))
                    .px(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if pinned {
                        rgb(theme.warning)
                    } else {
                        rgb(theme.text_dim)
                    })
                    .child(label),
            );
        }
        let mut row = if is_list {
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(2. + item_margin))
        } else {
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(4. + item_margin * 1.5))
        };
        for file in files {
            row = row.child(self.render_library_item(file, theme, cx));
        }
        section.child(row)
    }

    fn render_library_item(
        &self,
        file: FileInfo,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let is_list = self.settings.appearance.item_layout == "list";
        let icon_size = self.settings.appearance.icon_size.clamp(32., 128.);
        let show_name = self.settings.appearance.show_file_name;
        let css = &self.settings.appearance.css;
        let item_radius = parse_css_px(&css.border_radius, 8.0).clamp(0., 20.);
        let item_padding = parse_css_px(&css.item_padding, 8.0).clamp(0., 24.);
        let item_font_size = parse_css_px(&css.font_size, 13.0).clamp(10., 20.);
        let item_line_height = parse_css_number(&css.line_height, 1.4).clamp(1.0, 2.0);
        let pad_half = item_padding * 0.5;
        let id = file.id.clone();
        let id_for_open = file.id.clone();
        let id_for_menu = file.id.clone();
        let missing = !file.exists;
        let pinned = file.is_pinned();
        let locating = self.locating_file_id.as_deref() == Some(file.id.as_str());
        let title = file.title().to_string();
        let open_count = file.open_count();
        let args = file.args.clone();
        let current_category = self.state.current_category.clone();
        let file_category = file.category_id().to_string();
        let can_drag = self.is_custom_category(&file_category)
            || (current_category == crate::model::START_MENU
                && file_category == crate::model::START_MENU);
        let drag = can_drag.then(|| LauncherDrag {
            file_id: Some(file.id.clone()),
            path: file.path.clone(),
            title: title.clone(),
            icon: self.icon_cache.get(&file.path).cloned(),
            is_dir: file.is_dir(),
            source_category: Some(file_category.clone()),
            theme,
        });

        if is_list {
            let mut item = div()
                .id(SharedString::from(format!("lib-row-{}", file.id)))
                .w_full()
                .h(px(42.))
                .px(px(8. + pad_half))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(px(item_radius))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme.hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_library_file(&id_for_open, cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        this.open_context_menu(
                            event.position,
                            ContextTarget::LibraryItem {
                                file_id: id_for_menu.clone(),
                            },
                            cx,
                        );
                        cx.stop_propagation();
                    }),
                );
            if missing {
                item = item.opacity(0.55);
            }
            if locating {
                item = item.bg(rgb(theme.active));
            }
            let item = item
                .child(self.file_icon_for(&file, 28.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(item_font_size))
                                .text_color(rgb(theme.text))
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(theme.text_dim))
                                .truncate()
                                .child(if missing {
                                    format!("文件不存在 · {}", file.path)
                                } else if args.as_deref().is_some_and(|a| !a.is_empty()) {
                                    format!("{} · {}", file.path, args.as_deref().unwrap_or(""))
                                } else {
                                    file.path.clone()
                                }),
                        ),
                )
                .when(pinned, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(rgb(theme.warning))
                            .child("★"),
                    )
                })
                .when(open_count > 0, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(8.))
                            .bg(rgb(theme.hover))
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child(format!("{open_count} 次")),
                    )
                });
            item.when_some(drag, |el, drag| {
                el.on_drag(drag, |drag: &LauncherDrag, position, _, cx| {
                    cx.new(|_| LauncherDragPreview::new(drag, position))
                })
            })
        } else {
            let tile_w = (icon_size + 38.0).max(92.0) + pad_half * 0.8;
            let line_px = item_font_size * item_line_height;
            let tile_h = if show_name {
                (icon_size + 42.0 + (line_px - 18.2) * 2.0 + (item_padding - 8.0) * 0.5)
                    .max(icon_size + 24.0)
            } else {
                icon_size + 18.0
            };
            let mut item = div()
                .id(SharedString::from(format!("lib-tile-{}", file.id)))
                .relative()
                .w(px(tile_w))
                .h(px(tile_h))
                .px(px(4. + pad_half))
                .pt(px(6. + pad_half * 0.5))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.))
                .rounded(px(item_radius))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme.hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_library_file(&id_for_open, cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        this.open_context_menu(
                            event.position,
                            ContextTarget::LibraryItem {
                                file_id: id_for_menu.clone(),
                            },
                            cx,
                        );
                        cx.stop_propagation();
                    }),
                );
            if missing {
                item = item.opacity(0.55);
            }
            if locating {
                item = item.bg(rgb(theme.active));
            }
            item = item.child(self.file_icon_for(&file, icon_size));
            if show_name {
                item = item.child(
                    div()
                        .w_full()
                        .text_size(px(item_font_size))
                        .line_height(px(line_px))
                        .text_center()
                        .text_color(rgb(theme.text))
                        .line_clamp(2)
                        .child(title),
                );
            }
            if pinned {
                item = item.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .right(px(5.))
                        .text_size(px(11.))
                        .text_color(rgb(theme.warning))
                        .child("★"),
                );
            }
            if missing {
                item = item.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .left(px(5.))
                        .px(px(4.))
                        .rounded(px(4.))
                        .bg(rgb(theme.danger_soft))
                        .text_size(px(9.))
                        .text_color(rgb(theme.danger))
                        .child("缺失"),
                );
            } else if open_count > 0 {
                item = item.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .left(px(5.))
                        .px(px(4.))
                        .rounded(px(4.))
                        .bg(rgb(theme.popup))
                        .border_1()
                        .border_color(rgb(theme.border_soft))
                        .text_size(px(9.))
                        .text_color(rgb(theme.text_dim))
                        .child(open_count.to_string()),
                );
            }
            let _ = id;
            item.when_some(drag, |el, drag| {
                el.on_drag(drag, |drag: &LauncherDrag, position, _, cx| {
                    cx.new(|_| LauncherDragPreview::new(drag, position))
                })
            })
        }
    }
}
