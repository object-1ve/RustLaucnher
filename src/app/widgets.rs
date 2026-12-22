//! Shared small widgets and formatting helpers for views.

use gpui::{AnyElement, ObjectFit, div, img, prelude::*, px};

use super::OopsLauncher;
use super::explorer_actions::format_size;
use crate::model::FileInfo;

pub(super) fn format_date(ms: i64) -> String {
    if ms <= 0 {
        return "—".to_string();
    }
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "—".to_string())
}

pub(super) fn format_bytes(bytes: u64) -> String {
    format_size(bytes)
}

pub(super) fn kind_glyph(kind: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "📁";
    }
    match kind.to_lowercase().as_str() {
        "exe" => "🚀",
        "lnk" => "🔗",
        "pdf" => "📕",
        "doc" | "docx" => "📘",
        "xls" | "xlsx" | "csv" => "📊",
        "ppt" | "pptx" => "📙",
        "txt" | "md" => "📝",
        "jpg" | "jpeg" | "png" | "gif" | "svg" | "webp" | "bmp" | "ico" => "🖼",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" => "🎬",
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => "🎵",
        "zip" | "rar" | "7z" | "tar" | "gz" => "📦",
        "json" | "js" | "ts" | "html" | "css" | "py" | "rs" | "c" | "cpp" | "h" | "hpp"
        | "go" | "java" | "sql" | "yml" | "yaml" | "toml" | "xml" => "🧩",
        _ => "📄",
    }
}

impl OopsLauncher {
    pub(super) fn file_icon_element(
        &self,
        path: &str,
        kind: &str,
        is_dir: bool,
        size: f32,
    ) -> AnyElement {
        if let Some(image) = self.icon_cache.get(path) {
            return img(image.clone())
                .size(px(size))
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
        let glyph = kind_glyph(kind, is_dir);
        div()
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px((size * 0.58).clamp(16., 64.)))
            .child(glyph)
            .into_any_element()
    }

    pub(super) fn file_icon_for(&self, file: &FileInfo, size: f32) -> AnyElement {
        self.file_icon_element(&file.path, &file.kind, file.is_dir(), size)
    }
}
