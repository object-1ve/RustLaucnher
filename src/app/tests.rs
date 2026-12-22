use super::widgets::{format_bytes, format_date, kind_glyph};
use super::explorer_actions::format_size;
use crate::model::{FileInfo, LauncherState, ALL_FILES};

#[test]
fn file_size_formatting_is_human_readable() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1024), "1.00 KB");
    assert_eq!(format_bytes(1536), "1.50 KB");
    assert_eq!(format_bytes(5 * 1024 * 1024), "5.00 MB");
    assert_eq!(format_size(1024 * 1024 * 1024), "1.00 GB");
}

#[test]
fn glyphs_cover_common_file_types() {
    assert_eq!(kind_glyph("", true), "📁");
    assert_eq!(kind_glyph("exe", false), "🚀");
    assert_eq!(kind_glyph("PNG", false), "🖼");
    assert_eq!(kind_glyph("mp3", false), "🎵");
    assert_eq!(kind_glyph("unknown-ext", false), "📄");
}

#[test]
fn dates_render_compact_or_dash() {
    assert_eq!(format_date(0), "—");
    let text = format_date(1_700_000_000_000);
    assert_eq!(text.len(), 16, "YYYY-MM-DD HH:MM");
    assert!(text.contains('-') && text.contains(':'));
}

#[test]
fn default_state_starts_on_all_files() {
    let state = LauncherState::default();
    assert_eq!(state.current_category, ALL_FILES);
    assert_eq!(state.sort_method, "openCount");
    assert_eq!(state.sort_order, "desc");
}

#[test]
fn title_falls_back_to_name_and_category_defaults_to_main() {
    let file = FileInfo {
        name: "demo.exe".into(),
        path: r"C:\demo.exe".into(),
        kind: "exe".into(),
        ..Default::default()
    };
    assert_eq!(file.title(), "demo.exe");
    assert_eq!(file.category_id(), "main");
    assert_eq!(file.open_count(), 0);
    assert!(file.args.is_none());
}
