//! Visual palette for the native launcher. Two curated presets (light/dark)
//! plus the user's accent color from `settings.json`.

use crate::model::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputPalette {
    pub bg: u32,
    pub border: u32,
    pub border_focus: u32,
    pub text: u32,
    pub placeholder: u32,
    pub accent: u32,
    pub selection: u32,
    pub hover: u32,
    pub popup: u32,
    pub popup_border: u32,
    pub divider: u32,
    pub muted: u32,
    pub dim: u32,
}

impl Default for InputPalette {
    fn default() -> Self {
        Self {
            bg: 0xFFFFFF,
            border: 0xD6DAE1,
            border_focus: 0x2B66D2,
            text: 0x24272E,
            placeholder: 0x8A919D,
            accent: 0x2B66D2,
            selection: 0x2B66D233,
            hover: 0xEEF1F5,
            popup: 0xFFFFFF,
            popup_border: 0xD6DAE1,
            divider: 0xE6E9EE,
            muted: 0x5C6370,
            dim: 0x8A919D,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub light: bool,
    pub bg: u32,
    pub frame: u32,
    pub sidebar: u32,
    pub card: u32,
    pub popup: u32,
    pub hover: u32,
    pub active: u32,
    pub border: u32,
    pub border_soft: u32,
    pub text: u32,
    pub text_bright: u32,
    pub text_muted: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub on_accent: u32,
    pub accent_soft: u32,
    pub danger: u32,
    pub danger_soft: u32,
    pub warning: u32,
    pub success: u32,
    pub selection: u32,
    pub overlay: u32,
    pub shadow: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light(0x2B66D2)
    }
}

impl Theme {
    pub fn from_settings(settings: &Settings) -> Self {
        let accent = parse_hex_color(&settings.appearance.css.primary_color).unwrap_or(0x2B66D2);
        if settings.appearance.theme == "dark" {
            Self::dark(accent)
        } else {
            Self::light(accent)
        }
    }

    pub fn light(accent: u32) -> Self {
        let accent = if is_too_bright(accent) { 0x2B66D2 } else { accent };
        Self {
            light: true,
            bg: 0xF5F7FA,
            frame: 0xE9EBEF,
            sidebar: 0xFBFBFC,
            card: 0xFFFFFF,
            popup: 0xFFFFFF,
            hover: 0xEEF1F5,
            active: 0xE6F0FF,
            border: 0xD6DAE1,
            border_soft: 0xE6E9EE,
            text: 0x24272E,
            text_bright: 0x14161B,
            text_muted: 0x5C6370,
            text_dim: 0x8A919D,
            accent,
            accent_hover: lighten(accent, 0.12),
            on_accent: 0xFFFFFF,
            accent_soft: mix(accent, 0xFFFFFF, 0.86),
            danger: 0xC2373A,
            danger_soft: 0xFCEBEC,
            warning: 0xB26B00,
            success: 0x16805F,
            selection: 0xE6F0FF,
            overlay: 0x0A10201F,
            shadow: 0x00000024,
        }
    }

    pub fn input_palette(&self) -> InputPalette {
        InputPalette {
            bg: self.popup,
            border: self.border,
            border_focus: self.accent,
            text: self.text,
            placeholder: self.text_dim,
            accent: self.accent,
            selection: alpha(self.accent, 0x33),
            hover: self.hover,
            popup: self.popup,
            popup_border: self.border,
            divider: self.border_soft,
            muted: self.text_muted,
            dim: self.text_dim,
        }
    }

    pub fn dark(accent: u32) -> Self {
        let accent = if accent == 0x2B66D2 {
            0x5B8FF5
        } else {
            lighten(accent, 0.18)
        };
        Self {
            light: false,
            bg: 0x171A21,
            frame: 0x1E222B,
            sidebar: 0x1B1F27,
            card: 0x222732,
            popup: 0x262B37,
            hover: 0x2B3140,
            active: 0x26344F,
            border: 0x3A4152,
            border_soft: 0x2C3342,
            text: 0xE6E9EF,
            text_bright: 0xF7F8FA,
            text_muted: 0xA6ADBB,
            text_dim: 0x727B8C,
            accent,
            accent_hover: lighten(accent, 0.12),
            on_accent: 0x0E1420,
            accent_soft: mix(accent, 0x171A21, 0.78),
            danger: 0xF06A6D,
            danger_soft: 0x3B2227,
            warning: 0xE0A43B,
            success: 0x45B392,
            selection: 0x26344F,
            overlay: 0x00000066,
            shadow: 0x00000066,
        }
    }
}

pub fn parse_hex_color(input: &str) -> Option<u32> {
    let value = input.trim().trim_start_matches('#');
    if value.is_empty() {
        return None;
    }
    // Accept `RRGGBB` and `RRGGBBAA` (alpha ignored for palette slots).
    let rgb = if value.len() == 8 {
        &value[..6]
    } else if value.len() == 6 {
        value
    } else {
        return None;
    };
    u32::from_str_radix(rgb, 16).ok()
}

fn is_too_bright(color: u32) -> bool {
    let r = ((color >> 16) & 0xFF) as f32;
    let g = ((color >> 8) & 0xFF) as f32;
    let b = (color & 0xFF) as f32;
    (0.299 * r + 0.587 * g + 0.114 * b) / 255.0 > 0.82
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xFF) as f32;
        let cb = ((b >> shift) & 0xFF) as f32;
        ((ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn lighten(color: u32, amount: f32) -> u32 {
    mix(color, 0xFFFFFF, amount)
}

pub fn alpha(color: u32, alpha: u8) -> u32 {
    (color << 8) | alpha as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_with_and_without_hash() {
        assert_eq!(parse_hex_color("#42A1FF"), Some(0x42A1FF));
        assert_eq!(parse_hex_color("42a1ff"), Some(0x42A1FF));
        assert_eq!(parse_hex_color("#42a1ffcc"), Some(0x42A1FF));
        assert_eq!(parse_hex_color("nope"), None);
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn dark_theme_uses_user_accent() {
        let theme = Theme::dark(0xFF7A00);
        assert!(!theme.light);
        assert_ne!(theme.accent, 0xFF7A00, "dark accents are lifted for contrast");
        assert!(theme.bg < 0x303030);
        assert!(theme.text > 0xC0C0C0);
    }

    #[test]
    fn too_bright_accent_is_rejected_in_light_theme() {
        let theme = Theme::light(0xFFFFFF);
        assert_eq!(theme.accent, 0x2B66D2);
    }
}
