//! Launching items, adding files, category CRUD and context-menu helpers.

use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{ClipboardItem, Context, Entity, Focusable, PathPromptOptions, Window, prelude::*};

use super::{ContextMenuState, ContextTarget, Modal, OopsLauncher, ToastKind};
use crate::input::TextInput;
use crate::model::{
    ALL_FILES, Category, FILE_EXPLORER, START_MENU, generate_id, normalize_path_key,
};
use crate::platform;

impl OopsLauncher {
    pub fn focus_initial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_root(window, cx);
    }

    pub(super) fn focus_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.root_focus.clone();
        window.focus(&handle, cx);
        cx.notify();
    }

    pub(super) fn defer_focus(
        &mut self,
        input: Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Two frames: first frame mounts the overlay/input, second focuses it.
        cx.on_next_frame(window, move |_this, window, cx| {
            cx.on_next_frame(window, move |_this, window, cx| {
                window.focus(&input.focus_handle(cx), cx);
            });
        });
    }

    // ---------------------------------------------------------------------
    // Search overlay
    // ---------------------------------------------------------------------

    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.settings_open = false;
        self.modal = None;
        self.search_open = true;
        self.search_selected = 0;
        self.last_search_query.clear();
        self.search_input
            .update(cx, |input, cx| input.set_content("", cx));
        self.defer_focus(self.search_input.clone(), window, cx);
        cx.notify();
    }

    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        self.search_selected = 0;
        self.search_input
            .update(cx, |input, cx| input.set_content("", cx));
        self.focus_root(window, cx);
    }

    pub(super) fn open_modal_with_input(
        &mut self,
        modal: Modal,
        input: Entity<TextInput>,
        content: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        input.update(cx, |input, cx| input.set_content(content.to_string(), cx));
        self.modal = Some(modal);
        self.defer_focus(input, window, cx);
        cx.notify();
    }

    // ---------------------------------------------------------------------
    // Context menus
    // ---------------------------------------------------------------------

    pub(super) fn open_context_menu(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        target: ContextTarget,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(ContextMenuState { position, target });
        cx.notify();
    }

    pub(super) fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    // ---------------------------------------------------------------------
    // Category switching + existence / start menu scans
    // ---------------------------------------------------------------------

    pub(super) fn switch_category(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        self.explorer_renaming = None;
        self.search_open = false;
        self.locating_file_id = None;
        self.locate_seq = self.locate_seq.wrapping_add(1);
        let changed = self.state.current_category != id;
        self.state.current_category = id.clone();
        if changed {
            self.save_state(cx);
        }
        if id == FILE_EXPLORER {
            self.navigate_explorer(self.explorer.current_path.clone(), false, cx);
        }
        if id == START_MENU && self.start_menu_files().is_empty() && !self.refreshing_start_menu {
            self.refresh_start_menu(cx);
        }
        self.check_current_existence(cx);
        self.focus_root(window, cx);
        cx.notify();
    }

    pub(super) fn check_current_existence(&mut self, cx: &mut Context<Self>) {
        let mut seen = HashSet::new();
        let paths: Vec<String> = self
            .current_category_files()
            .into_iter()
            .map(|f| f.path)
            .filter(|p| !p.is_empty() && seen.insert(normalize_path_key(p)))
            .collect();
        if paths.is_empty() {
            return;
        }
        self.existence_gen = self.existence_gen.wrapping_add(1);
        let generation = self.existence_gen;
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_spawn(async move {
                    paths
                        .into_iter()
                        .map(|path| {
                            let exists = platform::check_path_exists(&path);
                            (normalize_path_key(&path), exists)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.existence_gen != generation {
                    return;
                }
                let map: std::collections::HashMap<String, bool> =
                    results.into_iter().collect();
                for file in &mut this.files {
                    if let Some(exists) = map.get(&normalize_path_key(&file.path)) {
                        file.exists = *exists;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_start_menu(&mut self, cx: &mut Context<Self>) {
        if self.refreshing_start_menu {
            return;
        }
        self.refreshing_start_menu = true;
        self.show_toast("正在扫描开始菜单…", ToastKind::Info, cx);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { platform::scan_start_menu_programs() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing_start_menu = false;
                match result {
                    Ok(mut programs) => {
                        let count = programs.len();
                        this.files.retain(|f| f.category_id() != START_MENU);
                        for program in &mut programs {
                            program.category = Some(START_MENU.to_string());
                            program.exists = true;
                            if program.id.is_empty() {
                                program.id = generate_id();
                            }
                        }
                        this.files.extend(programs);
                        this.save_files(cx);
                        this.show_toast(
                            format!("开始菜单扫描完成，共发现 {count} 个程序"),
                            ToastKind::Success,
                            cx,
                        );
                    }
                    Err(err) => {
                        this.toast_error(format!("扫描开始菜单失败: {err}"), cx);
                    }
                }
                this.check_current_existence(cx);
                cx.notify();
            });
        })
        .detach();
    }

    // ---------------------------------------------------------------------
    // Adding files
    // ---------------------------------------------------------------------

    pub(super) fn spawn_pick_paths(&mut self, directories: bool, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: true,
            prompt: Some(if directories {
                "选择要添加的文件夹".into()
            } else {
                "选择要添加的文件".into()
            }),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && !paths.is_empty()
            {
                let paths: Vec<String> = paths
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                let _ = this.update(cx, |this, cx| {
                    this.add_paths(paths, None, cx);
                });
            }
        })
        .detach();
    }

    pub(super) fn handle_external_drop(
        &mut self,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.drag_over = false;
        if !paths.is_empty() {
            self.add_paths(paths, None, cx);
        }
        cx.notify();
    }

    pub(super) fn add_paths(
        &mut self,
        paths: Vec<String>,
        target_category: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let target = match target_category {
            Some(target) if self.is_custom_category(&target) => target,
            Some(_) => {
                self.toast_warning("不能直接添加到特殊分类", cx);
                return;
            }
            None => match crate::storage::default_target_category(
                &self.state.current_category,
                &self.categories,
            ) {
                Some(target) => target,
                None => {
                    self.toast_warning("请先创建一个分类再添加文件", cx);
                    return;
                }
            },
        };
        let target_label = self.category_name(&target);

        cx.spawn(async move |this, cx| {
            let items = cx
                .background_spawn(async move {
                    paths
                        .into_iter()
                        .map(|path| {
                            let result = platform::get_file_info(&path);
                            (result, path)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let mut existing_keys: HashSet<(String, String)> = this
                    .files
                    .iter()
                    .filter(|f| f.category_id() == target)
                    .map(|f| {
                        (
                            normalize_path_key(&f.path),
                            f.args_str().to_string(),
                        )
                    })
                    .collect();
                let mut added = 0usize;
                let mut existing = 0usize;
                let mut failed = 0usize;
                let now = now_ms();
                for (result, requested) in items {
                    match result {
                        Ok(mut info) => {
                            let key = (
                                normalize_path_key(&info.path),
                                info.args_str().to_string(),
                            );
                            if !existing_keys.insert(key) {
                                existing += 1;
                                continue;
                            }
                            info.id = generate_id();
                            info.category = Some(target.clone());
                            if info.display_name.trim().is_empty() {
                                info.display_name = info.name.clone();
                            }
                            info.notes = None;
                            info.is_pinned = Some(false);
                            info.open_count = Some(0);
                            info.last_opened = None;
                            info.created_at = Some(now);
                            info.modified_at = Some(now);
                            info.exists = true;
                            this.files.push(info);
                            added += 1;
                        }
                        Err(err) => {
                            failed += 1;
                            eprintln!("[add] {requested}: {err}");
                        }
                    }
                }
                if added > 0 {
                    this.save_files(cx);
                }
                if added > 0 {
                    let mut msg = format!("已添加 {added} 个启动项到「{target_label}」");
                    if existing > 0 {
                        msg.push_str(&format!("，{existing} 个已存在"));
                    }
                    if failed > 0 {
                        msg.push_str(&format!("，{failed} 个失败"));
                    }
                    let kind = if failed > 0 || existing > 0 {
                        ToastKind::Warning
                    } else {
                        ToastKind::Success
                    };
                    this.show_toast(msg, kind, cx);
                } else if failed > 0 {
                    this.toast_error(format!("{failed} 个文件添加失败"), cx);
                } else if existing > 0 {
                    this.toast_warning("所选项目已存在于该分类", cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---------------------------------------------------------------------
    // Launching + opening
    // ---------------------------------------------------------------------

    pub(super) fn launch_path(
        &mut self,
        path: String,
        args: Option<String>,
        count_file_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if path.trim().is_empty() {
            self.toast_warning("路径为空", cx);
            return;
        }
        let hide_after = self.settings.general.hide_after_launch;
        cx.spawn(async move |this, cx| {
            let p = path.clone();
            let a = args.clone();
            let result = cx
                .background_spawn(async move { platform::open_path(&p, a.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(id) = count_file_id {
                            this.increment_open(&id, &path);
                            this.save_files(cx);
                        }
                        if hide_after {
                            platform::hide_hwnd(this.hwnd);
                        }
                    }
                    Err(err) => {
                        this.toast_error(format!("打开失败: {err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_library_file(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(file) = self.file_by_id(id).cloned() else {
            return;
        };
        self.launch_path(file.path, file.args, Some(file.id), cx);
    }

    fn increment_open(&mut self, id: &str, path: &str) {
        let target_key = normalize_path_key(path);
        let now = now_ms();
        for file in &mut self.files {
            if file.id == id || normalize_path_key(&file.path) == target_key {
                file.open_count = Some(file.open_count() + 1);
                file.last_opened = Some(now);
            }
        }
        for fav in &mut self.favorites {
            if normalize_path_key(&fav.path) == target_key {
                fav.open_count += 1;
            }
        }
    }

    pub(super) fn open_explorer_item(&mut self, path: &str, is_dir: bool, cx: &mut Context<Self>) {
        if is_dir {
            self.navigate_explorer(path.to_string(), true, cx);
        } else {
            self.launch_path(path.to_string(), None, None, cx);
        }
    }

    pub(super) fn copy_text(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toast_success("已复制到剪贴板", cx);
    }

    pub(super) fn open_location_async(&mut self, path: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::open_file_location(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.toast_error(format!("窗口打开失败: {err}"), cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn open_terminal_async(&mut self, path: String, cx: &mut Context<Self>) {
        if let Some(app_id) = platform::apps_folder_app_id(&path) {
            let _ = app_id;
            self.toast_warning("打包应用没有可用的终端目录", cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::open_terminal(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.toast_error(format!("在终端打开失败: {err}"), cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn open_with_async(&mut self, path: String, cx: &mut Context<Self>) {
        if platform::apps_folder_app_id(&path).is_some() {
            self.toast_warning("打包应用不支持打开方式对话框", cx);
            return;
        }
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { platform::open_with_dialog(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.toast_error(format!("打开方式失败: {err}"), cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn reveal_in_explorer(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if platform::apps_folder_app_id(path).is_some() {
            self.open_location_async(path.to_string(), cx);
            return;
        }
        let target = Path::new(path);
        let parent = target
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let parent = if parent.ends_with(':') {
            format!("{parent}\\")
        } else if parent.is_empty() {
            String::new()
        } else {
            parent
        };
        self.explorer_highlight = Some(path.to_string());
        self.focus_root(window, cx);
        self.switch_category(FILE_EXPLORER.to_string(), window, cx);
        self.navigate_explorer(parent, true, cx);
    }

    // ---------------------------------------------------------------------
    // Library item mutations
    // ---------------------------------------------------------------------

    pub(super) fn choose_sort_method(&mut self, method: &str, cx: &mut Context<Self>) {
        if self.state.sort_method == method {
            self.state.sort_order = if self.state.sort_order == "asc" {
                "desc".to_string()
            } else {
                "asc".to_string()
            };
        } else {
            self.state.sort_method = method.to_string();
            self.state.sort_order = "asc".to_string();
        }
        self.save_state(cx);
        self.context_menu = None;
        cx.notify();
    }

    pub(super) fn choose_classify_method(&mut self, method: &str, cx: &mut Context<Self>) {
        self.state.classify_method = match method {
            "type" | "letter" => method.to_string(),
            _ => "none".to_string(),
        };
        self.save_state(cx);
        self.context_menu = None;
        cx.notify();
    }

    pub(super) fn locate_file(&mut self, file_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.file_by_id(file_id).cloned() else {
            return;
        };
        let category = file.category_id().to_string();
        self.context_menu = None;
        if self.search_open {
            self.close_search(window, cx);
        }
        if category == START_MENU || self.is_custom_category(&category) {
            self.switch_category(category.clone(), window, cx);
        } else {
            self.focus_root(window, cx);
        }
        if self.state.current_category != category {
            return;
        }

        // Scroll to the section containing the item, then flash-highlight the
        // exact card so the located entry is easy to spot (1600 ms).
        let (pinned, groups) = self.visible_sections();
        let mut child_index = 0usize;
        let mut found = false;
        if !pinned.is_empty() {
            if pinned.iter().any(|entry| entry.id == file_id) {
                self.content_scroll.scroll_to_item(0);
                found = true;
            }
            child_index += 1;
        }
        if !found {
            for group in groups {
                if group.files.is_empty() {
                    continue;
                }
                if group.files.iter().any(|entry| entry.id == file_id) {
                    self.content_scroll.scroll_to_item(child_index);
                    break;
                }
                child_index += 1;
            }
        }

        self.locate_seq = self.locate_seq.wrapping_add(1);
        let seq = self.locate_seq;
        self.locating_file_id = Some(file_id.to_string());
        let target_id = file_id.to_string();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.locate_seq == seq
                    && this.locating_file_id.as_deref() == Some(target_id.as_str())
                {
                    this.locating_file_id = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn toggle_pin(&mut self, file_id: &str, cx: &mut Context<Self>) {
        if !self.is_custom_category(&self.state.current_category) {
            self.toast_warning("特殊分类中的项目不支持置顶", cx);
            return;
        }
        let Some(index) = self.files.iter().position(|f| f.id == file_id) else {
            return;
        };
        let pinned = !self.files[index].is_pinned();
        self.files[index].is_pinned = Some(pinned);
        self.save_files(cx);
        self.toast_success(if pinned { "已置顶" } else { "已取消置顶" }, cx);
    }

    pub(super) fn remove_library_file(&mut self, file_id: &str, cx: &mut Context<Self>) {
        if !self.is_custom_category(&self.state.current_category) {
            self.toast_warning("特殊分类中的项目不能直接移除", cx);
            return;
        }
        let before = self.files.len();
        self.files.retain(|f| f.id != file_id);
        if self.files.len() != before {
            self.save_files(cx);
            self.toast_success("已从启动器移除", cx);
        }
        cx.notify();
    }

    pub(super) fn copy_file_to_category(
        &mut self,
        file_id: &str,
        target_id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_custom_category(target_id) {
            self.toast_warning("不能直接复制到特殊分类", cx);
            return false;
        }
        let Some(source) = self.file_by_id(file_id).cloned() else {
            return false;
        };
        if source.category_id() == target_id {
            self.toast_warning("不能添加到当前分类", cx);
            return false;
        }
        let key = (
            normalize_path_key(&source.path),
            source.args_str().to_string(),
        );
        if self
            .files
            .iter()
            .filter(|f| f.category_id() == target_id)
            .any(|f| (normalize_path_key(&f.path), f.args_str().to_string()) == key)
        {
            self.toast_warning("文件已存在于目标分类中", cx);
            return false;
        }
        let now = now_ms();
        let mut copy = source;
        copy.id = generate_id();
        copy.category = Some(target_id.to_string());
        copy.open_count = Some(0);
        copy.last_opened = None;
        copy.created_at = Some(now);
        copy.modified_at = Some(now);
        copy.is_pinned = Some(false);
        self.files.push(copy);
        self.save_files(cx);
        let name = self.category_name(target_id);
        self.toast_success(format!("已复制到「{name}」"), cx);
        true
    }

    pub(super) fn move_file_to_category(
        &mut self,
        file_id: &str,
        target_id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_custom_category(target_id) {
            self.toast_warning("不能移动到特殊分类", cx);
            return false;
        }
        let Some(source) = self.file_by_id(file_id).cloned() else {
            return false;
        };
        if !self.is_custom_category(source.category_id()) {
            self.toast_warning("特殊分类中的项目只能复制", cx);
            return false;
        }
        if source.category_id() == target_id {
            self.toast_warning("文件已在当前分类中", cx);
            return false;
        }
        let key = (
            normalize_path_key(&source.path),
            source.args_str().to_string(),
        );
        if self
            .files
            .iter()
            .filter(|f| f.category_id() == target_id)
            .any(|f| (normalize_path_key(&f.path), f.args_str().to_string()) == key)
        {
            self.toast_warning("文件已存在于目标分类中", cx);
            return false;
        }
        if let Some(file) = self.files.iter_mut().find(|f| f.id == file_id) {
            file.category = Some(target_id.to_string());
            file.modified_at = Some(now_ms());
        }
        self.save_files(cx);
        let name = self.category_name(target_id);
        self.toast_success(format!("已移动到「{name}」"), cx);
        true
    }

    // ---------------------------------------------------------------------
    // Category CRUD
    // ---------------------------------------------------------------------

    pub(super) fn add_category_impl(&mut self, raw_name: &str, cx: &mut Context<Self>) -> bool {
        let name = raw_name.trim();
        if name.is_empty() {
            self.toast_warning("分类名称不能为空", cx);
            return false;
        }
        if self
            .categories
            .iter()
            .any(|c| c.name.to_lowercase() == name.to_lowercase())
        {
            self.toast_warning(format!("分类「{name}」已存在"), cx);
            return false;
        }
        let order = self.categories.len() as i32;
        self.categories.push(Category {
            id: generate_id(),
            name: name.to_string(),
            parent_id: None,
            icon: None,
            sort_order: order,
        });
        self.save_categories(cx);
        self.toast_success(format!("已添加分类「{name}」"), cx);
        true
    }

    pub(super) fn rename_category_impl(
        &mut self,
        id: &str,
        raw_name: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let name = raw_name.trim();
        if name.is_empty() {
            self.toast_warning("分类名称不能为空", cx);
            return false;
        }
        if self
            .categories
            .iter()
            .any(|c| c.id != id && c.name.to_lowercase() == name.to_lowercase())
        {
            self.toast_warning(format!("分类「{name}」已存在"), cx);
            return false;
        }
        let Some(category) = self.categories.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        category.name = name.to_string();
        self.save_categories(cx);
        self.toast_success(format!("已重命名为「{name}」"), cx);
        true
    }

    pub(super) fn delete_category_impl(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.categories.len() <= 1 {
            self.toast_warning("必须保留至少一个分类", cx);
            return;
        }
        let Some(index) = self.categories.iter().position(|c| c.id == id) else {
            return;
        };
        let removed = self.categories.remove(index);
        self.categories
            .iter_mut()
            .enumerate()
            .for_each(|(i, c)| c.sort_order = i as i32);
        self.files.retain(|f| f.category_id() != id);
        if self.state.current_category == id {
            self.state.current_category = ALL_FILES.to_string();
        }
        self.save_categories(cx);
        self.save_files(cx);
        self.save_state(cx);
        self.toast_success(format!("已删除分类「{}」", removed.name), cx);
        cx.notify();
    }

    pub(super) fn move_category(&mut self, id: &str, delta: i32, cx: &mut Context<Self>) {
        let Some(index) = self.categories.iter().position(|c| c.id == id) else {
            return;
        };
        let target = index as i32 + delta;
        if target < 0 || target >= self.categories.len() as i32 {
            return;
        }
        let target = target as usize;
        self.categories.swap(index, target);
        for (i, category) in self.categories.iter_mut().enumerate() {
            category.sort_order = i as i32;
        }
        self.save_categories(cx);
        cx.notify();
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
