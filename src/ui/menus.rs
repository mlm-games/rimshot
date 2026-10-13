use repose_core::prelude::{AlignItems, Color, Dp, Modifier, View};
use repose_core::{JustifyContent, PaddingValues};
use repose_ui::{Box as RBox, Column, ViewExt as _};

use super::palette::*;
use super::{SharedUi, Sink, UiAction};

const CARD_TINTS: [Color; 3] = [GOLD, CYAN, GREEN];

pub fn compose_main(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    let content = Column(
        Modifier::new()
            .gap(Dp(10.0 * s))
            .align_items(AlignItems::CENTER),
    )
    .child((
        centered("RIMSHOT", 62.0, s),
        centered("HOLD TO CHARGE. LET GO TO BANK THE SHOT.", 18.0, s),
        centered("CLEAR EVERY MARK BEFORE YOUR SHOTS RUN OUT.", 18.0, s),
        chip_row("BEST", &ui.best.to_string(), GOLD, s),
        button("PLAY", GOLD, 34.0, s, UiAction::Play, sink, false),
        button(
            if ui.muted { "SOUND OFF" } else { "SOUND ON" },
            CORAL,
            20.0,
            s,
            UiAction::Mute,
            sink,
            false,
        ),
    ));
    panel(vp, s, content)
}

/// Three cards, one tap. Choosing is the only decision between bursts, so the
/// panel has to be readable in under a second.
pub fn compose_upgrade(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    let cards: Vec<View> = ui
        .upgrades
        .iter()
        .enumerate()
        .map(|(index, upgrade)| {
            let body = Column(
                Modifier::new()
                    .gap(Dp(4.0 * s))
                    .align_items(AlignItems::CENTER),
            )
            .child((
                label_plain(Modifier::new(), upgrade.title(), 22.0, INK, s),
                label_plain(Modifier::new(), upgrade.blurb(), 14.0, INK, s),
            ));
            let m = chunky_seeded(
                CARD_TINTS[index % CARD_TINTS.len()],
                20.0,
                14.0,
                s,
                seed_of(upgrade.title(), CARD_TINTS[index % CARD_TINTS.len()]),
            )
            .on_click({
                let sink = sink.clone();
                move || sink.lock().unwrap().push(UiAction::Upgrade(index as u8))
            });
            RBox(m).child(body)
        })
        .collect();
    let content = Column(
        Modifier::new()
            .gap(Dp(14.0 * s))
            .align_items(AlignItems::CENTER),
    )
    .child((
        centered("ARENA CLEAR", 44.0, s),
        centered(&format!("LEVEL {} DONE. PICK ONE.", ui.level), 17.0, s),
        Column(Modifier::new().gap(Dp(10.0 * s))).child(cards),
    ));
    panel(vp, s, content)
}

pub fn compose_death(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    let can_revive = ui.revives_left > 0 && !ui.revive_pending;
    let mut rows: Vec<View> = vec![
        centered("OUT OF SHOTS", 44.0, s),
        chip_row("SCORE", &ui.score.to_string(), SAND_LIT, s),
        chip_row("LEVEL", &ui.level.to_string(), PLAYER, s),
        chip_row("CHAIN", &format!("x{}", ui.chain), GREEN, s),
        chip_row("BEST", &ui.best.to_string(), CREAM, s),
    ];
    rows.push(if ui.record {
        centered("NEW RECORD", 21.0, s)
    } else {
        centered("", 21.0, s)
    });
    rows.push(button(
        if ui.revive_pending {
            "LOADING AD..."
        } else {
            "REVIVE (WATCH AD)"
        },
        GOLD,
        25.0,
        s,
        UiAction::Revive,
        sink,
        !can_revive,
    ));
    rows.push(button(
        "RETRY",
        PLAYER,
        25.0,
        s,
        UiAction::Retry,
        sink,
        false,
    ));
    rows.push(button("MENU", CORAL, 20.0, s, UiAction::Menu, sink, false));
    panel(
        vp,
        s,
        Column(
            Modifier::new()
                .gap(Dp(10.0 * s))
                .align_items(AlignItems::CENTER),
        )
        .child(rows),
    )
}

pub fn compose_pause(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    let content = Column(
        Modifier::new()
            .gap(Dp(10.0 * s))
            .align_items(AlignItems::CENTER),
    )
    .child((
        centered("PAUSED", 56.0, s),
        chip_row("SCORE", &ui.score.to_string(), GOLD, s),
        button("RESUME", GREEN, 28.0, s, UiAction::Pause, sink, false),
        button("MENU", CORAL, 20.0, s, UiAction::Menu, sink, false),
    ));
    panel(vp, s, content)
}

/// Distinct corners per card so successive panels are not the same shape twice.
fn seed_of(text: &str, bg: Color) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for byte in text.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(16_777_619);
    }
    h ^ (u32::from(bg.0) << 8 | u32::from(bg.2))
}

fn panel(vp: [f32; 2], s: f32, content: View) -> View {
    let card = RBox(
        Modifier::new()
            .align_self_center()
            .background(CREAM)
            .border_radii(Dp(4.0 * s), INK, hand_cut(24.0, 0x09E1_D0A5))
            .shadow_with_color(Dp(0.0), Dp(6.0 * s), BUTTON_SHADOW)
            .padding_values(PaddingValues {
                left: Dp(44.0 * s),
                right: Dp(44.0 * s),
                top: Dp(30.0 * s),
                bottom: Dp(34.0 * s),
            }),
    )
    .child(content);
    let _ = vp;
    RBox(
        Modifier::new()
            .fill_max_size()
            .background(SCRIM)
            .align_items(AlignItems::CENTER)
            .justify_content(JustifyContent::CENTER)
            .input_blocker(),
    )
    .child(card)
}

/// Headings and the wordmark get display type; instructions, chip rows and
/// button text stay plain so the page has a type hierarchy.
fn centered(text: &str, size: f32, s: f32) -> View {
    if size >= 34.0 {
        display(Modifier::new(), text, size, INK, s)
    } else {
        label_plain(Modifier::new(), text, size, INK, s)
    }
}

fn chip_row(label_text: &str, value: &str, bg: Color, s: f32) -> View {
    RBox(chip(bg, s)).child(label_plain(
        Modifier::new(),
        &format!("{label_text}: {value}"),
        22.0,
        INK,
        s,
    ))
}

fn button(
    text: &str,
    bg: Color,
    font_size: f32,
    s: f32,
    action: UiAction,
    sink: &Sink,
    disabled: bool,
) -> View {
    let mut m = chunky_seeded(bg, 24.0, 11.0, s, seed_of(text, bg));
    if disabled {
        m = m.disabled();
    } else {
        m = m.on_click({
            let sink = sink.clone();
            move || sink.lock().unwrap().push(action)
        });
    }
    RBox(m).child(label_plain(Modifier::new(), text, font_size, INK, s))
}
