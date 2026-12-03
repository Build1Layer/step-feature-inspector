//! System font fallback so the Chinese interface does not render as tofu boxes.
//! The font is read from the operating system and never bundled or redistributed.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const FONT_NAME: &str = "system-cjk";

fn looks_like_font(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ttcf") || bytes.starts_with(b"OTTO") || bytes.starts_with(b"\x00\x01\x00\x00") || bytes.starts_with(b"true")
}

fn candidates() -> &'static [&'static str] {
    if cfg!(target_os = "windows") {
        &["C:/Windows/Fonts/msyh.ttc", "C:/Windows/Fonts/msyhl.ttc", "C:/Windows/Fonts/simhei.ttf", "C:/Windows/Fonts/simsun.ttc"]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/Library/Fonts/Arial Unicode.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
    }
}

fn read_system_font() -> Option<Vec<u8>> {
    if let Ok(path) = std::env::var("SFI_CJK_FONT")
        && let Ok(bytes) = std::fs::read(path)
        && looks_like_font(&bytes)
    {
        return Some(bytes);
    }
    for path in candidates() {
        if let Ok(bytes) = std::fs::read(path)
            && looks_like_font(&bytes)
        {
            return Some(bytes);
        }
    }
    None
}

/// Install a CJK fallback into egui's default font definitions.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(bytes) = read_system_font() {
        fonts.font_data.insert(FONT_NAME.to_owned(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let list = fonts.families.entry(family).or_default();
            if !list.iter().any(|name| name == FONT_NAME) {
                list.push(FONT_NAME.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
}
