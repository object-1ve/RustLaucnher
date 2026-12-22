//! Floating context menus for library items, explorer items/empty space,
//! sidebar categories and toolbar sort/classify pickers.

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Stateful, Window, anchored, deferred, div, point,
    prelude::*, px, rgb,
};

use super::{
    ALL_FILES, CategoryActionKind, ContextTarget, ExplorerCreateKind, OopsLauncher, START_MENU,
};
use crate::theme::Theme;

fn ctx_item(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    hint: Option<&'static str>,
    danger: bool,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut item = div()
        .id(id)
        .w_full()
        .h(px(29.))
        .px(px(9.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .rounded(px(5.))
        .text_size(px(12.));
    if enabled {
        item = item
            .text_color(if danger {
                rgb(theme.danger)
            } else {
                rgb(theme.text)
            })
            .cursor_pointer()
            .hover(|style| {
                style.bg(rgb(if danger {
                    theme.danger_soft
                } else {
                    theme.hover
                }))
            })
            .on_click(on_click);
    } else {
        item = item.text_color(rgb(theme.text_dim)).opacity(0.55);
    }
    item.child(label.into()).when_some(hint, |el, hint| {
        el.child(
            div()
                .text_size(px(10.))
                .text_color(rgb(theme.text_dim))
                .child(hint),
        )
    })
}

fn sep(theme: Theme) -> AnyElement {
    div()
        .h(px(1.))
        .mx(px(5.))
        .my(px(3.))
        .bg(rgb(theme.border_soft))
        .into_any_element()
}

impl OopsLauncher {
    pub(super) fn render_context_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let menu_state = self.context_menu.clone()?;
        let theme = self.theme();
        let position = menu_state.position;
        let target = menu_state.target.clone();
        let mut items: Vec<AnyElement> = Vec::new();
        let mut width = 204.0f32;

        match target {
            ContextTarget::LibraryItem { file_id } => {
                let Some(file) = self.file_by_id(&file_id).cloned() else {
                    return None;
                };
                let current = self.state.current_category.clone();
                let custom_current = self.is_custom_category(&current);
                let file_cat = file.category_id().to_string();
                let file_cat_custom = self.is_custom_category(&file_cat);
                let categories_empty = self.categories.is_empty();

                let f = file_id.clone();
                items.push(
                    ctx_item("ctx-open", "打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_library_file(&f, cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));

                let path = file.path.clone();
                items.push(
                    ctx_item("ctx-open-location", "窗口打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_location_async(path.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let path = file.path.clone();
                items.push(
                    ctx_item("ctx-reveal", "跳转目录", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.context_menu = None;
                        this.reveal_in_explorer(&path, window, cx);
                    }))
                    .into_any_element(),
                );
                let path = file.path.clone();
                items.push(
                    ctx_item("ctx-terminal", "在终端打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_terminal_async(path.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let path = file.path.clone();
                items.push(
                    ctx_item("ctx-copy-path", "复制路径", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.copy_text(path.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let path = file.path.clone();
                items.push(
                    ctx_item("ctx-open-with", "打开方式", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_with_async(path.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let f = file_id.clone();
                items.push(
                    ctx_item("ctx-edit-info", "编辑信息", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.context_menu = None;
                        this.open_edit_info(&f, window, cx);
                    }))
                    .into_any_element(),
                );

                if custom_current {
                    let f = file_id.clone();
                    let pinned = file.is_pinned();
                    items.push(sep(theme));
                    items.push(
                        ctx_item(
                            "ctx-pin",
                            if pinned { "取消置顶" } else { "置顶" },
                            None,
                            false,
                            true,
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.toggle_pin(&f, cx);
                            }),
                        )
                        .into_any_element(),
                    );
                }

                if !categories_empty {
                    let f = file_id.clone();
                    items.push(sep(theme));
                    let f_copy = f.clone();
                    items.push(
                        ctx_item("ctx-copy-to", "复制到分类…", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                            this.open_category_picker(Some(f_copy.clone()), None, CategoryActionKind::Copy, cx);
                        }))
                        .into_any_element(),
                    );
                    if custom_current && file_cat_custom {
                        items.push(
                            ctx_item("ctx-move-to", "移动到分类…", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                                this.open_category_picker(Some(f.clone()), None, CategoryActionKind::Move, cx);
                            }))
                            .into_any_element(),
                        );
                    }
                }

                if current == ALL_FILES && file_cat_custom {
                    let cat = file_cat.clone();
                    items.push(
                        ctx_item("ctx-locate-cat", "定位到对应分类", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                            this.context_menu = None;
                            this.switch_category(cat.clone(), window, cx);
                        }))
                        .into_any_element(),
                    );
                }

                items.push(sep(theme));
                let f = file_id.clone();
                items.push(
                    ctx_item("ctx-remove", "从启动器移除", None, true, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.remove_library_file(&f, cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::ExplorerItem { path, is_dir } => {
                let p = path.clone();
                items.push(
                    ctx_item("ctx-open", "打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.explorer_open_item(&p, is_dir, cx);
                    }))
                    .into_any_element(),
                );
                let p = path.clone();
                items.push(
                    ctx_item("ctx-open-location", "窗口打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_location_async(p.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let p = path.clone();
                items.push(
                    ctx_item("ctx-open-with", "打开方式", None, false, is_dir == false, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_with_async(p.clone(), cx);
                    }))
                    .into_any_element(),
                );
                let p = path.clone();
                items.push(
                    ctx_item("ctx-terminal", "在终端打开", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_terminal_async(p.clone(), cx);
                    }))
                    .into_any_element(),
                );
                if is_dir {
                    items.push(sep(theme));
                    let p = path.clone();
                    items.push(
                        ctx_item("ctx-new-in-dir-file", "新建文件", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                            this.open_create_explorer_item(ExplorerCreateKind::File, p.clone(), window, cx);
                        }))
                        .into_any_element(),
                    );
                    let p = path.clone();
                    items.push(
                        ctx_item("ctx-new-in-dir-folder", "新建文件夹", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                            this.open_create_explorer_item(ExplorerCreateKind::Folder, p.clone(), window, cx);
                        }))
                        .into_any_element(),
                    );
                }
                let p = path.clone();
                items.push(
                    ctx_item("ctx-copy-path", "复制路径", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.copy_text(p.clone(), cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));
                let p = path.clone();
                items.push(
                    ctx_item("ctx-copy", "复制", Some("Ctrl+C"), false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.explorer_copy(p.clone(), false, cx);
                    }))
                    .into_any_element(),
                );
                let p = path.clone();
                items.push(
                    ctx_item("ctx-cut", "剪切", Some("Ctrl+X"), false, true, theme, cx.listener(move |this, _, _, cx| {
                        this.explorer_copy(p.clone(), true, cx);
                    }))
                    .into_any_element(),
                );
                let can_paste = self.explorer_clipboard.is_some()
                    && !self.explorer.current_path.trim().is_empty();
                items.push(
                    ctx_item("ctx-paste", "粘贴", Some("Ctrl+V"), false, can_paste, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.explorer_paste(cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));
                let p = path.clone();
                items.push(
                    ctx_item("ctx-rename", "重命名", Some("F2"), false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.start_explorer_rename(&p, window, cx);
                    }))
                    .into_any_element(),
                );
                let p = path.clone();
                let name = std::path::Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.clone());
                items.push(
                    ctx_item("ctx-delete", "删除到回收站", Some("Del"), true, true, theme, cx.listener(move |this, _, _, cx| {
                        this.open_delete_explorer_confirm(p.clone(), name.clone(), cx);
                    }))
                    .into_any_element(),
                );
                if !self.categories.is_empty() {
                    let p = path.clone();
                    items.push(sep(theme));
                    items.push(
                        ctx_item("ctx-add-to-cat", "添加到分类…", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                            this.open_category_picker(None, Some(p.clone()), CategoryActionKind::Copy, cx);
                        }))
                        .into_any_element(),
                    );
                }
                if is_dir {
                    let p = path.clone();
                    items.push(
                        ctx_item("ctx-calc-size", "计算文件夹大小", None, false, true, theme, cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.explorer_calculate_size(p.clone(), cx);
                        }))
                        .into_any_element(),
                    );
                }
                items.push(sep(theme));
                items.push(
                    ctx_item("ctx-calc-all", "计算全部文件大小", None, false, true, theme, cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.explorer_calculate_all_sizes(cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::ExplorerEmpty => {
                let parent = self.explorer.current_path.clone();
                let has_parent = !parent.trim().is_empty();
                let p = parent.clone();
                items.push(
                    ctx_item("ctx-new-file", "新建文件", None, false, has_parent, theme, cx.listener(move |this, _, window, cx| {
                        this.open_create_explorer_item(ExplorerCreateKind::File, p.clone(), window, cx);
                    }))
                    .into_any_element(),
                );
                let p = parent;
                items.push(
                    ctx_item("ctx-new-folder", "新建文件夹", None, false, has_parent, theme, cx.listener(move |this, _, window, cx| {
                        this.open_create_explorer_item(ExplorerCreateKind::Folder, p.clone(), window, cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));
                let can_paste = self.explorer_clipboard.is_some() && has_parent;
                items.push(
                    ctx_item("ctx-paste", "粘贴", Some("Ctrl+V"), false, can_paste, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.explorer_paste(cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));
                items.push(
                    ctx_item("ctx-refresh", "刷新", Some("Ctrl+R"), false, true, theme, cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.navigate_explorer_current(cx);
                    }))
                    .into_any_element(),
                );
                items.push(
                    ctx_item(
                        "ctx-toggle-view",
                        if self.explorer_view_grid {
                            "切换到列表视图"
                        } else {
                            "切换到网格视图"
                        },
                        None,
                        false,
                        true,
                        theme,
                        cx.listener(|this, _, _, cx| {
                            this.context_menu = None;
                            this.explorer_view_grid = !this.explorer_view_grid;
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                );
                items.push(sep(theme));
                items.push(
                    ctx_item("ctx-calc-all", "计算全部文件大小", None, false, true, theme, cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.explorer_calculate_all_sizes(cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::LibraryEmpty => {
                items.push(
                    ctx_item("ctx-add-files", "添加文件…", None, false, true, theme, cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.spawn_pick_paths(false, cx);
                    }))
                    .into_any_element(),
                );
                items.push(
                    ctx_item("ctx-add-folder", "添加文件夹…", None, false, true, theme, cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.spawn_pick_paths(true, cx);
                    }))
                    .into_any_element(),
                );
                if self.state.current_category == START_MENU {
                    items.push(sep(theme));
                    items.push(
                        ctx_item("ctx-refresh-start", "刷新开始菜单", None, false, true, theme, cx.listener(|this, _, _, cx| {
                            this.context_menu = None;
                            this.refresh_start_menu(cx);
                        }))
                        .into_any_element(),
                    );
                }
            }
            ContextTarget::SidebarCategory { id } => {
                let cat_name = self.category_name(&id);
                width = 190.0;
                let rename_id = id.clone();
                items.push(
                    ctx_item("ctx-cat-rename", format!("重命名「{}」", truncate_label(&cat_name, 8)), None, false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.context_menu = None;
                        this.open_category_prompt(Some(rename_id.clone()), window, cx);
                    }))
                    .into_any_element(),
                );
                let index = self
                    .categories
                    .iter()
                    .position(|c| c.id == id)
                    .unwrap_or(0);
                let total = self.categories.len();
                let up_id = id.clone();
                items.push(
                    ctx_item("ctx-cat-up", "上移", None, false, index > 0, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.move_category(&up_id, -1, cx);
                    }))
                    .into_any_element(),
                );
                let down_id = id.clone();
                items.push(
                    ctx_item("ctx-cat-down", "下移", None, false, index + 1 < total, theme, cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.move_category(&down_id, 1, cx);
                    }))
                    .into_any_element(),
                );
                items.push(sep(theme));
                let del_id = id.clone();
                items.push(
                    ctx_item("ctx-cat-delete", "删除分类", None, true, true, theme, cx.listener(move |this, _, _, cx| {
                        this.open_delete_category_confirm(&del_id, cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::SidebarEmpty => {
                width = 180.0;
                items.push(
                    ctx_item("ctx-cat-add", "新建分类", None, false, true, theme, cx.listener(|this, _, window, cx| {
                        this.context_menu = None;
                        this.open_category_prompt(None, window, cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::SearchResult { file_id } => {
                width = 190.0;
                let f = file_id.clone();
                items.push(
                    ctx_item("ctx-open", "打开", Some("Enter"), false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.context_menu = None;
                        this.close_search(window, cx);
                        this.open_library_file(&f, cx);
                    }))
                    .into_any_element(),
                );
                let f = file_id.clone();
                items.push(
                    ctx_item("ctx-locate-result", "定位到此文件", None, false, true, theme, cx.listener(move |this, _, window, cx| {
                        this.locate_file(&f, window, cx);
                    }))
                    .into_any_element(),
                );
            }
            ContextTarget::ToolbarSort => {
                width = 194.0;
                let current = self.state.sort_method.clone();
                let arrow = if self.state.sort_order == "asc" {
                    "↑"
                } else {
                    "↓"
                };
                for (method, label) in [
                    ("openCount", "按打开次数排序"),
                    ("name", "按名称排序"),
                    ("created_at", "按创建时间排序"),
                ] {
                    let active = current == method;
                    let text = if active {
                        format!("✓ {label}  {arrow}")
                    } else {
                        format!("   {label}")
                    };
                    let m = method.to_string();
                    items.push(
                        ctx_item(
                            match method {
                                "name" => "ctx-sort-name",
                                "created_at" => "ctx-sort-created",
                                _ => "ctx-sort-count",
                            },
                            text,
                            None,
                            false,
                            true,
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                this.choose_sort_method(&m, cx);
                            }),
                        )
                        .into_any_element(),
                    );
                }
            }
            ContextTarget::ToolbarClassify => {
                width = 194.0;
                let current = self.state.classify_method.clone();
                for (method, label) in [
                    ("none", "不分类"),
                    ("type", "按文件类型分类"),
                    ("letter", "按首字母分类"),
                ] {
                    let active = current == method;
                    let text = if active {
                        format!("✓ {label}")
                    } else {
                        format!("   {label}")
                    };
                    let m = method.to_string();
                    items.push(
                        ctx_item(
                            match method {
                                "type" => "ctx-class-type",
                                "letter" => "ctx-class-letter",
                                _ => "ctx-class-none",
                            },
                            text,
                            None,
                            false,
                            true,
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                this.choose_classify_method(&m, cx);
                            }),
                        )
                        .into_any_element(),
                    );
                }
            }
        }

        let panel = div()
            .w(px(width))
            .p(px(4.))
            .flex()
            .flex_col()
            .rounded(px(9.))
            .bg(rgb(theme.popup))
            .border_1()
            .border_color(rgb(theme.border))
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .children(items);

        let viewport = window.viewport_size();
        let backdrop = deferred(
            anchored()
                .position(point(px(0.), px(0.)))
                .child(
                    div()
                        .w(viewport.width)
                        .h(viewport.height)
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.context_menu = None;
                                this.focus_root(window, cx);
                            }),
                        )
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(|this, _, _, cx| {
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ),
                ),
        );
        let panel = deferred(
            anchored()
                .position(position)
                .snap_to_window_with_margin(px(8.))
                .child(panel),
        )
        .with_priority(1);
        Some(div().child(backdrop).child(panel))
    }
}

fn truncate_label(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
