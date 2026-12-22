//! Left sidebar: special views, custom categories with counts, add/settings
//! footer and context-menu entry points.

use std::collections::HashSet;

use gpui::{
    Context, Div, ExternalPaths, FontWeight, MouseButton, SharedString, Stateful, div, prelude::*,
    px, rgb,
};

use super::drag::LauncherDrag;
use super::{ALL_FILES, FILE_EXPLORER, OopsLauncher, START_MENU};
use crate::model::normalize_path_key;

impl OopsLauncher {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        let width = self.settings.appearance.sidebar_width;
        let current = self.state.current_category.clone();

        let all_count = {
            let mut seen = HashSet::new();
            self.files
                .iter()
                .filter(|f| f.category_id() != START_MENU)
                .filter(|f| seen.insert(normalize_path_key(&f.path)))
                .count()
        };
        let start_count = self.start_menu_files().len();
        let explorer_count = self.explorer.entries.len();

        let mut nav = div().flex().flex_col().gap(px(1.)).px(px(7.)).pt(px(10.));
        nav = nav
            .child(self.sidebar_special_item(
                "sidebar-all-files",
                "▦",
                "全部文件",
                all_count,
                current == ALL_FILES,
                cx,
            ))
            .child(self.sidebar_special_item(
                "sidebar-explorer",
                "🗂",
                "资源管理器",
                explorer_count,
                current == FILE_EXPLORER,
                cx,
            ))
            .child(self.sidebar_special_item(
                "sidebar-start-menu",
                "▤",
                "开始菜单",
                start_count,
                current == START_MENU,
                cx,
            ));

        let mut categories = div()
            .id("sidebar-categories")
            .flex()
            .flex_col()
            .gap(px(1.))
            .px(px(7.))
            .pb(px(10.));
        for category in &self.categories {
            let active = current == category.id;
            let count = self
                .files
                .iter()
                .filter(|f| f.category_id() == category.id)
                .count();
            categories = categories.child(self.sidebar_category_item(
                &category.id,
                &category.name,
                count,
                active,
                cx,
            ));
        }

        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.sidebar))
            .border_r_1()
            .border_color(rgb(theme.border_soft))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .child(nav)
                    .child(
                        div()
                            .mx(px(14.))
                            .my(px(6.))
                            .h(px(1.))
                            .bg(rgb(theme.border_soft)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(14.))
                            .pt(px(4.))
                            .pb(px(7.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_dim))
                                    .child("分类"),
                            )
                            .child(
                                div()
                                    .id("sidebar-add-category")
                                    .size(px(22.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .text_size(px(16.))
                                    .line_height(px(16.))
                                    .text_color(rgb(theme.text_muted))
                                    .cursor_pointer()
                                    .hover(|style| {
                                        style
                                            .bg(rgb(theme.hover))
                                            .text_color(rgb(theme.accent))
                                    })
                                    .child("+")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_category_prompt(None, window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("sidebar-scroll")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .track_scroll(&self.sidebar_scroll)
                            .child(categories),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(theme.border_soft))
                    .px(px(9.))
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_height(px(15.))
                            .text_color(rgb(theme.text_dim))
                            .child("右键分类可重命名、排序或删除"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("sidebar-add-files")
                                    .flex_1()
                                    .h(px(28.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(4.))
                                    .rounded(px(6.))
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
                                    .id("sidebar-settings")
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
                                    .hover(|style| {
                                        style.bg(rgb(theme.hover)).text_color(rgb(theme.text))
                                    })
                                    .child("⚙")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
                            ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.open_context_menu(event.position, super::ContextTarget::SidebarEmpty, cx);
                }),
            )
    }

    fn sidebar_special_item(
        &self,
        id: &'static str,
        glyph: &'static str,
        label: &'static str,
        count: usize,
        active: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme();
        let target = match id {
            "sidebar-all-files" => ALL_FILES.to_string(),
            "sidebar-explorer" => FILE_EXPLORER.to_string(),
            _ => START_MENU.to_string(),
        };
        let drop_target = target.clone();
        let external_target = target.clone();
        let mut item = div()
            .id(id)
            .relative()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .text_size(px(13.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_category(target.clone(), window, cx);
            }))
            .on_drop::<LauncherDrag>(cx.listener(
                move |this, drag: &LauncherDrag, _, cx| {
                    this.drop_launcher_drag_on_category(drag, &drop_target, cx);
                },
            ))
            .on_drop::<ExternalPaths>(cx.listener(
                move |this, paths: &ExternalPaths, _, cx| {
                    let paths: Vec<String> = paths
                        .paths()
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    this.handle_external_drop_to_category(paths, Some(&external_target), cx);
                },
            ));
        if active {
            item = item
                .bg(rgb(theme.active))
                .text_color(rgb(theme.accent))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|style| style.bg(rgb(theme.active)));
        } else {
            item = item
                .text_color(rgb(theme.text_muted))
                .hover(|style| {
                    style
                        .bg(rgb(theme.hover))
                        .text_color(rgb(theme.text))
                });
        }
        item.child(
            div()
                .w(px(16.))
                .flex()
                .justify_center()
                .text_size(px(14.))
                .child(glyph),
        )
        .child(div().flex_1().min_w(px(0.)).truncate().child(label))
        .child(
            div()
                .flex_none()
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(if active {
                    rgb(theme.accent)
                } else {
                    rgb(theme.text_dim)
                })
                .child(count.to_string()),
        )
        .when(active, |element| {
            element.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(9.))
                    .w(px(3.))
                    .h(px(16.))
                    .rounded_full()
                    .bg(rgb(theme.accent)),
            )
        })
    }

    fn sidebar_category_item(
        &self,
        id: &str,
        name: &str,
        count: usize,
        active: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme();
        let target = id.to_string();
        let context_id = id.to_string();
        let drop_target = id.to_string();
        let external_target = id.to_string();
        let drag_hover_target = id.to_string();
        let mut item = div()
            .id(SharedString::from(format!("sidebar-cat-{id}")))
            .relative()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .text_size(px(13.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_category(target.clone(), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.open_context_menu(
                        event.position,
                        super::ContextTarget::SidebarCategory {
                            id: context_id.clone(),
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }),
            )
            .on_drop::<LauncherDrag>(cx.listener(
                move |this, drag: &LauncherDrag, _, cx| {
                    this.drop_launcher_drag_on_category(drag, &drop_target, cx);
                },
            ))
            .on_drop::<ExternalPaths>(cx.listener(
                move |this, paths: &ExternalPaths, _, cx| {
                    let paths: Vec<String> = paths
                        .paths()
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    this.handle_external_drop_to_category(paths, Some(&external_target), cx);
                },
            ))
            .drag_over::<LauncherDrag>(move |style, drag, _, _| {
                let same_category = drag.file_id.is_some()
                    && drag.source_category.as_deref() == Some(drag_hover_target.as_str());
                if same_category {
                    style
                } else {
                    style.bg(rgb(theme.active))
                }
            });
        if active {
            item = item
                .bg(rgb(theme.active))
                .text_color(rgb(theme.accent))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|style| style.bg(rgb(theme.active)));
        } else {
            item = item
                .text_color(rgb(theme.text_muted))
                .hover(|style| {
                    style
                        .bg(rgb(theme.hover))
                        .text_color(rgb(theme.text))
                });
        }
        item.child(
            div()
                .flex_none()
                .size(px(7.))
                .rounded_full()
                .bg(if active {
                    rgb(theme.accent)
                } else {
                    rgb(theme.border)
                }),
        )
        .child(div().flex_1().min_w(px(0.)).truncate().child(name.to_string()))
        .child(
            div()
                .flex_none()
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(if active {
                    rgb(theme.accent)
                } else {
                    rgb(theme.text_dim)
                })
                .child(count.to_string()),
        )
        .when(active, |element| {
            element.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(9.))
                    .w(px(3.))
                    .h(px(16.))
                    .rounded_full()
                    .bg(rgb(theme.accent)),
            )
        })
    }
}
