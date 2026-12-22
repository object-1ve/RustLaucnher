//! Drag payloads and previews shared by the launcher and explorer views.
//!
//! Launcher items drag with their `file_id` so custom-category items move while
//! Start Menu items copy; explorer rows drag with only a path so dropping them
//! on a category adds the file/folder to that category.

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Image, Point, Pixels, Render, Window, div, img, prelude::*, px, rgb,
};

use super::OopsLauncher;
use crate::theme::Theme;

#[derive(Clone)]
pub(super) struct LauncherDrag {
    /// Present when dragging a library entry; absent for explorer rows.
    pub file_id: Option<String>,
    pub path: String,
    pub title: String,
    pub icon: Option<Arc<Image>>,
    pub is_dir: bool,
    pub source_category: Option<String>,
    pub theme: Theme,
}

pub(super) struct LauncherDragPreview {
    drag: LauncherDrag,
    position: Point<Pixels>,
}

impl LauncherDragPreview {
    pub(super) fn new(drag: &LauncherDrag, position: Point<Pixels>) -> Self {
        Self {
            drag: drag.clone(),
            position,
        }
    }
}

impl Render for LauncherDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.drag.theme;
        let icon: AnyElement = if let Some(icon) = &self.drag.icon {
            img(icon.clone()).size(px(24.)).into_any_element()
        } else {
            div()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(16.))
                .child(if self.drag.is_dir { "📁" } else { "📄" })
                .into_any_element()
        };
        div()
            .pl(self.position.x)
            .pt(self.position.y)
            .child(
                div()
                    .w(px(178.))
                    .h(px(40.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(9.))
                    .bg(rgb(theme.popup))
                    .border_1()
                    .border_color(rgb(theme.accent))
                    .text_color(rgb(theme.text))
                    .opacity(0.96)
                    .shadow_md()
                    .child(icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(12.))
                            .child(self.drag.title.clone()),
                    ),
            )
    }
}

impl OopsLauncher {
    /// Drop a library entry (move custom item / copy Start Menu item) or an
    /// explorer row (add path) on a sidebar category.
    pub(super) fn drop_launcher_drag_on_category(
        &mut self,
        drag: &LauncherDrag,
        target_id: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.is_custom_category(target_id) {
            self.toast_warning("特殊分类不支持移动文件，请拖到自定义分类", cx);
            return;
        }
        if let Some(file_id) = drag.file_id.as_deref() {
            let Some(file) = self.file_by_id(file_id).cloned() else {
                return;
            };
            if file.category_id() == target_id {
                self.toast_warning("文件已在当前分类中", cx);
                return;
            }
            // Start Menu items and aggregated items whose backing category is
            // not custom are copied; custom-category items (including those
            // shown in 全部文件) move and keep their open count/metadata.
            let copy_only = self.state.current_category == crate::model::START_MENU
                || !self.is_custom_category(file.category_id());
            if copy_only {
                self.copy_file_to_category(file_id, target_id, cx);
            } else {
                self.move_file_to_category(file_id, target_id, cx);
            }
        } else if !drag.path.trim().is_empty() {
            self.add_paths(vec![drag.path.clone()], Some(target_id.to_string()), cx);
        }
    }

    /// External file drop routed to the sidebar category under the pointer.
    /// Special categories fall back to the first custom category like the
    /// original launcher's `processFiles(fileList, target)`.
    pub(super) fn handle_external_drop_to_category(
        &mut self,
        paths: Vec<String>,
        target_id: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.drag_over = false;
        if paths.is_empty() {
            return;
        }
        let resolved = match target_id {
            Some(id) if self.is_custom_category(id) => Some(id.to_string()),
            Some(_) => match self.categories.first() {
                Some(category) => Some(category.id.clone()),
                None => {
                    self.toast_warning("请先创建一个分类再添加文件", cx);
                    None
                }
            },
            None => None,
        };
        if resolved.is_none() && target_id.is_some() {
            cx.notify();
            return;
        }
        self.add_paths(paths, resolved, cx);
        cx.notify();
    }
}
