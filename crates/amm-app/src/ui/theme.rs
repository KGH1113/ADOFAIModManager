//! sRGB equivalents of the role colors in the original index.css.
use gpui::{Font, FontFallbacks, Rems, font, rems};
pub const BACKGROUND: u32 = 0x121212;
pub const SIDEBAR: u32 = 0x171717;
pub const CARD: u32 = 0x1c1c1c;
pub const POPOVER: u32 = 0x202020;
pub const PRIMARY: u32 = 0x7ccf00;
pub const PRIMARY_TEXT: u32 = 0x192e03;
pub const BRAND_TEXT: u32 = 0xb8e480;
pub const FOREGROUND: u32 = 0xfafafa;
pub const MUTED: u32 = 0xa1a1a1;
pub const ACCENT: u32 = 0x262626;
pub const DESTRUCTIVE: u32 = 0xff6467;
pub const SUCCESS: u32 = 0x72d6a1;
pub const WARNING: u32 = 0xf6bb56;
pub const BORDER: u32 = 0xffffff1a;
pub const INPUT: u32 = 0xffffff26;
pub const RING: u32 = 0x8db369;
pub const SIDEBAR_WIDTH: f32 = 208.;
pub const CONTROL_RADIUS: f32 = 10.;
pub const CARD_RADIUS: f32 = 18.;

/// CSS pixels expressed as rems so that one global scale fits smaller displays.
pub fn u(value: f32) -> Rems {
    rems(value / 16.)
}
pub fn body_font() -> Font {
    let mut family = font("Figtree");
    family.fallbacks = Some(FontFallbacks::from_fonts(vec!["Noto Emoji".to_string()]));
    family
}
