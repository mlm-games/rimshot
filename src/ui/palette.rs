use super::UiAction;
use repose_core::prelude::{Color, Modifier, StateColors, View};
use repose_core::text::TextAlign;
use repose_core::{AlignItems, Dp, JustifyContent, PaddingValues, Sp};
use repose_ui::{Box as RBox, Spacer, TextStyle as _, ViewExt as _};

// Warm sunset / arena sand. Value-structured so the actors are always the
// brightest, most saturated thing on screen: teal player and red grunt against
// warm sand, which is the figure/ground separation the old cyan-on-cyan lacked.
pub const INK: Color = Color(0x2B, 0x1A, 0x14, 0xFF);
pub const SKY: Color = Color(0xF2, 0xA6, 0x5A, 0xFF);
pub const SKY_DARK: Color = Color(0xE8, 0x89, 0x4A, 0xFF);
pub const SAND: Color = Color(0xB9, 0x64, 0x3A, 0xFF);
pub const SAND_DARK: Color = Color(0x8C, 0x4A, 0x2F, 0xFF);
pub const SAND_LIT: Color = Color(0xD9, 0x8A, 0x4F, 0xFF);
pub const BLOCK: Color = Color(0x6E, 0x35, 0x24, 0xFF);
pub const BLOCK_LIT: Color = Color(0xA2, 0x55, 0x39, 0xFF);
pub const PLAYER: Color = Color(0x2E, 0xC4, 0xB6, 0xFF);
pub const PLAYER_DARK: Color = Color(0x1B, 0x8C, 0x84, 0xFF);
pub const PLAYER_LIT: Color = Color(0x7F, 0xF0, 0xE4, 0xFF);
pub const GRUNT: Color = Color(0xE8, 0x44, 0x3A, 0xFF);
pub const GRUNT_DARK: Color = Color(0xA3, 0x24, 0x1D, 0xFF);
pub const GRUNT_LIT: Color = Color(0xFF, 0x8A, 0x72, 0xFF);
pub const CORAL: Color = Color(0xFF, 0x5F, 0xA2, 0xFF);
pub const GOLD: Color = Color(0xFF, 0xE0, 0x66, 0xFF);
pub const GOLD_DARK: Color = Color(0xD9, 0xA5, 0x1E, 0xFF);
pub const CYAN: Color = Color(0x7F, 0xF0, 0xE4, 0xFF);
pub const PINK: Color = Color(0xFF, 0x8A, 0xC8, 0xFF);
pub const GREEN: Color = Color(0x8B, 0xD9, 0x6E, 0xFF);
pub const CREAM: Color = Color(0xFF, 0xF3, 0xDC, 0xFF);
pub const SCRIM: Color = Color(0x2B, 0x1A, 0x14, 0x77);
pub const BUTTON_SHADOW: Color = Color(0x2B, 0x1A, 0x14, 0x40);
pub const TOUCH_BG: Color = Color(0xFF, 0xF3, 0xDC, 0x99);
pub const TOUCH_RING: Color = Color(0x2B, 0x1A, 0x14, 0xFF);
pub const TOUCH_SHADOW: Color = Color(0x2B, 0x1A, 0x14, 0x2E);
pub const TOUCH_KNOB: Color = Color(0xFF, 0xFF, 0xFF, 0xFF);
pub const TOUCH_KNOB_DARK: Color = Color(0xE8, 0xC4, 0x9E, 0xFF);
pub const TOUCH_CENTER: Color = Color(0x2B, 0x1A, 0x14, 0xFF);
/// Glyphs have no alpha to fade against the cream chip, so the empty heart needs
/// a solid colour rather than the translucent pips used previously.
pub const HEART_EMPTY_SOLID: Color = Color(0xC9, 0xAE, 0x94, 0xFF);

pub const FONT: &str = "Fredoka";

/// Per-corner radii for hand-cut looking chrome. A single `border(..)` radius
/// on every chip, card and button is the strongest "generated" tell in the UI:
/// real drawn panels have corners that were pulled by hand and do not match.
/// `seed` varies the irregularity per element so a row of chips is not a row
/// of copies.
pub fn hand_cut(r: f32, seed: u32) -> [Dp; 4] {
    let wobble = |k: u32| -> Dp {
        let bits = seed.wrapping_mul(0x9E37_79B9 ^ k.wrapping_mul(0x85EB_CA6B));
        let frac = ((bits >> 16) & 0xFF) as f32 / 255.0 - 0.5;
        Dp(r * (1.0 + frac * 0.34))
    };
    [wobble(1), wobble(2), wobble(3), wobble(4)]
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color(
        (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t) as u8,
        (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t) as u8,
        (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t) as u8,
        (a.3 as f32 + (b.3 as f32 - a.3 as f32) * t) as u8,
    )
}

pub fn lighten(c: Color, t: f32) -> Color {
    mix(c, Color(0xFF, 0xFF, 0xFF, 0xFF), t)
}

pub fn rect(vp: [f32; 2], s: f32, anchor: [f32; 4], offset: [f32; 4]) -> Modifier {
    let left = anchor[0] * vp[0] + offset[0] * s;
    let top = anchor[1] * vp[1] + offset[1] * s;
    let right = anchor[2] * vp[0] + offset[2] * s;
    let bottom = anchor[3] * vp[1] + offset[3] * s;
    Modifier::new()
        .absolute()
        .offset_left(Dp(left))
        .offset_top(Dp(top))
        .offset_right(Dp((vp[0] - right).max(0.0)))
        .offset_bottom(Dp((vp[1] - bottom).max(0.0)))
}

pub fn chip(bg: Color, s: f32) -> Modifier {
    let seed = u32::from(bg.0) << 16 | u32::from(bg.1) << 8 | u32::from(bg.2);
    Modifier::new()
        .background(bg)
        .border_radii(Dp(2.5 * s), INK, hand_cut(14.0, seed ^ s_hash(s)))
        .padding_values(PaddingValues {
            left: Dp(14.0 * s),
            right: Dp(14.0 * s),
            top: Dp(6.0 * s),
            bottom: Dp(6.0 * s),
        })
}

/// Buttons take an explicit seed so neighbours are not near-identical.
pub fn chunky_seeded(bg: Color, pad_x: f32, pad_y: f32, s: f32, seed: u32) -> Modifier {
    Modifier::new()
        .state_colors(StateColors {
            default: bg,
            hovered: lighten(bg, 0.08),
            focused: lighten(bg, 0.04),
            pressed: mix(bg, INK, 0.16),
            disabled: mix(bg, INK, 0.30),
            dragged: mix(bg, INK, 0.16),
        })
        .border_radii(Dp(3.0 * s), INK, hand_cut(16.0, seed))
        .padding_values(PaddingValues {
            left: Dp(pad_x * s),
            right: Dp(pad_x * s),
            top: Dp(pad_y * s),
            bottom: Dp(pad_y * s),
        })
        .shadow_with_color(Dp(0.0), Dp(5.0 * s), BUTTON_SHADOW)
        .align_items(AlignItems::CENTER)
        .justify_content(JustifyContent::CENTER)
        .focusable(true)
}

fn s_hash(s: f32) -> u32 {
    (s * 997.0) as u32
}

pub fn chunky(bg: Color, pad_x: f32, pad_y: f32, s: f32) -> Modifier {
    Modifier::new()
        .state_colors(StateColors {
            default: bg,
            hovered: lighten(bg, 0.08),
            focused: lighten(bg, 0.04),
            pressed: mix(bg, INK, 0.16),
            disabled: mix(bg, INK, 0.30),
            dragged: mix(bg, INK, 0.16),
        })
        .border(Dp(3.0 * s), INK, Dp(16.0 * s))
        .padding_values(PaddingValues {
            left: Dp(pad_x * s),
            right: Dp(pad_x * s),
            top: Dp(pad_y * s),
            bottom: Dp(pad_y * s),
        })
        .shadow_with_color(Dp(0.0), Dp(5.0 * s), BUTTON_SHADOW)
        .align_items(AlignItems::CENTER)
        .justify_content(JustifyContent::CENTER)
        .focusable(true)
}

pub fn label(m: Modifier, text: &str, size: f32, fill: Color, s: f32) -> View {
    let outline = (size / 3.0).max(2.5);
    repose_ui::Text(text.to_string())
        .size(Sp(size * s))
        .text_align(TextAlign::Center)
        .font_family(FONT)
        .color(fill)
        .outlined(0.42 * outline / size, INK)
        .single_line()
        .overflow_visible()
        .modifier(m)
}

pub fn label_plain(m: Modifier, text: &str, size: f32, fill: Color, s: f32) -> View {
    repose_ui::Text(text.to_string())
        .size(Sp(size * s))
        .text_align(TextAlign::Center)
        .font_family(FONT)
        .color(fill)
        .single_line()
        .overflow_visible()
        .modifier(m)
}

/// Display type for the title and section headings. Fredoka ships one weight, so
/// the hierarchy has to come from tracking and stroke: tight tracking and a
/// heavier faux-outline at display sizes, loosened as the size drops. Body and
/// button text stay on `label_plain`, which is what makes these read as a
/// separate tier rather than a bigger button.
pub fn display(m: Modifier, text: &str, size: f32, fill: Color, s: f32) -> View {
    let tracking = (size * -0.012).clamp(-1.2, 0.0);
    repose_ui::Text(text.to_string())
        .size(Sp(size * s))
        .line_height(Sp(size * s * 1.02))
        .letter_spacing(Sp(tracking * s))
        .text_align(TextAlign::Center)
        .font_family(FONT)
        .color(fill)
        .fill_and_stroke(0.028)
        .single_line()
        .overflow_visible()
        .modifier(m)
}

pub fn disc(vp: [f32; 2], s: f32, at: [f32; 2], r: f32, color: Color) -> View {
    RBox(
        rect(
            vp,
            s,
            [0.0; 4],
            [at[0] - r, at[1] - r, at[0] + r, at[1] + r],
        )
        .background(color)
        .clip_rounded(Dp(r * s))
        .hit_passthrough(),
    )
    .child(Spacer())
}

pub fn ring(vp: [f32; 2], s: f32, at: [f32; 2], r: f32, width: f32, color: Color) -> View {
    RBox(
        rect(
            vp,
            s,
            [0.0; 4],
            [at[0] - r, at[1] - r, at[0] + r, at[1] + r],
        )
        .border(Dp(width * s), color, Dp(r * s))
        .background(Color(0, 0, 0, 0))
        .hit_passthrough(),
    )
    .child(Spacer())
}

pub const ICON_BUTTON: f32 = 46.0;
const ICON_GLYPH: f32 = 26.0;
pub const MATERIAL_SYMBOLS: &str = "Material Symbols Outlined";

pub fn icon(name: &str, size: f32, fill: Color, s: f32) -> View {
    repose_ui::Text(name.to_string())
        .size(Sp(size * s))
        .text_align(TextAlign::Center)
        .font_family(MATERIAL_SYMBOLS)
        .color(fill)
        .single_line()
        .overflow_visible()
        .modifier(Modifier::new())
}

pub fn icon_button(
    name: &str,
    s: f32,
    action: UiAction,
    sink: &super::Sink,
    disabled: bool,
) -> View {
    let mut m = Modifier::new()
        .size(Dp(ICON_BUTTON * s), Dp(ICON_BUTTON * s))
        .background(CREAM)
        .border_radii(Dp(3.0 * s), INK, hand_cut(12.0, 0x1CE_B00))
        .state_colors(StateColors {
            default: CREAM,
            hovered: lighten(CREAM, 0.06),
            focused: lighten(CREAM, 0.03),
            pressed: mix(CREAM, INK, 0.14),
            disabled: mix(CREAM, INK, 0.30),
            dragged: mix(CREAM, INK, 0.14),
        })
        .shadow_with_color(Dp(0.0), Dp(4.0 * s), BUTTON_SHADOW)
        .align_items(AlignItems::CENTER)
        .justify_content(JustifyContent::CENTER)
        .focusable(true);
    if disabled {
        m = m.disabled();
    } else {
        m = m.on_click({
            let sink = sink.clone();
            move || sink.lock().unwrap().push(action)
        });
    }
    RBox(m).child(icon(name, ICON_GLYPH, INK, s))
}
