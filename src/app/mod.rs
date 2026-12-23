//! OopsLauncher application state, data selectors and GPUI view modules.
//!
//! Layout:
//! - `mod.rs`: state, selectors/sorting/search, persistence, icon queue, startup
//! - `actions.rs`: mutations (open/copy/move/category/modal/explorer/settings) + key handling
//! - `titlebar.rs` / `sidebar.rs` / `library.rs` / `explorer.rs` / `overlays.rs` / `shell.rs`: views
//! - `tests.rs`: pure state/selector tests

mod actions;
mod context_menu;
mod dialogs;
mod drag;
mod explorer;
mod explorer_actions;
mod keyboard;
mod library;
mod modals;
mod overlays;
mod settings;
mod settings_actions;
mod shell;
mod sidebar;
mod titlebar;
mod update;
mod widgets;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gpui::{
    Context, Entity, FocusHandle, Image, ImageFormat, Pixels, Point, ScrollHandle, Subscription,
    px, prelude::*,
};

use crate::input::TextInput;
use crate::model::{
    ALL_FILES, Category, FILE_EXPLORER, Favorite, FileInfo, LauncherState, START_MENU, Settings,
    is_uninstall_entry, normalize_path_key,
};
use crate::storage::Storage;
use crate::theme::{InputPalette, Theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SettingsTab {
    General,
    Appearance,
    Shortcuts,
    Update,
    About,
}

impl SettingsTab {
    pub(super) const ALL: [SettingsTab; 5] = [
        SettingsTab::General,
        SettingsTab::Appearance,
        SettingsTab::Shortcuts,
        SettingsTab::Update,
        SettingsTab::About,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "常规",
            SettingsTab::Appearance => "外观",
            SettingsTab::Shortcuts => "快捷键",
            SettingsTab::Update => "更新",
            SettingsTab::About => "关于",
        }
    }

    pub(super) fn glyph(self) -> &'static str {
        match self {
            SettingsTab::General => "⚙",
            SettingsTab::Appearance => "🎨",
            SettingsTab::Shortcuts => "⌨",
            SettingsTab::Update => "⬇",
            SettingsTab::About => "ℹ",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone)]
pub(super) struct Toast {
    pub id: u64,
    pub message: String,
    pub kind: ToastKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CategoryActionKind {
    Copy,
    Move,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ExplorerCreateKind {
    File,
    Folder,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ExplorerSort {
    Name,
    Modified,
    Size,
    Kind,
}

#[derive(Clone)]
pub(super) enum Modal {
    EditInfo {
        file_id: String,
    },
    CategoryPrompt {
        rename_id: Option<String>,
    },
    ConfirmDeleteCategory {
        id: String,
        name: String,
    },
    ConfirmDeleteExplorer {
        path: String,
        name: String,
    },
    CategoryPicker {
        source_file_id: Option<String>,
        source_path: Option<String>,
        mode: CategoryActionKind,
    },
    CreateExplorerItem {
        kind: ExplorerCreateKind,
        parent: String,
    },
}

#[derive(Clone)]
pub(super) enum ContextTarget {
    LibraryItem {
        file_id: String,
    },
    ExplorerItem {
        path: String,
        is_dir: bool,
    },
    ExplorerEmpty,
    LibraryEmpty,
    SidebarCategory {
        id: String,
    },
    SidebarEmpty,
    SearchResult {
        file_id: String,
    },
    ToolbarSort,
    ToolbarClassify,
}

#[derive(Clone)]
pub(super) struct ContextMenuState {
    pub position: Point<Pixels>,
    pub target: ContextTarget,
}

#[derive(Clone)]
pub(super) struct SearchHit {
    pub file: FileInfo,
    pub reason: &'static str,
    pub category_name: String,
}

#[derive(Clone)]
pub(super) struct LibraryGroup {
    pub label: Option<String>,
    pub files: Vec<FileInfo>,
}

pub(super) struct ExplorerState {
    pub current_path: String,
    pub entries: Vec<FileInfo>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub(super) struct ExplorerClipboard {
    pub path: String,
    pub name: String,
    pub cut: bool,
}

pub struct OopsLauncher {
    pub(super) storage: Storage,
    pub(super) hwnd: isize,
    pub(super) root_focus: FocusHandle,
    pub(super) logo: Arc<Image>,

    pub(super) files: Vec<FileInfo>,
    pub(super) categories: Vec<Category>,
    pub(super) settings: Settings,
    pub(super) state: LauncherState,
    pub(super) favorites: Vec<Favorite>,
    pub(super) folder_sizes: HashMap<String, u64>,

    pub(super) search_input: Entity<TextInput>,
    pub(super) dialog_input: Entity<TextInput>,
    pub(super) edit_display_input: Entity<TextInput>,
    pub(super) edit_args_input: Entity<TextInput>,
    pub(super) edit_notes_input: Entity<TextInput>,
    pub(super) address_input: Entity<TextInput>,
    pub(super) rename_input: Entity<TextInput>,

    pub(super) search_open: bool,
    pub(super) search_selected: usize,
    pub(super) last_search_query: String,
    pub(super) settings_open: bool,
    pub(super) settings_tab: SettingsTab,
    pub(super) modal: Option<Modal>,
    pub(super) context_menu: Option<ContextMenuState>,

    pub(super) explorer: ExplorerState,
    pub(super) explorer_history: Vec<String>,
    pub(super) explorer_history_idx: usize,
    pub(super) explorer_reload_gen: u64,
    pub(super) explorer_selected: Option<String>,
    pub(super) explorer_renaming: Option<String>,
    pub(super) explorer_clipboard: Option<ExplorerClipboard>,
    pub(super) explorer_sort: ExplorerSort,
    pub(super) explorer_sort_asc: bool,
    pub(super) explorer_view_grid: bool,
    pub(super) explorer_favorites_open: bool,
    pub(super) explorer_highlight: Option<String>,

    pub(super) icon_cache: HashMap<String, Arc<Image>>,
    pub(super) icon_pending: HashSet<String>,
    pub(super) icon_failed: HashSet<String>,
    pub(super) icon_queue: Vec<String>,
    pub(super) icon_batch_active: bool,

    pub(super) toast: Option<Toast>,
    pub(super) toast_seq: u64,
    pub(super) locating_file_id: Option<String>,
    pub(super) locate_seq: u64,
    pub(super) drag_over: bool,
    pub(super) refreshing_start_menu: bool,
    pub(super) existence_gen: u64,
    pub(super) autostart_task_present: bool,
    pub(super) force_exit: bool,
    pub(super) update_stage: update::UpdateStage,
    pub(super) update_cancel: Option<Arc<AtomicBool>>,
    pub(super) update_generation: u64,
    pub(super) update_apply_error: Option<String>,
    pub(super) hotkey_seen: [u64; 3],
    pub(super) hotkey_errors: Vec<String>,
    pub(super) content_scroll: ScrollHandle,
    pub(super) sidebar_scroll: ScrollHandle,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl OopsLauncher {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let storage = Storage::discover();
        if let Err(err) = storage.init() {
            eprintln!("[storage] init failed: {err}");
        }
        let settings = storage.load_settings().sanitize();
        let mut categories = storage.load_categories().unwrap_or_else(|err| {
            eprintln!("[storage] load categories failed: {err}");
            Vec::new()
        });
        crate::storage::ensure_default_category(&mut categories);
        for (index, category) in categories.iter_mut().enumerate() {
            category.sort_order = index as i32;
        }
        let files = storage.load_files().unwrap_or_else(|err| {
            eprintln!("[storage] load files failed: {err}");
            Vec::new()
        });
        let state = storage.load_state();
        let favorites = storage.load_favorites().unwrap_or_default();
        let folder_sizes = storage.load_folder_sizes();
        let theme = Theme::from_settings(&settings);
        let palette = theme.input_palette();

        let root_focus = cx.focus_handle();
        let logo = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../assets/icon.png").to_vec(),
        ));

        let search_input = cx.new(|cx| {
            TextInput::new("搜索所有分类下的文件…", "", cx)
                .with_palette(palette)
                .with_height(px(30.))
                .with_font_size(px(17.))
                .with_padding_x(px(2.))
                .bordered(false)
        });
        let dialog_input = cx.new(|cx| TextInput::new("", "", cx).with_palette(palette));
        let edit_display_input =
            cx.new(|cx| TextInput::new("显示名称", "", cx).with_palette(palette));
        let edit_args_input =
            cx.new(|cx| TextInput::new("启动参数", "", cx).with_palette(palette));
        let edit_notes_input = cx.new(|cx| TextInput::new("备注", "", cx).with_palette(palette));
        let address_input = cx.new(|cx| {
            TextInput::new("输入路径后回车", "", cx)
                .with_palette(palette)
                .with_height(px(28.))
                .with_font_size(px(12.))
                .with_padding_x(px(6.))
                .bordered(false)
        });
        let rename_input = cx.new(|cx| {
            TextInput::new("新名称", "", cx)
                .with_palette(palette)
                .with_height(px(24.))
                .with_font_size(px(13.))
                .with_padding_x(px(4.))
        });

        let mut launcher = Self {
            storage,
            hwnd: 0,
            root_focus,
            logo,
            files,
            categories,
            settings,
            state,
            favorites,
            folder_sizes,
            search_input: search_input.clone(),
            dialog_input,
            edit_display_input,
            edit_args_input,
            edit_notes_input,
            address_input,
            rename_input,
            search_open: false,
            search_selected: 0,
            last_search_query: String::new(),
            settings_open: false,
            settings_tab: SettingsTab::General,
            modal: None,
            context_menu: None,
            explorer: ExplorerState {
                current_path: String::new(),
                entries: Vec::new(),
                loading: false,
                error: None,
            },
            explorer_history: Vec::new(),
            explorer_history_idx: 0,
            explorer_reload_gen: 0,
            explorer_selected: None,
            explorer_renaming: None,
            explorer_clipboard: None,
            explorer_sort: ExplorerSort::Name,
            explorer_sort_asc: true,
            explorer_view_grid: false,
            explorer_favorites_open: false,
            explorer_highlight: None,
            icon_cache: HashMap::new(),
            icon_pending: HashSet::new(),
            icon_failed: HashSet::new(),
            icon_queue: Vec::new(),
            icon_batch_active: false,
            toast: None,
            toast_seq: 0,
            locating_file_id: None,
            locate_seq: 0,
            drag_over: false,
            refreshing_start_menu: false,
            existence_gen: 0,
            autostart_task_present: false,
            force_exit: false,
            update_stage: update::UpdateStage::default(),
            update_cancel: None,
            update_generation: 0,
            update_apply_error: crate::updater::take_apply_error(),
            hotkey_seen: [0; 3],
            hotkey_errors: Vec::new(),
            content_scroll: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            _subscriptions: Vec::new(),
        };

        // Keep persisted explorer path and ensure the current category exists.
        let explorer_path = launcher
            .state
            .explorer_path
            .clone()
            .unwrap_or_default();
        launcher.explorer.current_path = explorer_path.clone();
        launcher.explorer_history = vec![explorer_path];
        launcher.explorer_history_idx = 0;
        if launcher.state.current_category != ALL_FILES
            && launcher.state.current_category != FILE_EXPLORER
            && launcher.state.current_category != START_MENU
            && !launcher
                .categories
                .iter()
                .any(|c| c.id == launcher.state.current_category)
        {
            launcher.state.current_category = ALL_FILES.to_string();
        }

        let search_sub = cx.observe(&search_input, |this, input, cx| {
            let query = input.read(cx).content().to_string();
            if query != this.last_search_query {
                this.last_search_query = query;
                this.search_selected = 0;
                cx.notify();
            }
        });
        launcher._subscriptions.push(search_sub);
        launcher
    }

    pub fn set_window_handle(&mut self, hwnd: isize) {
        self.hwnd = hwnd;
    }

    pub(super) fn theme(&self) -> Theme {
        Theme::from_settings(&self.settings)
    }

    pub(super) fn input_palette(&self) -> InputPalette {
        self.theme().input_palette()
    }

    pub(super) fn refresh_theme_inputs(&mut self, cx: &mut Context<Self>) {
        let palette = self.input_palette();
        for input in [
            &self.search_input,
            &self.dialog_input,
            &self.edit_display_input,
            &self.edit_args_input,
            &self.edit_notes_input,
            &self.address_input,
            &self.rename_input,
        ] {
            input.update(cx, |input, cx| input.set_palette(palette, cx));
        }
    }

    /// Called once after the view is mounted in its window.
    pub fn startup(&mut self, cx: &mut Context<Self>) {
        crate::tray::spawn(self.hwnd);
        if self.settings.general.hide_taskbar {
            let _ = crate::platform::set_skip_taskbar(self.hwnd, true);
        }
        if self.settings.appearance.transparency < 0.999 {
            crate::platform::set_window_opacity(self.hwnd, self.settings.appearance.transparency);
        }
        let start_explorer = self.state.current_category == FILE_EXPLORER;
        let initial_explorer_path = self.explorer.current_path.clone();
        if start_explorer {
            self.navigate_explorer(initial_explorer_path, false, cx);
        }
        if self.state.current_category == START_MENU && self.start_menu_files().is_empty() {
            self.refresh_start_menu(cx);
        }
        self.check_current_existence(cx);
        self.sync_autostart_at_startup(cx);
        self.apply_hotkeys(cx);
        self.spawn_hotkey_poll(cx);
        self.start_update_check(false, cx);
    }

    /// Keep the logon scheduled task consistent with settings: re-register
    /// when enabled (updating the executable path/args and clearing the legacy
    /// Run entry), disable when the setting is off, mirroring the Tauri app.
    pub(super) fn sync_autostart_at_startup(&mut self, cx: &mut Context<Self>) {
        let auto_start = self.settings.general.auto_start;
        let args = self.autostart_args();
        let isolated = std::env::var("OOPSLAUNCHER_DATA_DIR")
            .is_ok_and(|dir| !dir.trim().is_empty());
        cx.spawn(async move |this, cx| {
            let enabled = cx
                .background_spawn(async move {
                    // Isolated test/profile directories must not rewrite the
                    // machine's real logon task (same per-user task name).
                    if !isolated {
                        if auto_start {
                            let _ = crate::platform::autostart_enable(&args);
                        } else if crate::platform::autostart_is_enabled() {
                            let _ = crate::platform::autostart_disable();
                        }
                    }
                    crate::platform::autostart_is_enabled()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.autostart_task_present = enabled;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn spawn_autostart_state_probe(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let enabled = cx
                .background_spawn(async { crate::platform::autostart_is_enabled() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.autostart_task_present = enabled;
                cx.notify();
            });
        })
        .detach();
    }

    // ---------------------------------------------------------------------
    // Persistence helpers
    // ---------------------------------------------------------------------

    pub(super) fn save_files(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.storage.save_files(&self.files) {
            self.toast_error(format!("保存启动项失败: {err}"), cx);
        }
    }

    pub(super) fn save_categories(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.storage.save_categories(&self.categories) {
            self.toast_error(format!("保存分类失败: {err}"), cx);
        }
    }

    pub(super) fn save_state(&mut self, cx: &mut Context<Self>) {
        self.state.explorer_path = Some(self.explorer.current_path.clone());
        if let Err(err) = self.storage.save_state(&self.state) {
            self.toast_error(format!("保存界面状态失败: {err}"), cx);
        }
    }

    pub(super) fn save_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.storage.save_settings(&self.settings) {
            self.toast_error(format!("保存设置失败: {err}"), cx);
        }
    }

    pub(super) fn persist_all(&mut self) {
        self.state.explorer_path = Some(self.explorer.current_path.clone());
        let _ = self.storage.save_settings(&self.settings);
        let _ = self.storage.save_state(&self.state);
        let _ = self.storage.save_files(&self.files);
        let _ = self.storage.save_categories(&self.categories);
    }

    pub(super) fn category_name(&self, id: &str) -> String {
        match id {
            ALL_FILES => "全部文件".to_string(),
            FILE_EXPLORER => "资源管理器".to_string(),
            START_MENU => "开始菜单".to_string(),
            other => self
                .categories
                .iter()
                .find(|c| c.id == other)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| other.to_string()),
        }
    }

    pub(super) fn is_custom_category(&self, id: &str) -> bool {
        self.categories.iter().any(|c| c.id == id)
    }

    pub(super) fn current_title(&self) -> String {
        self.category_name(&self.state.current_category)
    }

    pub(super) fn start_menu_files(&self) -> Vec<FileInfo> {
        self.files
            .iter()
            .filter(|f| f.category_id() == START_MENU)
            .cloned()
            .collect()
    }

    pub(super) fn file_by_id(&self, id: &str) -> Option<&FileInfo> {
        self.files.iter().find(|f| f.id == id)
    }

    // ---------------------------------------------------------------------
    // Selectors / sorting / search
    // ---------------------------------------------------------------------

    /// Files in the active category view. `all_files` aggregates every custom
    /// category (excluding Start Menu) and dedupes by path like the original
    /// launcher; pinned items win, then higher open counts.
    pub(super) fn current_category_files(&self) -> Vec<FileInfo> {
        let current = self.state.current_category.as_str();
        if current == ALL_FILES {
            let mut dedup: HashMap<String, FileInfo> = HashMap::new();
            let mut order: Vec<String> = Vec::new();
            for file in &self.files {
                if file.category_id() == START_MENU {
                    continue;
                }
                let key = normalize_path_key(&file.path);
                if key.is_empty() {
                    continue;
                }
                match dedup.get(&key) {
                    None => {
                        order.push(key.clone());
                        dedup.insert(key, file.clone());
                    }
                    Some(existing) => {
                        let prefer = (file.is_pinned() && !existing.is_pinned())
                            || (file.is_pinned() == existing.is_pinned()
                                && file.open_count() > existing.open_count());
                        if prefer {
                            dedup.insert(key, file.clone());
                        }
                    }
                }
            }
            return order
                .into_iter()
                .filter_map(|key| dedup.remove(&key))
                .collect();
        }
        self.files
            .iter()
            .filter(|file| {
                if file.category_id() != current {
                    return false;
                }
                if current == START_MENU {
                    let lower_name = file.title().to_lowercase();
                    let lower_path = file.path.to_lowercase();
                    if is_uninstall_entry(&lower_name)
                        || is_uninstall_entry(&lower_path)
                        || is_uninstall_entry(&file.name.to_lowercase())
                    {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect()
    }

    pub(super) fn file_kind(file: &FileInfo) -> String {
        if !file.kind.is_empty() {
            return file.kind.to_lowercase();
        }
        file.name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_lowercase())
            .unwrap_or_default()
    }

    fn letter_rank(file: &FileInfo) -> (u8, char) {
        let name = file.title().trim();
        let first = name.chars().next().map(|c| c.to_ascii_uppercase());
        match first {
            Some(c) if c.is_ascii_uppercase() => (0, c),
            _ => (1, '#'),
        }
    }

    /// Sort according to pinned/classify/sort method + order (mirrors the Vue
    /// `sortFiles` comparator: classify key is ascending, the chosen sort key
    /// respects `sort_order`).
    pub(super) fn sort_files(&self, files: &mut [FileInfo]) {
        let classify = self.state.classify_method.clone();
        let method = self.state.sort_method.clone();
        let desc = self.state.sort_order == "desc";
        files.sort_by(|a, b| {
            let pin = b.is_pinned().cmp(&a.is_pinned());
            if pin != std::cmp::Ordering::Equal {
                return pin;
            }
            if classify == "type" {
                let cmp = Self::file_kind(a).cmp(&Self::file_kind(b));
                if cmp != std::cmp::Ordering::Equal {
                    return cmp;
                }
            } else if classify == "letter" {
                let cmp = Self::letter_rank(a).cmp(&Self::letter_rank(b));
                if cmp != std::cmp::Ordering::Equal {
                    return cmp;
                }
            }
            let main = match method.as_str() {
                "name" => a
                    .title()
                    .to_lowercase()
                    .cmp(&b.title().to_lowercase()),
                "created_at" => a.created().cmp(&b.created()),
                _ => a.open_count().cmp(&b.open_count()),
            };
            let main = if desc { main.reverse() } else { main };
            if main != std::cmp::Ordering::Equal {
                return main;
            }
            a.title()
                .to_lowercase()
                .cmp(&b.title().to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    /// Pinned items + grouped non-pinned items for the active library view.
    pub(super) fn visible_sections(&self) -> (Vec<FileInfo>, Vec<LibraryGroup>) {
        let all = self.current_category_files();
        let mut pinned: Vec<FileInfo> = all.iter().filter(|f| f.is_pinned()).cloned().collect();
        self.sort_files(&mut pinned);
        let unpinned: Vec<FileInfo> = all.into_iter().filter(|f| !f.is_pinned()).collect();

        let classify = self.state.classify_method.as_str();
        if classify == "none" {
            let mut files = unpinned;
            self.sort_files(&mut files);
            return (
                pinned,
                vec![LibraryGroup {
                    label: None,
                    files,
                }],
            );
        }

        if classify == "type" {
            let mut groups: HashMap<String, Vec<FileInfo>> = HashMap::new();
            for file in unpinned {
                let kind = Self::file_kind(&file);
                let label = if kind.is_empty() {
                    "其他".to_string()
                } else {
                    kind
                };
                groups.entry(label).or_default().push(file);
            }
            let mut list: Vec<(String, Vec<FileInfo>)> = groups.into_iter().collect();
            list.sort_by(|a, b| {
                b.1.len()
                    .cmp(&a.1.len())
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
            let groups = list
                .into_iter()
                .map(|(label, mut files)| {
                    self.sort_files(&mut files);
                    LibraryGroup {
                        label: Some(label.to_uppercase()),
                        files,
                    }
                })
                .collect();
            return (pinned, groups);
        }

        // "letter"
        let mut groups: std::collections::BTreeMap<(u8, char), Vec<FileInfo>> =
            std::collections::BTreeMap::new();
        for file in unpinned {
            let rank = Self::letter_rank(&file);
            groups.entry(rank).or_default().push(file);
        }
        let groups = groups
            .into_iter()
            .map(|((_, letter), mut files)| {
                self.sort_files(&mut files);
                LibraryGroup {
                    label: Some(letter.to_string()),
                    files,
                }
            })
            .collect();
        (pinned, groups)
    }

    pub(super) fn recent_files(&self) -> Vec<FileInfo> {
        let limit = self.settings.general.recent_count.max(0) as usize;
        if limit == 0 {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut recent: Vec<FileInfo> = Vec::new();
        for file in &self.files {
            if file.last_opened.is_none() {
                continue;
            }
            let key = normalize_path_key(&file.path);
            if key.is_empty() || !seen.insert(key) {
                continue;
            }
            recent.push(file.clone());
        }
        recent.sort_by(|a, b| b.last_opened.cmp(&a.last_opened));
        recent.truncate(limit);
        recent
    }

    pub(super) fn search_results(&self, raw_query: &str) -> Vec<SearchHit> {
        let query = raw_query.trim().to_lowercase();
        if query.is_empty() {
            return self
                .recent_files()
                .into_iter()
                .map(|file| SearchHit {
                    category_name: self.category_name(file.category_id()),
                    file,
                    reason: "",
                })
                .collect();
        }
        let mut seen = HashSet::new();
        let mut results = Vec::new();
        for file in &self.files {
            let display = file.title().to_lowercase();
            let name = file.name.to_lowercase();
            let notes = file.notes.as_deref().unwrap_or("").to_lowercase();
            let path = file.path.to_lowercase();
            let reason = if display.contains(&query) {
                Some("名称匹配")
            } else if name.contains(&query) {
                Some("文件名匹配")
            } else if !notes.is_empty() && notes.contains(&query) {
                Some("备注匹配")
            } else if path.contains(&query) {
                Some("路径匹配")
            } else {
                None
            };
            if let Some(reason) = reason {
                let key = normalize_path_key(&file.path);
                if !key.is_empty() && !seen.insert(key) {
                    continue;
                }
                results.push(SearchHit {
                    category_name: self.category_name(file.category_id()),
                    file: file.clone(),
                    reason,
                });
            }
        }
        results
    }

    pub(super) fn explorer_entries_sorted(&self) -> Vec<FileInfo> {
        let mut entries = self.explorer.entries.clone();
        let asc = self.explorer_sort_asc;
        let sort = self.explorer_sort;
        entries.sort_by(|a, b| {
            let dir = b.is_dir().cmp(&a.is_dir());
            if dir != std::cmp::Ordering::Equal {
                return dir;
            }
            let cmp = match sort {
                ExplorerSort::Name => a
                    .name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase()),
                ExplorerSort::Modified => a.modified().cmp(&b.modified()),
                ExplorerSort::Size => a.size.cmp(&b.size),
                ExplorerSort::Kind => Self::file_kind(a).cmp(&Self::file_kind(b)),
            };
            let cmp = if asc { cmp } else { cmp.reverse() };
            cmp.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        entries
    }

    // ---------------------------------------------------------------------
    // Toast + async icon queue
    // ---------------------------------------------------------------------

    pub(super) fn show_toast(
        &mut self,
        message: impl Into<String>,
        kind: ToastKind,
        cx: &mut Context<Self>,
    ) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let id = self.toast_seq;
        self.toast = Some(Toast {
            id,
            message: message.into(),
            kind,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2800))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn toast_info(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast(msg, ToastKind::Info, cx);
    }

    pub(super) fn toast_success(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast(msg, ToastKind::Success, cx);
    }

    pub(super) fn toast_warning(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast(msg, ToastKind::Warning, cx);
    }

    pub(super) fn toast_error(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast(msg, ToastKind::Error, cx);
    }

    /// Queue system icon extraction for everything visible in the active view.
    /// Runs in small background batches so Shell COM never blocks the UI thread.
    pub(super) fn sync_icons(&mut self, cx: &mut Context<Self>) {
        let mut needed = Vec::new();
        if self.search_open {
            let query = self.last_search_query.clone();
            for hit in self.search_results(&query).into_iter().take(15) {
                needed.push(hit.file.path);
            }
        } else if self.state.current_category == FILE_EXPLORER {
            needed.extend(self.explorer.entries.iter().map(|f| f.path.clone()));
        } else {
            let (pinned, groups) = self.visible_sections();
            needed.extend(pinned.into_iter().map(|f| f.path));
            for group in groups {
                needed.extend(group.files.into_iter().map(|f| f.path));
            }
        }

        for path in needed {
            if path.is_empty()
                || self.icon_cache.contains_key(&path)
                || self.icon_pending.contains(&path)
                || self.icon_failed.contains(&path)
                || self.icon_queue.iter().any(|p| p == &path)
            {
                continue;
            }
            self.icon_queue.push(path);
        }

        if self.icon_batch_active || self.icon_queue.is_empty() {
            return;
        }
        let batch_len = self.icon_queue.len().min(24);
        let batch: Vec<String> = self.icon_queue.drain(..batch_len).collect();
        for path in &batch {
            self.icon_pending.insert(path.clone());
        }
        self.icon_batch_active = true;

        cx.spawn(async move |this, cx| {
            let results = cx
                .background_spawn(async move {
                    batch
                        .into_iter()
                        .map(|path| {
                            let result = crate::icon::get_file_icon_png(
                                std::path::Path::new(&path),
                                crate::icon::DEFAULT_ICON_SIZE,
                            );
                            (path, result)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.icon_batch_active = false;
                for (path, result) in results {
                    this.icon_pending.remove(&path);
                    match result {
                        Ok(bytes) => {
                            this.icon_cache.insert(
                                path,
                                Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
                            );
                        }
                        Err(_) => {
                            this.icon_failed.insert(path);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
