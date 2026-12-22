//! Modal dialogs: edit file info, category prompt/confirm, category picker,
//! explorer create/delete prompts.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{Context, Window};

use super::{
    ALL_FILES, CategoryActionKind, ExplorerCreateKind, FILE_EXPLORER, Modal, OopsLauncher,
};
use crate::model::normalize_path_key;
use crate::platform;

impl OopsLauncher {
    pub(super) fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        self.focus_root(window, cx);
    }

    pub(super) fn open_edit_info(
        &mut self,
        file_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.current_category == ALL_FILES
            || self.state.current_category == FILE_EXPLORER
        {
            self.toast_warning("特殊分类中的项目不支持编辑信息", cx);
            return;
        }
        let Some(file) = self.file_by_id(file_id).cloned() else {
            return;
        };
        let display = file.title().to_string();
        let args = file.args.clone().unwrap_or_default();
        let notes = file.notes.clone().unwrap_or_default();
        self.edit_args_input
            .update(cx, |input, cx| input.set_content(args, cx));
        self.edit_notes_input
            .update(cx, |input, cx| input.set_content(notes, cx));
        self.open_modal_with_input(
            Modal::EditInfo {
                file_id: file_id.to_string(),
            },
            self.edit_display_input.clone(),
            &display,
            window,
            cx,
        );
    }

    pub(super) fn save_edit_info(
        &mut self,
        file_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let display = self
            .edit_display_input
            .read(cx)
            .content()
            .trim()
            .to_string();
        let args_raw = self.edit_args_input.read(cx).content().trim().to_string();
        let notes_raw = self.edit_notes_input.read(cx).content().trim().to_string();
        let args = if args_raw.is_empty() {
            None
        } else {
            Some(args_raw)
        };
        let notes = if notes_raw.is_empty() {
            None
        } else {
            Some(notes_raw)
        };
        let Some(index) = self.files.iter().position(|f| f.id == file_id) else {
            self.modal = None;
            return;
        };
        let category = self.files[index].category_id().to_string();
        let path_key = normalize_path_key(&self.files[index].path);
        let args_key = args.clone().unwrap_or_default();
        let duplicate = self.files.iter().any(|f| {
            f.id != file_id
                && f.category_id() == category
                && normalize_path_key(&f.path) == path_key
                && f.args_str() == args_key
        });
        if duplicate {
            self.toast_warning("同一分类中已存在相同路径和启动参数的项目", cx);
            return;
        }
        let name = self.files[index].name.clone();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        {
            let file = &mut self.files[index];
            file.display_name = if display.is_empty() {
                name
            } else {
                display
            };
            file.args = args;
            file.notes = notes;
            file.modified_at = Some(now);
        }
        self.save_files(cx);
        self.modal = None;
        self.toast_success("文件信息已保存", cx);
        self.focus_root(window, cx);
    }

    pub(super) fn open_category_prompt(
        &mut self,
        rename_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = rename_id
            .as_deref()
            .and_then(|id| self.categories.iter().find(|c| c.id == id))
            .map(|c| c.name.clone())
            .unwrap_or_default();
        self.open_modal_with_input(
            Modal::CategoryPrompt { rename_id },
            self.dialog_input.clone(),
            &initial,
            window,
            cx,
        );
    }

    pub(super) fn open_delete_category_confirm(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(category) = self.categories.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.context_menu = None;
        self.modal = Some(Modal::ConfirmDeleteCategory {
            id: category.id,
            name: category.name,
        });
        cx.notify();
    }

    pub(super) fn open_delete_explorer_confirm(
        &mut self,
        path: String,
        name: String,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        self.modal = Some(Modal::ConfirmDeleteExplorer { path, name });
        cx.notify();
    }

    pub(super) fn open_category_picker(
        &mut self,
        source_file_id: Option<String>,
        source_path: Option<String>,
        mode: CategoryActionKind,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        self.modal = Some(Modal::CategoryPicker {
            source_file_id,
            source_path,
            mode,
        });
        cx.notify();
    }

    pub(super) fn open_create_explorer_item(
        &mut self,
        kind: ExplorerCreateKind,
        parent: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        let default_name = match kind {
            ExplorerCreateKind::File => "新建文本文档.txt",
            ExplorerCreateKind::Folder => "新建文件夹",
        };
        let select_end = if kind == ExplorerCreateKind::File {
            default_name.rfind('.').unwrap_or(default_name.len())
        } else {
            default_name.len()
        };
        self.open_modal_with_input(
            Modal::CreateExplorerItem { kind, parent },
            self.dialog_input.clone(),
            default_name,
            window,
            cx,
        );
        self.dialog_input
            .update(cx, |input, cx| input.select_range(0, select_end, cx));
    }

    pub(super) fn choose_category_picker(
        &mut self,
        target_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Modal::CategoryPicker {
            source_file_id,
            source_path,
            mode,
        }) = self.modal.clone()
        else {
            return;
        };
        self.modal = None;
        self.focus_root(window, cx);
        if let Some(file_id) = source_file_id {
            match mode {
                CategoryActionKind::Copy => {
                    self.copy_file_to_category(&file_id, target_id, cx);
                }
                CategoryActionKind::Move => {
                    self.move_file_to_category(&file_id, target_id, cx);
                }
            }
        } else if let Some(path) = source_path {
            self.add_paths(vec![path], Some(target_id.to_string()), cx);
        }
    }

    /// Confirm the active modal with Enter / primary button.
    pub(super) fn confirm_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        match modal {
            Modal::EditInfo { file_id } => self.save_edit_info(&file_id, window, cx),
            Modal::CategoryPrompt { rename_id } => {
                let name = self.dialog_input.read(cx).content().trim().to_string();
                let ok = match rename_id {
                    Some(id) => self.rename_category_impl(&id, &name, cx),
                    None => self.add_category_impl(&name, cx),
                };
                if ok {
                    self.modal = None;
                    self.focus_root(window, cx);
                }
            }
            Modal::ConfirmDeleteCategory { id, .. } => {
                self.delete_category_impl(&id, cx);
                self.modal = None;
                self.focus_root(window, cx);
            }
            Modal::ConfirmDeleteExplorer { path, .. } => {
                self.modal = None;
                self.focus_root(window, cx);
                self.delete_explorer_impl(path, cx);
            }
            Modal::CreateExplorerItem { kind, parent } => {
                let name = self.dialog_input.read(cx).content().trim().to_string();
                if let Err(err) = platform::validate_new_name(&name) {
                    self.toast_warning(err, cx);
                    return;
                }
                self.modal = None;
                self.focus_root(window, cx);
                self.create_explorer_item_impl(kind, parent, name, cx);
            }
            Modal::CategoryPicker { .. } => {}
        }
    }
}
