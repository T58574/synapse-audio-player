//! Dark theme (#141413 / #111111 / #FAF9F5), dynamic player gradients, and bundled typography.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use std::borrow::Cow;

pub const FONT_UI: &str = "Chakra Petch";
pub const FONT_MONO: &str = "JetBrains Mono";

// Core palette from design spec:
// #141413 main background, #111111 dark cards/elements, #FAF9F5 text & light elements.
pub const C_BG: u32 = 0x141413;
pub const C_SURFACE: u32 = 0x111111;
pub const C_SURFACE_HI: u32 = 0x1D1D1B;
pub const C_BORDER: u32 = 0x242422;
pub const C_TEXT: u32 = 0xFAF9F5;
pub const C_TEXT_DIM: u32 = 0x8F8E88;
pub const C_ACCENT: u32 = 0xFAF9F5;

#[derive(Clone, Copy)]
pub struct GradientPreset {
    pub from: u32,
    pub to: u32,
    pub angle: f32,
    /// True when the gradient is bright enough to require dark (#111111) foreground.
    pub dark_fg: bool,
}

pub const PLAYER_GRADIENTS: &[GradientPreset] = &[
    // Warm yellow-to-pink (from Figma reference)
    GradientPreset {
        from: 0xF8EE5E,
        to: 0xF49BE2,
        angle: 145.0,
        dark_fg: true,
    },
    // Sunset coral to rose
    GradientPreset {
        from: 0xFF9A62,
        to: 0xF45B93,
        angle: 135.0,
        dark_fg: true,
    },
    // Mint to sky blue
    GradientPreset {
        from: 0x7AF5C8,
        to: 0x6CB4FF,
        angle: 140.0,
        dark_fg: true,
    },
    // Lavender to warm peach
    GradientPreset {
        from: 0xC49BFF,
        to: 0xFFB899,
        angle: 150.0,
        dark_fg: true,
    },
    // Amber gold to crimson
    GradientPreset {
        from: 0xF6C84C,
        to: 0xE85D75,
        angle: 135.0,
        dark_fg: true,
    },
    // Cyan to lime
    GradientPreset {
        from: 0x5CE1E6,
        to: 0xB8F27C,
        angle: 145.0,
        dark_fg: true,
    },
    // Electric indigo to magenta
    GradientPreset {
        from: 0x6C5CE7,
        to: 0xFD79A8,
        angle: 140.0,
        dark_fg: false,
    },
    // Deep ocean to teal
    GradientPreset {
        from: 0x2E5CFF,
        to: 0x1BC5BD,
        angle: 135.0,
        dark_fg: false,
    },
];

pub fn random_gradient_index(exclude: Option<usize>) -> usize {
    let len = PLAYER_GRADIENTS.len();
    if len <= 1 {
        return 0;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E3779B97F4A7C15);
    let mut x = nanos ^ 0xA0761D6478BD642F;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    let mut idx = (x.wrapping_mul(0x2545F4914F6CDD1D) as usize) % len;
    if Some(idx) == exclude {
        idx = (idx + 1) % len;
    }
    idx
}

pub fn gradient_preset(index: usize) -> GradientPreset {
    PLAYER_GRADIENTS[index % PLAYER_GRADIENTS.len()]
}

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn install(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(&include_bytes!("../../assets/fonts/ChakraPetch-Regular.ttf")[..]),
        Cow::Borrowed(&include_bytes!("../../assets/fonts/ChakraPetch-Bold.ttf")[..]),
        Cow::Borrowed(&include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf")[..]),
        Cow::Borrowed(&include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf")[..]),
    ];
    let _ = cx.text_system().add_fonts(fonts);

    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.background = c(C_BG);
        theme.foreground = c(C_TEXT);
        theme.muted = c(C_SURFACE);
        theme.muted_foreground = c(C_TEXT_DIM);
        theme.border = c(C_BORDER);
        theme.input = c(C_SURFACE);

        theme.primary = c(C_ACCENT);
        theme.primary_hover = c(0xE6E5E0);
        theme.primary_active = c(0xD2D1CC);
        theme.primary_foreground = c(C_SURFACE);
        theme.accent = c(C_SURFACE_HI);
        theme.accent_foreground = c(C_TEXT);
        theme.ring = c(C_TEXT);

        theme.list_hover = c(C_SURFACE_HI);
        theme.list_active = c(C_SURFACE_HI);
        theme.list_active_border = c(C_TEXT);

        theme.sidebar = c(C_SURFACE);
        theme.sidebar_foreground = c(C_TEXT);
        theme.sidebar_accent = c(C_SURFACE_HI);
        theme.sidebar_accent_foreground = c(C_TEXT);
        theme.sidebar_border = c(C_BORDER);

        theme.title_bar = c(C_BG);
        theme.title_bar_border = c(C_BORDER);
        theme.popover = c(C_SURFACE);
        theme.popover_foreground = c(C_TEXT);
        theme.status_bar = c(C_SURFACE);
        theme.status_bar_border = c(C_BORDER);

        theme.table = c(C_BG);
        theme.table_head = c(C_BG);
        theme.table_head_foreground = c(C_TEXT_DIM);
        theme.table_hover = c(C_SURFACE_HI);
        theme.table_active = c(C_SURFACE_HI);
        theme.table_row_border = c(C_BORDER);

        theme.slider_bar = c(0x2E2E2B);
        theme.slider_thumb = c(C_TEXT);
        theme.switch = c(C_BORDER);
        theme.switch_thumb = c(C_TEXT);

        theme.font_family = FONT_UI.into();
        theme.mono_font_family = FONT_MONO.into();
        theme.font_size = px(14.);
        theme.radius = px(10.);
        theme.radius_lg = px(16.);
        theme.shadow = false;
    });
}
