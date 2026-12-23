//! Data structures shared by storage, platform integration and the GPUI view.

use serde::{Deserialize, Serialize};

pub const ALL_FILES: &str = "all_files";
pub const FILE_EXPLORER: &str = "file_explorer";
pub const START_MENU: &str = "start_menu";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub size: u64,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub args: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub open_count: Option<u64>,
    #[serde(default)]
    pub last_opened: Option<i64>,
    #[serde(default, alias = "createdAt")]
    pub created_at: Option<i64>,
    #[serde(default, alias = "modifiedAt")]
    pub modified_at: Option<i64>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default, alias = "isPinned")]
    pub is_pinned: Option<bool>,
    #[serde(default, alias = "dirSizeCalculated")]
    pub dir_size_calculated: Option<bool>,
    #[serde(default, alias = "isReparsePoint")]
    pub is_reparse_point: Option<bool>,
    /// UI-only flag: the path was missing during the last existence sweep.
    #[serde(skip)]
    pub exists: bool,
}

impl FileInfo {
    pub fn title(&self) -> &str {
        if !self.display_name.is_empty() {
            &self.display_name
        } else {
            &self.name
        }
    }

    pub fn is_dir(&self) -> bool {
        self.kind.eq_ignore_ascii_case("directory")
    }

    pub fn is_pinned(&self) -> bool {
        self.is_pinned.unwrap_or(false)
    }

    pub fn open_count(&self) -> u64 {
        self.open_count.unwrap_or(0)
    }

    pub fn created(&self) -> i64 {
        self.created_at.unwrap_or(0)
    }

    pub fn modified(&self) -> i64 {
        self.modified_at.unwrap_or(0)
    }

    pub fn args_str(&self) -> &str {
        self.args.as_deref().unwrap_or("")
    }

    pub fn category_id(&self) -> &str {
        self.category.as_deref().unwrap_or("main")
    }

    pub fn normalized_exists(&self) -> bool {
        self.exists
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, alias = "parentId")]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default, alias = "sortOrder")]
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, alias = "sortOrder")]
    pub sort_order: i32,
    #[serde(default, alias = "openCount")]
    pub open_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherState {
    #[serde(default = "default_current_category", alias = "current_category")]
    pub current_category: String,
    #[serde(default = "default_sort_method", alias = "sort_method")]
    pub sort_method: String,
    #[serde(default = "default_sort_order", alias = "sort_order")]
    pub sort_order: String,
    #[serde(default = "default_classify_method", alias = "classify_method")]
    pub classify_method: String,
    #[serde(default, alias = "explorer_path")]
    pub explorer_path: Option<String>,
}

fn default_current_category() -> String {
    ALL_FILES.to_string()
}
fn default_sort_method() -> String {
    "openCount".to_string()
}
fn default_sort_order() -> String {
    "desc".to_string()
}
fn default_classify_method() -> String {
    "none".to_string()
}

impl Default for LauncherState {
    fn default() -> Self {
        Self {
            current_category: default_current_category(),
            sort_method: default_sort_method(),
            sort_order: default_sort_order(),
            classify_method: default_classify_method(),
            explorer_path: None,
        }
    }
}

impl LauncherState {
    /// Clamp persisted values to the set the UI understands, same rules as the
    /// original launcher.
    pub fn sanitized(mut self) -> Self {
        self.current_category = self.current_category.trim().to_string();
        if self.current_category.is_empty() {
            self.current_category = ALL_FILES.to_string();
        }
        if !matches!(self.sort_method.as_str(), "name" | "openCount" | "created_at") {
            self.sort_method = "openCount".to_string();
        }
        if !matches!(self.sort_order.as_str(), "asc" | "desc") {
            self.sort_order = "desc".to_string();
        }
        if !matches!(self.classify_method.as_str(), "none" | "type" | "letter") {
            self.classify_method = "none".to_string();
        }
        if self.explorer_path.is_none() {
            self.explorer_path = Some(String::new());
        }
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub general: GeneralSettings,
    pub appearance: AppearanceSettings,
    pub shortcuts: ShortcutsSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: GeneralSettings::default(),
            appearance: AppearanceSettings::default(),
            shortcuts: ShortcutsSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    #[serde(alias = "autoStart")]
    pub auto_start: bool,
    #[serde(alias = "autoStartMinimized")]
    pub auto_start_minimized: bool,
    #[serde(alias = "minimizeToTray")]
    pub minimize_to_tray: bool,
    #[serde(alias = "hideTaskbar")]
    pub hide_taskbar: bool,
    #[serde(alias = "hideAfterLaunch")]
    pub hide_after_launch: bool,
    pub language: String,
    #[serde(alias = "recentCount")]
    pub recent_count: i64,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            auto_start_minimized: true,
            minimize_to_tray: true,
            hide_taskbar: false,
            hide_after_launch: false,
            language: "zh-CN".to_string(),
            recent_count: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub transparency: f64,
    #[serde(alias = "itemLayout")]
    pub item_layout: String,
    #[serde(alias = "iconSize")]
    pub icon_size: f32,
    #[serde(alias = "sidebarWidth")]
    pub sidebar_width: f32,
    #[serde(alias = "showFileName")]
    pub show_file_name: bool,
    #[serde(alias = "showOpenCount")]
    pub show_open_count: bool,
    pub css: CssSettings,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            transparency: 1.0,
            item_layout: "tile".to_string(),
            icon_size: 48.0,
            sidebar_width: 160.0,
            show_file_name: true,
            show_open_count: false,
            css: CssSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CssSettings {
    #[serde(alias = "primary_color")]
    pub primary_color: String,
    #[serde(alias = "secondary_color")]
    pub secondary_color: String,
    #[serde(alias = "background_color")]
    pub background_color: String,
    #[serde(alias = "text_color")]
    pub text_color: String,
    #[serde(alias = "border_color")]
    pub border_color: String,
    #[serde(alias = "hover_color")]
    pub hover_color: String,
    #[serde(alias = "border_radius")]
    pub border_radius: String,
    #[serde(alias = "item_margin")]
    pub item_margin: String,
    #[serde(alias = "item_padding")]
    pub item_padding: String,
    #[serde(alias = "font_size")]
    pub font_size: String,
    #[serde(alias = "line_height")]
    pub line_height: String,
}

/// Parse a CSS pixel value such as `"8px"` or `" 12 "`, falling back to the
/// default for malformed input. Used for launcher item styling settings that
/// come from the original Tauri app's `settings.json`.
pub fn parse_css_px(raw: &str, default: f32) -> f32 {
    raw.trim()
        .trim_end_matches("px")
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(default)
}

/// Parse a unitless CSS value such as line-height `"1.4"`.
pub fn parse_css_number(raw: &str, default: f32) -> f32 {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(default)
}

impl Default for CssSettings {
    fn default() -> Self {
        Self {
            primary_color: "#409EFF".to_string(),
            secondary_color: "#67C23A".to_string(),
            background_color: "#F5F7FA".to_string(),
            text_color: "#303133".to_string(),
            border_color: "#E4E7ED".to_string(),
            hover_color: "#ECF5FF".to_string(),
            border_radius: "4px".to_string(),
            item_margin: "4px".to_string(),
            item_padding: "8px".to_string(),
            font_size: "13px".to_string(),
            line_height: "1.4".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsSettings {
    pub show_hide: String,
    pub copy_time: String,
    pub test_notification: String,
    pub notification_icon: String,
}

impl Default for ShortcutsSettings {
    fn default() -> Self {
        Self {
            show_hide: "Alt+Shift+Q".to_string(),
            copy_time: "Alt+T".to_string(),
            test_notification: "Ctrl+Alt+N".to_string(),
            notification_icon: String::new(),
        }
    }
}

impl Settings {
    pub fn sanitize(mut self) -> Self {
        // Sidebar width must be usable; keep within the range the UI can render.
        if !self.appearance.sidebar_width.is_finite() {
            self.appearance.sidebar_width = 160.0;
        }
        self.appearance.sidebar_width = self.appearance.sidebar_width.clamp(120.0, 260.0);
        if !self.appearance.icon_size.is_finite() {
            self.appearance.icon_size = 48.0;
        }
        self.appearance.icon_size = self.appearance.icon_size.clamp(32.0, 128.0);
        if self.appearance.item_layout != "list" {
            self.appearance.item_layout = "tile".to_string();
        }
        if self.appearance.theme != "dark" {
            self.appearance.theme = "light".to_string();
        }
        if !self.appearance.transparency.is_finite() {
            self.appearance.transparency = 1.0;
        }
        self.appearance.transparency = self.appearance.transparency.clamp(0.1, 1.0);
        self.general.recent_count = self.general.recent_count.clamp(0, 50);
        if self.general.language.trim().is_empty() {
            self.general.language = "zh-CN".to_string();
        }
        self
    }
}

/// Normalize a Windows-ish path for duplicate comparisons.
pub fn normalize_path_key(raw: &str) -> String {
    let path = raw.trim();
    if path.is_empty() {
        return String::new();
    }
    let windows_style = path.as_bytes().get(1) == Some(&b':')
        || path.contains('\\')
        || path.starts_with("\\\\");
    let normalized = path.replace('/', "\\");
    let mut out = String::with_capacity(normalized.len());
    let mut prev_sep = false;
    for ch in normalized.chars() {
        if ch == '\\' {
            if !prev_sep {
                out.push(ch);
            }
            prev_sep = true;
        } else {
            out.push(ch);
            prev_sep = false;
        }
    }
    if windows_style {
        out.to_lowercase()
    } else {
        out
    }
}

pub fn generate_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:x}", now.as_nanos(), n)
}

pub fn is_uninstall_entry(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.contains("uninstall") || lower.contains("卸载")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_state_sanitizes_bad_values() {
        let state = LauncherState {
            current_category: "  ".into(),
            sort_method: "bogus".into(),
            sort_order: "up".into(),
            classify_method: "date".into(),
            explorer_path: None,
        }
        .sanitized();
        assert_eq!(state.current_category, ALL_FILES);
        assert_eq!(state.sort_method, "openCount");
        assert_eq!(state.sort_order, "desc");
        assert_eq!(state.classify_method, "none");
        assert_eq!(state.explorer_path.as_deref(), Some(""));
    }

    #[test]
    fn launcher_state_accepts_snake_case_and_camel_case() {
        let snake: LauncherState = serde_json::from_str(
            r#"{"current_category":"main","sort_method":"name","sort_order":"asc","classify_method":"letter","explorer_path":"C:\\"}"#,
        )
        .unwrap();
        assert_eq!(snake.current_category, "main");
        assert_eq!(snake.explorer_path.as_deref(), Some("C:\\"));
        let camel: LauncherState = serde_json::from_str(
            r#"{"currentCategory":"all_files","sortMethod":"openCount","sortOrder":"desc","classifyMethod":"type"}"#,
        )
        .unwrap();
        assert_eq!(camel.current_category, ALL_FILES);
        assert_eq!(camel.classify_method, "type");
    }

    #[test]
    fn settings_merge_partial_json_with_defaults() {
        let settings: Settings = serde_json::from_str(
            r#"{"general":{"autoStart":true,"recentCount":99},"appearance":{"theme":"dark","iconSize":64,"sidebarWidth":999},"shortcuts":{"copyTime":"Alt+T"}}"#,
        )
        .unwrap();
        let settings = settings.sanitize();
        assert!(settings.general.auto_start);
        assert!(settings.general.minimize_to_tray, "missing fields fall back to defaults");
        assert_eq!(settings.general.recent_count, 50);
        assert_eq!(settings.appearance.theme, "dark");
        assert_eq!(settings.appearance.icon_size, 64.0);
        assert_eq!(settings.appearance.sidebar_width, 260.0);
        assert!(!settings.appearance.show_open_count);
        assert_eq!(settings.shortcuts.copy_time, "Alt+T");
    }

    #[test]
    fn css_metric_parsers_handle_units_and_invalid_values() {
        assert_eq!(parse_css_px("8px", 4.0), 8.0);
        assert_eq!(parse_css_px(" 12 ", 4.0), 12.0);
        assert_eq!(parse_css_px("", 4.0), 4.0);
        assert_eq!(parse_css_px("NaN", 4.0), 4.0);
        assert_eq!(parse_css_number("1.4", 1.2), 1.4);
        assert_eq!(parse_css_number("bogus", 1.2), 1.2);
    }

    #[test]
    fn css_settings_read_old_camel_and_snake_case_and_write_camel() {
        let camel: Settings = serde_json::from_str(
            r##"{"appearance":{"css":{"primaryColor":"#42A1FF","borderRadius":"6px"}}}"##,
        )
        .unwrap();
        assert_eq!(camel.appearance.css.primary_color, "#42A1FF");
        assert_eq!(camel.appearance.css.border_radius, "6px");

        let snake: Settings = serde_json::from_str(
            r##"{"appearance":{"css":{"primary_color":"#7C5CFF","item_margin":"8px"}}}"##,
        )
        .unwrap();
        assert_eq!(snake.appearance.css.primary_color, "#7C5CFF");
        assert_eq!(snake.appearance.css.item_margin, "8px");

        let json = serde_json::to_string(&snake).unwrap();
        assert!(json.contains("\"primaryColor\":\"#7C5CFF\""), "{json}");
        assert!(!json.contains("\"primary_color\""), "{json}");
    }

    #[test]
    fn path_keys_normalize_windows_paths() {
        assert_eq!(
            normalize_path_key(r"C:\Program Files\App/App.exe"),
            normalize_path_key(r"c:\program files\app\app.exe")
        );
        assert_ne!(
            normalize_path_key(r"C:\dir\a.exe"),
            normalize_path_key(r"C:\dir\b.exe")
        );
    }

    #[test]
    fn file_info_serde_matches_old_database_shape() {
        let file: FileInfo = serde_json::from_str(
            r#"{"id":"1","name":"a.exe","displayName":"a","path":"C:\\a.exe","size":12,"type":"exe","icon":"","args":"--x","category":"main","openCount":3,"lastOpened":10,"created_at":11,"modified_at":12,"notes":"n","isPinned":true}"#,
        )
        .unwrap();
        assert_eq!(file.title(), "a");
        assert_eq!(file.open_count(), 3);
        assert!(file.is_pinned());
        assert_eq!(file.args_str(), "--x");
        assert_eq!(file.category_id(), "main");
        assert!(file.exists == false);
    }
}
