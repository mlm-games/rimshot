use glam::Vec2;
use repose_core::input::{PointerEvent, PointerKind};
use repose_core::prelude::{Modifier, View};
use repose_core::{Vec2 as CoreVec2, locals};
use repose_ui::{Box as RBox, Spacer, ViewExt as _};

use super::SharedUi;

/// One surface drives both platforms: the pointer position is the aim target
/// and holding it is the charge. There is no separate fire button, which is
/// what keeps the game playable with a thumb on a phone.
#[derive(Default)]
pub struct AimState {
    pub target: Vec2,
    pub held: bool,
    owner: Option<Owner>,
    scale: f32,
    seed: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Owner {
    kind: PointerKind,
    id: u64,
}

impl AimState {
    pub fn release(&mut self) {
        self.held = false;
        self.owner = None;
    }

    pub fn seed(&mut self, at: Vec2) {
        self.seed = at;
        if !self.held {
            self.target = at;
        }
    }

    pub fn fallback_target(&self) -> Vec2 {
        if self.held { self.target } else { self.seed }
    }
}

fn owner_of(event: &PointerEvent) -> Owner {
    Owner {
        kind: event.kind,
        id: event.id.0,
    }
}

fn world_pos(px: CoreVec2, scale: f32) -> Vec2 {
    let density = locals::effective_density_scale().max(1e-6);
    let scale = density * scale.max(1e-6);
    Vec2::new(px.x / scale, px.y / scale)
}

pub fn compose(ui: &SharedUi, s: f32, world_scale: f32) -> View {
    if !matches!(ui.phase, crate::sim::state::Phase::Playing) || ui.paused || ui.modal {
        ui.touch.borrow_mut().release();
        return Spacer();
    }
    let handle = ui.touch.clone();
    handle.borrow_mut().scale = world_scale;
    let zone = Modifier::new()
        .fill_max_size()
        .on_pointer_down({
            let handle = handle.clone();
            move |e: PointerEvent| {
                let mut aim = handle.borrow_mut();
                if aim.owner.is_some() {
                    return;
                }
                aim.owner = Some(owner_of(&e));
                aim.held = true;
                aim.target = world_pos(e.window_position, aim.scale);
                aim.seed = aim.target;
                e.consume();
            }
        })
        .on_pointer_move({
            let handle = handle.clone();
            move |e: PointerEvent| {
                let mut aim = handle.borrow_mut();
                if aim.owner != Some(owner_of(&e)) {
                    return;
                }
                aim.target = world_pos(e.window_position, aim.scale);
                e.consume();
            }
        })
        .on_pointer_up(release_for(&handle))
        .on_pointer_cancel(release_for(&handle));
    let _ = s;
    RBox(zone).child(Spacer())
}

fn release_for(handle: &super::TouchHandle) -> impl Fn(PointerEvent) + 'static {
    let handle = handle.clone();
    move |e: PointerEvent| {
        let mut aim = handle.borrow_mut();
        if aim.owner != Some(owner_of(&e)) {
            return;
        }
        aim.release();
    }
}
