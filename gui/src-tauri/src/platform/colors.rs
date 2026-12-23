//! 系统颜色读取与语义 token 派生。
//!
//! 决策（GUI_IMPLEMENTATION_PLAN.md §2.4）：Windows 用 WinRT `UISettings`
//! 读取 Accent/AccentLight1-3/AccentDark1-3/Background/Foreground；
//! 不监听 `ColorValuesChanged`，启动/聚焦/主题变化时刷新。
//! 系统未直接提供的语义角色由系统值确定性派生，不硬编码品牌色。

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    pub fn rgba(self, alpha: f32) -> String {
        format!("rgba({}, {}, {}, {alpha:.3})", self.r, self.g, self.b)
    }
    pub fn luminance(self) -> f32 {
        (0.2126 * self.r as f32 + 0.7152 * self.g as f32 + 0.0722 * self.b as f32) / 255.0
    }
}

/// 线性混合：t=0 → a，t=1 → b（各通道独立）。
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    fn ch(x: u8, y: u8, t: f32) -> u8 {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    }
    Rgba {
        r: ch(a.r, b.r, t),
        g: ch(a.g, b.g, t),
        b: ch(a.b, b.b, t),
        a: a.a,
    }
}

/// 前端消费的语义 token（键名与 tokens.css 对齐）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorTokens {
    pub accent: String,
    pub accent_light: String,
    pub accent_dark: String,
    pub background: String,
    pub foreground: String,
    pub surface: String,
    pub surface_alt: String,
    pub on_accent: String,
    pub outline: String,
    pub hover: String,
    pub pressed: String,
    pub disabled: String,
}

/// 从系统强调色/明暗模式派生完整语义 token 集。
pub fn derive_tokens(accent: Rgba, background: Rgba, foreground: Rgba, dark: bool) -> ColorTokens {
    // surface：比 background 更"卡面"一档（亮色偏白、暗色偏黑）。
    let anchor = if dark {
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        }
    } else {
        Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }
    };
    let surface = mix(background, anchor, 0.12);
    let surface_alt = mix(background, anchor, 0.04);
    let on_accent = if accent.luminance() > 0.55 {
        "#1a1a1a".into()
    } else {
        "#ffffff".into()
    };
    ColorTokens {
        accent: accent.hex(),
        accent_light: accent.hex(),
        accent_dark: accent.hex(),
        background: background.hex(),
        foreground: foreground.hex(),
        surface: surface.hex(),
        surface_alt: surface_alt.hex(),
        on_accent,
        outline: mix(foreground, background, 0.30).hex(),
        hover: foreground.rgba(0.045),
        pressed: foreground.rgba(0.08),
        disabled: foreground.rgba(0.36),
    }
}

/// 读取系统颜色 + 当前窗口主题，派生 token 并推给前端。
pub fn refresh_and_emit(app: &AppHandle) -> Result<(), String> {
    let (accent, background, foreground) = read_system_colors()?;
    let dark = app
        .get_webview_window("main")
        .and_then(|window| window.theme().ok())
        .map(|theme| theme == tauri::Theme::Dark)
        .unwrap_or(false);
    let tokens = derive_tokens(accent, background, foreground, dark);
    crate::app::events::emit_system_colors_changed(app, dark, &tokens).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn read_system_colors() -> Result<(Rgba, Rgba, Rgba), String> {
    crate::platform::windows::read_system_colors()
}

#[cfg(not(windows))]
fn read_system_colors() -> Result<(Rgba, Rgba, Rgba), String> {
    Err("system colors only supported on windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    #[test]
    fn derive_produces_all_tokens() {
        let tokens = derive_tokens(
            rgb(0x44, 0x78, 0xd4),
            rgb(0xf3, 0xf3, 0xf3),
            rgb(0x1a, 0x1a, 0x1a),
            false,
        );
        assert!(tokens.accent.starts_with('#'));
        assert_eq!(tokens.on_accent, "#ffffff");
        let dark = derive_tokens(
            rgb(0x44, 0x78, 0xd4),
            rgb(0x20, 0x20, 0x20),
            rgb(0xf3, 0xf3, 0xf3),
            true,
        );
        assert_ne!(tokens.surface, dark.surface);
    }
}
