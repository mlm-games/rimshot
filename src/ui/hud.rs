use repose_core::prelude::{Color, Modifier, View};
use repose_core::{AlignItems, Dp};
use repose_ui::{Box as RBox, Row, Spacer, ViewExt as _, ZStack};

use super::palette::*;
use super::{SharedUi, Sink, UiAction};

pub fn compose(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    if !matches!(ui.phase, crate::sim::state::Phase::Playing) {
        return Spacer();
    }
    let cluster_w = 3.0 * ICON_BUTTON + 2.0 * 12.0 + 24.0;
    let chips = Row(
        rect(vp, s, [0.0, 0.0, 1.0, 0.0], [20.0, 10.0, -cluster_w, 0.0])
            .gap(Dp(10.0 * s))
            .align_items(AlignItems::START),
    )
    .child((
        chip_view("SCORE", &ui.score.to_string(), SAND_LIT, s),
        chip_view("LEVEL", &ui.level.to_string(), PLAYER, s),
        chip_view("LEFT", &ui.targets_left.to_string(), CREAM, s),
        shots(ui, s),
        chain(ui, s),
    ));
    let cluster = Row(rect(
        vp,
        s,
        [1.0, 0.0, 1.0, 0.0],
        [-(3.0 * ICON_BUTTON + 2.0 * 12.0), 10.0, -12.0, 0.0],
    )
    .gap(Dp(12.0 * s))
    .align_items(AlignItems::START))
    .child((
        icon_button("pause", s, UiAction::Pause, sink, ui.paused),
        icon_button(
            if ui.muted { "volume_off" } else { "volume_up" },
            s,
            UiAction::Mute,
            sink,
            false,
        ),
        icon_button("menu", s, UiAction::Menu, sink, false),
    ));
    ZStack(Modifier::new().fill_max_size()).child(vec![chips, cluster])
}

/// The shot budget is the only resource in the game, so it gets a dedicated
/// readout and turns coral once it is down to a couple of shots.
fn shots(ui: &SharedUi, s: f32) -> View {
    let low = ui.shots_left <= 3;
    RBox(chip(if low { CORAL } else { CREAM }, s)).child(
        Row(Modifier::new()
            .gap(Dp(7.0 * s))
            .align_items(AlignItems::CENTER))
        .child((
            label(Modifier::new(), "SHOTS", 15.0, CREAM, s),
            label(
                Modifier::new(),
                &ui.shots_left.max(0).to_string(),
                27.0,
                CREAM,
                s,
            ),
        )),
    )
}

fn chain(ui: &SharedUi, s: f32) -> View {
    if ui.chain < 2 {
        return Spacer();
    }
    RBox(chip(GREEN, s)).child(
        Row(Modifier::new()
            .gap(Dp(7.0 * s))
            .align_items(AlignItems::CENTER))
        .child((
            label(Modifier::new(), "CHAIN", 15.0, CREAM, s),
            label(Modifier::new(), &format!("x{}", ui.chain), 27.0, CREAM, s),
        )),
    )
}

fn chip_view(label_text: &str, value: &str, bg: Color, s: f32) -> View {
    RBox(chip(bg, s)).child(
        Row(Modifier::new()
            .gap(Dp(7.0 * s))
            .align_items(AlignItems::CENTER))
        .child((
            label(Modifier::new(), label_text, 15.0, CREAM, s),
            label(Modifier::new(), value, 27.0, CREAM, s),
        )),
    )
}
