//! File explorer navigation, inline rename, create/delete, clipboard, favorites
//! and folder-size calculation.

use std::path::Path;

use gpui::{Context, Window, prelude::*};

use super::{ExplorerCreateKind, ExplorerSort, OopsLauncher};
use crate::model::normalize_path_key;
use crate::platform;

impl OopsLauncher {
    pub(super) fn navigate_explorer(
        &mut self,
        raw_path: String,
        push_history: bool,
        cx: &mut Context<Self>,
    ) {
        let trimmed = raw_path.trim();
        let path = if trimmed.is_empty() || trimmed == "此电脑" || trimmed == "This PC" {
            String::new()
        } else {
            trimmed.to_string()
        };

        if push_history {
            self.explorer_history.truncate(self.explorer_history_idx + 1);
            if self.explorer_history.last().map(String::as_str) != Some(path.as_str()) {
                self.explorer_history.push(path.clone());
            }
            self.explorer_history_idx = self.explorer_history.len().saturating_sub(1);
        }

        self.explorer.current_path = path.clone();
        self.state.explorer_path = Some(path.clone());
        let display_path = if path.is_empty() {
            "此电脑".to_string()
        } else {
            path.clone()
        };
        self.address_input
            .update(cx, |input, cx| input.set_content(display_path, cx));
        self.save_state(cx);
        self.explorer_selected = None;
        self.explorer_renaming = None;
        self.explorer.loading = true;
        self.explorer.error = None;
        self.explorer_highlight = None;
        self.explorer_reload_gen = self.explorer_reload_gen.wrapping_add(1);
        let generation = self.explorer_reload_gen;
        let storage = self.storage.clone();
        let load_path = path.clone();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let listing = platform::list_directory(&load_path);
                    let sizes = storage.load_folder_sizes();
                    (listing, sizes)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.explorer_reload_gen != generation {
                    return;
                }
                this.explorer.loading = false;
                match result.0 {
                    Ok(mut entries) => {
                        for entry in &mut entries {
                            entry.exists = true;
                            if entry.is_dir()
                                && let Some(size) = result
                                    .1
                                    .get(&entry.path)
                                    .or_else(|| result.1.get(&normalize_path_key(&entry.path)))
                            {
                                entry.size = *size;
                                entry.dir_size_calculated = Some(true);
                            }
                        }
                        this.explorer.entries = entries;
                        this.explorer.error = None;
                    }
                    Err(err) => {
                        this.explorer.entries.clear();
                        this.explorer.error = Some(err.clone());
                        this.toast_error(format!("无法读取目录: {err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn navigate_explorer_current(&mut self, cx: &mut Context<Self>) {
        let path = self.explorer.current_path.clone();
        self.navigate_explorer(path, false, cx);
    }

    pub(super) fn explorer_go_back(&mut self, cx: &mut Context<Self>) {
        if self.explorer_history_idx > 0 {
            self.explorer_history_idx -= 1;
            let path = self
                .explorer_history
                .get(self.explorer_history_idx)
                .cloned()
                .unwrap_or_default();
            self.navigate_explorer(path, false, cx);
        }
    }

    pub(super) fn explorer_go_forward(&mut self, cx: &mut Context<Self>) {
        if self.explorer_history_idx + 1 < self.explorer_history.len() {
            self.explorer_history_idx += 1;
            let path = self
                .explorer_history
                .get(self.explorer_history_idx)
                .cloned()
                .unwrap_or_default();
            self.navigate_explorer(path, false, cx);
        }
    }

    pub(super) fn explorer_go_up(&mut self, cx: &mut Context<Self>) {
        let current = self.explorer.current_path.clone();
        if current.is_empty() {
            return;
        }
        let parent = Path::new(&current)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let parent = if parent.ends_with(':') && !parent.ends_with(":\\") {
            format!("{parent}\\")
        } else {
            parent
        };
        self.navigate_explorer(parent, true, cx);
    }

    pub(super) fn explorer_submit_address(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.address_input.read(cx).content().trim().to_string();
        self.address_input
            .update(cx, |input, cx| input.set_content("", cx));
        self.focus_root(window, cx);
        self.navigate_explorer(target, true, cx);
    }

    pub(super) fn explorer_select(&mut self, path: String, cx: &mut Context<Self>) {
        if self.explorer_selected.as_deref() != Some(path.as_str()) {
            self.explorer_selected = Some(path);
            cx.notify();
        }
    }

    pub(super) fn explorer_open_selected(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.explorer_selected.clone() else {
            return;
        };
        let Some(entry) = self.explorer.entries.iter().find(|e| e.path == path).cloned() else {
            return;
        };
        self.open_explorer_item(&entry.path, entry.is_dir(), cx);
    }

    pub(super) fn explorer_open_item(
        &mut self,
        path: &str,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) {
        self.open_explorer_item(path, is_dir, cx);
    }

    pub(super) fn start_explorer_rename(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            return;
        }
        self.context_menu = None;
        self.explorer_selected = Some(path.to_string());
        self.explorer_renaming = Some(path.to_string());
        let is_dir = self
            .explorer
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.is_dir())
            .unwrap_or_else(|| Path::new(path).is_dir());
        let select_end = if is_dir {
            name.len()
        } else {
            name.rfind('.').filter(|&index| index > 0).unwrap_or(name.len())
        };
        self.rename_input.update(cx, |input, cx| {
            input.set_content(name, cx);
            input.select_range(0, select_end, cx);
        });
        self.defer_focus(self.rename_input.clone(), window, cx);
        cx.notify();
    }

    pub(super) fn cancel_explorer_rename(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.explorer_renaming.take().is_some() {
            self.focus_root(window, cx);
        }
    }

    pub(super) fn confirm_explorer_rename(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_name = self.rename_input.read(cx).content().trim().to_string();
        let old_name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if new_name.is_empty() || new_name == old_name {
            self.cancel_explorer_rename(window, cx);
            return;
        }
        if let Err(err) = platform::validate_new_name(&new_name) {
            self.toast_warning(err, cx);
            return;
        }
        self.focus_root(window, cx);
        let path_owned = path.to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::rename_path(&path_owned, &new_name) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.explorer_renaming = None;
                match result {
                    Ok(new_path) => {
                        this.toast_success("重命名成功", cx);
                        this.navigate_explorer_current(cx);
                        this.explorer_highlight = Some(new_path.clone());
                        this.explorer_selected = Some(new_path);
                    }
                    Err(err) => this.toast_error(format!("重命名失败: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn delete_explorer_impl(&mut self, path: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::delete_to_trash(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.toast_success("已移到回收站", cx);
                        this.navigate_explorer_current(cx);
                    }
                    Err(err) => this.toast_error(format!("删除失败: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn create_explorer_item_impl(
        &mut self,
        kind: ExplorerCreateKind,
        parent: String,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let parent_for_nav = parent.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    match kind {
                        ExplorerCreateKind::File => platform::create_file(&parent, &name),
                        ExplorerCreateKind::Folder => platform::create_folder(&parent, &name),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(new_path) => {
                        this.toast_success(
                            if kind == ExplorerCreateKind::File {
                                "已新建文件"
                            } else {
                                "已新建文件夹"
                            },
                            cx,
                        );
                        let same_dir = normalize_path_key(&parent_for_nav)
                            == normalize_path_key(&this.explorer.current_path);
                        if same_dir {
                            this.navigate_explorer_current(cx);
                        } else {
                            this.navigate_explorer(parent_for_nav.clone(), true, cx);
                        }
                        this.explorer_highlight = Some(new_path.clone());
                        this.explorer_selected = Some(new_path);
                    }
                    Err(err) => this.toast_error(format!("创建失败: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn explorer_copy(&mut self, path: String, cut: bool, cx: &mut Context<Self>) {
        let name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());
        self.explorer_clipboard = Some(super::ExplorerClipboard {
            path,
            name: name.clone(),
            cut,
        });
        self.context_menu = None;
        self.toast_info(
            if cut {
                format!("已剪切「{name}」")
            } else {
                format!("已复制「{name}」")
            },
            cx,
        );
    }

    pub(super) fn explorer_paste(&mut self, cx: &mut Context<Self>) {
        let Some(clipboard) = self.explorer_clipboard.clone() else {
            self.toast_warning("剪贴板为空", cx);
            return;
        };
        if self.explorer.current_path.trim().is_empty() {
            self.toast_warning("请先进入一个文件夹再粘贴", cx);
            return;
        }
        let target_dir = self.explorer.current_path.clone();
        let src = clipboard.path.clone();
        let cut = clipboard.cut;
        let clipboard_name = clipboard.name.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    if cut {
                        platform::move_file_or_dir(&src, &target_dir)
                    } else {
                        platform::copy_file_or_dir(&src, &target_dir)
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if cut {
                            this.explorer_clipboard = None;
                        }
                        this.toast_success(
                            if cut {
                                format!("已移动「{clipboard_name}」")
                            } else {
                                format!("已粘贴「{clipboard_name}」")
                            },
                            cx,
                        );
                        this.navigate_explorer_current(cx);
                    }
                    Err(err) => this.toast_error(format!("粘贴失败: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn explorer_toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let path = self.explorer.current_path.clone();
        if path.trim().is_empty() {
            self.toast_warning("此电脑不能收藏", cx);
            return;
        }
        let existing = self
            .favorites
            .iter()
            .any(|f| f.path.eq_ignore_ascii_case(&path));
        let result = if existing {
            self.storage.remove_favorite(&path)
        } else {
            let name = Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| path.clone());
            self.storage.add_favorite(&path, &name)
        };
        match result {
            Ok(()) => {
                self.favorites = self.storage.load_favorites().unwrap_or_default();
                self.toast_success(if existing { "已取消收藏" } else { "已收藏当前路径" }, cx);
            }
            Err(err) => self.toast_error(format!("收藏操作失败: {err}"), cx),
        }
    }

    pub(super) fn explorer_jump_favorite(&mut self, path: String, cx: &mut Context<Self>) {
        self.explorer_favorites_open = false;
        self.navigate_explorer(path, true, cx);
    }

    pub(super) fn explorer_remove_favorite(&mut self, path: String, cx: &mut Context<Self>) {
        match self.storage.remove_favorite(&path) {
            Ok(()) => {
                self.favorites = self.storage.load_favorites().unwrap_or_default();
                self.toast_success("已移除收藏", cx);
            }
            Err(err) => self.toast_error(format!("移除收藏失败: {err}"), cx),
        }
    }

    pub(super) fn explorer_calculate_size(&mut self, path: String, cx: &mut Context<Self>) {
        let storage = self.storage.clone();
        cx.spawn(async move |this, cx| {
            let path_for_size = path.clone();
            let result = cx
                .background_spawn(async move {
                    let size = platform::get_dir_size(Path::new(&path_for_size));
                    let _ = storage.save_folder_size(&path_for_size, size);
                    size
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.folder_sizes.insert(path.clone(), result);
                let mut updated = false;
                for entry in &mut this.explorer.entries {
                    if entry.path == path {
                        entry.size = result;
                        entry.dir_size_calculated = Some(true);
                        updated = true;
                    }
                }
                if updated {
                    this.toast_success(format!("文件夹大小: {}", format_size(result)), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn explorer_calculate_all_sizes(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        let mut dirs: Vec<String> = self
            .explorer
            .entries
            .iter()
            .filter(|entry| entry.is_dir() && !entry.is_reparse_point.unwrap_or(false))
            .map(|entry| entry.path.clone())
            .collect();
        dirs.sort();
        dirs.dedup();
        if dirs.is_empty() {
            self.toast_info("当前目录没有可计算的文件夹", cx);
            cx.notify();
            return;
        }
        self.toast_info(format!("正在计算 {} 个文件夹的大小…", dirs.len()), cx);
        let storage = self.storage.clone();
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_spawn(async move {
                    dirs.into_iter()
                        .map(|path| {
                            let size = platform::get_dir_size(Path::new(&path));
                            let _ = storage.save_folder_size(&path, size);
                            (path, size)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                for (path, size) in &results {
                    this.folder_sizes.insert(path.clone(), *size);
                    for entry in &mut this.explorer.entries {
                        if entry.path == *path {
                            entry.size = *size;
                            entry.dir_size_calculated = Some(true);
                        }
                    }
                }
                this.toast_success(
                    format!("已计算 {} 个文件夹的大小", results.len()),
                    cx,
                );
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn explorer_open_current_in_system(&mut self, cx: &mut Context<Self>) {
        let path = self.explorer.current_path.clone();
        if path.trim().is_empty() {
            self.toast_warning("请先进入一个目录", cx);
            return;
        }
        self.launch_path(path, None, None, cx);
    }

    pub(super) fn explorer_open_terminal_current(&mut self, cx: &mut Context<Self>) {
        let path = self.explorer.current_path.clone();
        if path.trim().is_empty() {
            self.toast_warning("请先进入一个目录", cx);
            return;
        }
        self.open_terminal_async(path, cx);
    }

    pub(super) fn explorer_toggle_sort(&mut self, sort: ExplorerSort, cx: &mut Context<Self>) {
        if self.explorer_sort == sort {
            self.explorer_sort_asc = !self.explorer_sort_asc;
        } else {
            self.explorer_sort = sort;
            self.explorer_sort_asc = true;
        }
        cx.notify();
    }
}

pub(super) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut index = 0usize;
    while value >= 1024.0 && index < UNITS.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{} {}", bytes, UNITS[index])
    } else {
        format!("{:.2} {}", value, UNITS[index])
    }
}

