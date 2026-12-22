//! Modal dialog rendering: edit info, category prompts/picker, delete confirm,
//! explorer create prompt.

use gpui::{
    Context, Div, FontWeight, KeyDownEvent, MouseButton, Stateful, Window, div, prelude::*, px,
    rgb, rgba,
};

use super::widgets::format_bytes;
use super::{
    CategoryActionKind, ExplorerCreateKind, Modal, OopsLauncher, ToastKind,
};
use crate::theme::Theme;

fn dialog_button(
    id: &'static str,
    label: &'static str,
    kind: ButtonKind,
    theme: Theme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(label);
    match kind {
        ButtonKind::Primary => {
            button = button
                .bg(rgb(theme.accent))
                .text_color(rgb(theme.on_accent))
                .hover(|style| style.bg(rgb(theme.accent_hover)));
        }
        ButtonKind::Danger => {
            button = button
                .bg(rgb(theme.danger))
                .text_color(rgb(theme.on_accent))
                .hover(|style| style.bg(rgb(crate::theme::mix(theme.danger, 0x000000, 0.12))));
        }
        ButtonKind::Secondary => {
            button = button
                .border_1()
                .border_color(rgb(theme.border))
                .bg(rgb(theme.card))
                .text_color(rgb(theme.text_muted))
                .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)));
        }
    }
    button.on_click(on_click)
}

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Danger,
    Secondary,
}

fn field_label(label: &'static str, theme: Theme) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.text_muted))
        .child(label)
}

fn readonly_row(label: &'static str, value: String, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(3.))
        .child(
            div()
                .flex_none()
                .w(px(72.))
                .text_size(px(11.))
                .text_color(rgb(theme.text_dim))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(rgb(theme.text_muted))
                .child(value),
        )
}

impl OopsLauncher {
    #[allow(unused_assignments)]
    pub(super) fn render_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let modal = self.modal.clone()?;
        let theme = self.theme();
        let mut width = 400.0f32;
        let mut title = String::new();
        let mut subtitle = String::new();
        let mut body = div().flex().flex_col().gap(px(10.));
        let mut footer = div().flex().items_center().justify_end().gap(px(8.));

        match modal.clone() {
            Modal::EditInfo { file_id } => {
                width = 520.0;
                title = "编辑启动项信息".to_string();
                subtitle = "修改显示名称、启动参数和备注；路径与类型不可修改".to_string();
                if let Some(file) = self.file_by_id(&file_id).cloned() {
                    body = body
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(field_label("显示名称", theme))
                                .child(self.edit_display_input.clone()),
                        )
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(7.))
                                .bg(rgb(theme.bg))
                                .border_1()
                                .border_color(rgb(theme.border_soft))
                                .child(readonly_row("文件名", file.name.clone(), theme))
                                .child(readonly_row("路径", file.path.clone(), theme))
                                .child(readonly_row(
                                    "类型 / 大小",
                                    format!(
                                        "{} · {}",
                                        if file.kind.is_empty() { "文件" } else { &file.kind },
                                        format_bytes(file.size)
                                    ),
                                    theme,
                                ))
                                .child(readonly_row(
                                    "打开次数",
                                    format!("{} 次", file.open_count()),
                                    theme,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(field_label("启动参数", theme))
                                .child(self.edit_args_input.clone())
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(rgb(theme.text_dim))
                                        .child("原样传给可执行文件或快捷方式目标，例如 --profile work"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(field_label("备注（支持全局搜索）", theme))
                                .child(self.edit_notes_input.clone()),
                        );
                    footer = footer
                        .child(dialog_button(
                            "modal-cancel",
                            "取消",
                            ButtonKind::Secondary,
                            theme,
                            cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                        ))
                        .child(dialog_button(
                            "modal-save",
                            "保存",
                            ButtonKind::Primary,
                            theme,
                            cx.listener(move |this, _, window, cx| {
                                this.save_edit_info(&file_id, window, cx)
                            }),
                        ));
                }
            }
            Modal::CategoryPrompt { rename_id } => {
                width = 390.0;
                title = if rename_id.is_some() {
                    "重命名分类".to_string()
                } else {
                    "新建分类".to_string()
                };
                subtitle = "分类用于整理常用、工作、娱乐等启动项".to_string();
                body = body
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(field_label("分类名称", theme))
                            .child(self.dialog_input.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child("名称不能为空，也不能与已有分类重名"),
                    );
                footer = footer
                    .child(dialog_button(
                        "modal-cancel",
                        "取消",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                    ))
                    .child(dialog_button(
                        "modal-confirm",
                        if rename_id.is_some() { "重命名" } else { "创建" },
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, window, cx| this.confirm_modal(window, cx)),
                    ));
            }
            Modal::ConfirmDeleteCategory { id, name } => {
                width = 420.0;
                title = "删除分类".to_string();
                let file_count = self
                    .files
                    .iter()
                    .filter(|f| f.category_id() == id)
                    .count();
                body = body
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(21.))
                            .text_color(rgb(theme.text))
                            .child(format!("确定要删除分类「{name}」吗？")),
                    )
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(px(7.))
                            .bg(rgb(theme.danger_soft))
                            .text_size(px(11.))
                            .line_height(px(18.))
                            .text_color(rgb(theme.danger))
                            .child(format!(
                                "该分类下的 {file_count} 个启动项会一并从启动器移除；磁盘上的原始文件不会被删除。"
                            )),
                    );
                footer = footer
                    .child(dialog_button(
                        "modal-cancel",
                        "取消",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                    ))
                    .child(dialog_button(
                        "modal-confirm",
                        "删除分类",
                        ButtonKind::Danger,
                        theme,
                        cx.listener(|this, _, window, cx| this.confirm_modal(window, cx)),
                    ));
            }
            Modal::ConfirmDeleteExplorer { path, name } => {
                width = 430.0;
                title = "移到回收站".to_string();
                body = body
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(21.))
                            .text_color(rgb(theme.text))
                            .child(format!("确定要把「{name}」移到回收站吗？")),
                    )
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(7.))
                            .bg(rgb(theme.bg))
                            .border_1()
                            .border_color(rgb(theme.border_soft))
                            .text_size(px(11.))
                            .text_color(rgb(theme.text_muted))
                            .child(path),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme.text_dim))
                            .child("删除后仍可在 Windows 回收站中恢复。"),
                    );
                footer = footer
                    .child(dialog_button(
                        "modal-cancel",
                        "取消",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                    ))
                    .child(dialog_button(
                        "modal-confirm",
                        "移到回收站",
                        ButtonKind::Danger,
                        theme,
                        cx.listener(|this, _, window, cx| this.confirm_modal(window, cx)),
                    ));
            }
            Modal::CategoryPicker {
                source_file_id,
                source_path,
                mode,
            } => {
                width = 390.0;
                title = if source_path.is_some() {
                    "添加到分类".to_string()
                } else {
                    match mode {
                        CategoryActionKind::Copy => "复制到分类".to_string(),
                        CategoryActionKind::Move => "移动到分类".to_string(),
                    }
                };
                subtitle = "选择一个目标自定义分类".to_string();
                let source_category = source_file_id
                    .as_deref()
                    .and_then(|id| self.file_by_id(id))
                    .map(|f| f.category_id().to_string());
                let mut list = div()
                    .id("picker-categories")
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .max_h(px(260.))
                    .overflow_y_scroll();
                for category in &self.categories {
                    let count = self
                        .files
                        .iter()
                        .filter(|f| f.category_id() == category.id)
                        .count();
                    let is_current = source_category.as_deref() == Some(category.id.as_str());
                    let target = category.id.clone();
                    let mut row = div()
                        .id(gpui::SharedString::from(format!("picker-{}", category.id)))
                        .h(px(36.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(rgb(theme.border_soft))
                        .bg(rgb(theme.card))
                        .text_size(px(13.))
                        .text_color(if is_current {
                            rgb(theme.text_dim)
                        } else {
                            rgb(theme.text)
                        });
                    if is_current {
                        row = row.child(category.name.clone()).child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(theme.text_dim))
                                .child("当前分类"),
                        );
                    } else {
                        row = row
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.active)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_category_picker(&target, window, cx);
                            }))
                            .child(category.name.clone())
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_dim))
                                    .child(format!("{count} 项")),
                            );
                    }
                    list = list.child(row);
                }
                body = body.child(list);
                footer = footer.child(dialog_button(
                    "modal-cancel",
                    "关闭",
                    ButtonKind::Secondary,
                    theme,
                    cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                ));
            }
            Modal::CreateExplorerItem { kind, parent } => {
                width = 400.0;
                title = match kind {
                    ExplorerCreateKind::File => "新建文件".to_string(),
                    ExplorerCreateKind::Folder => "新建文件夹".to_string(),
                };
                subtitle = format!("位置：{parent}");
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(field_label(
                            match kind {
                                ExplorerCreateKind::File => "文件名（含扩展名）",
                                ExplorerCreateKind::Folder => "文件夹名称",
                            },
                            theme,
                        ))
                        .child(self.dialog_input.clone()),
                );
                footer = footer
                    .child(dialog_button(
                        "modal-cancel",
                        "取消",
                        ButtonKind::Secondary,
                        theme,
                        cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                    ))
                    .child(dialog_button(
                        "modal-confirm",
                        "创建",
                        ButtonKind::Primary,
                        theme,
                        cx.listener(|this, _, window, cx| this.confirm_modal(window, cx)),
                    ));
            }
        }

        let panel = div()
            .w(px(width))
            .occlude()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(theme.popup))
            .border_1()
            .border_color(rgb(theme.border))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => {
                        if !matches!(this.modal, Some(Modal::CategoryPicker { .. })) {
                            this.confirm_modal(window, cx);
                        }
                        cx.stop_propagation();
                    }
                    "escape" => {
                        this.close_modal(window, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(
                div()
                    .px(px(20.))
                    .pt(px(17.))
                    .pb(px(12.))
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_bright))
                                    .child(title),
                            )
                            .when(!subtitle.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(theme.text_dim))
                                        .child(subtitle),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("modal-close-x")
                            .flex_none()
                            .size(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .text_size(px(12.))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .hover(|style| {
                                style.bg(rgb(theme.hover)).text_color(rgb(theme.danger))
                            })
                            .child("✕")
                            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                    ),
            )
            .child(
                div()
                    .px(px(20.))
                    .pb(px(16.))
                    .child(body),
            )
            .child(
                div()
                    .px(px(20.))
                    .py(px(12.))
                    .flex()
                    .justify_end()
                    .border_t_1()
                    .border_color(rgb(theme.border_soft))
                    .bg(rgb(theme.bg))
                    .child(footer),
            );

        let _ = window;
        let _ = (ToastKind::Info, format_bytes(0));
        Some(
            div()
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(theme.overlay))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                )
                .child(panel),
        )
    }
}
