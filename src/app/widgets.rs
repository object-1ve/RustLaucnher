//! Shared small widgets and formatting helpers for views.

use gpui::{AnyElement, ObjectFit, StyledImage, div, img, prelude::*, px, rgb, svg};

use super::OopsLauncher;
use super::explorer_actions::format_size;
use crate::model::FileInfo;

const MISSING_FOLDER_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M3 6.5A2.5 2.5 0 0 1 5.5 4h4.2c.7 0 1.36.28 1.85.78L12.9 6H18.5A2.5 2.5 0 0 1 21 8.5v9a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5v-11Z"/></svg>"##;
const MISSING_FILE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M6 2h8l5 5v15H6V2Z"/></svg>"##;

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
        missing: bool,
    ) -> AnyElement {
        if let Some(image) = self.icon_cache.get(path) {
            return img(image.clone())
                .size(px(size))
                .object_fit(ObjectFit::Contain)
                .grayscale(missing)
                .into_any_element();
        }
        if missing {
            let data = if is_dir {
                MISSING_FOLDER_SVG
            } else {
                MISSING_FILE_SVG
            };
            return svg()
                .data(data)
                .size(px(size))
                .text_color(rgb(self.theme().text_dim))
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
        self.file_icon_element(&file.path, &file.kind, file.is_dir(), size, !file.exists)
    }
}
