use bevy_ecs::prelude::*;
use glam::Vec2;
use repame_actors::{PlayerHostRef, actors_view, host_from_str};
use repose_core::RenderContext;
use repose_core::{
    Alignment,
    prelude::{Dp, Modifier, View},
};
use repose_ui::{Box as RBox, ViewExt as _, ZStack};

use crate::sim::state::{
    Arena, BURST_LIFE, InputState, Pivot, Pops, RunState, SHOT_R, Shot, TARGET_ENTER, TARGET_R,
    Target,
};
use crate::ui::palette::{self, CYAN, GOLD, INK, SKY_DARK};

const BACKDROP: &str = include_str!("../assets/rigs/backdrop.ren");
const BLOB: &str = include_str!("../assets/rigs/blob.ren");
const BLOB_PUPILS: &str = include_str!("../assets/rigs/blob_pupils.ren");
const COIN: &str = include_str!("../assets/rigs/coin.ren");
const BURST: &str = include_str!("../assets/rigs/burst.ren");
const GRUNT: &str = include_str!("../assets/rigs/grunt.ren");

const SHOT_SLOTS: usize = 24;
const TARGET_SLOTS: usize = 24;
const BURST_SLOTS: usize = 16;
const AIM_DOTS: usize = 6;
const PUPIL_LOOK: f32 = 2.6;

pub struct Rigs {
    backdrop: PlayerHostRef,
    pivot: PlayerHostRef,
    pivot_pupils: PlayerHostRef,
    shots: Vec<PlayerHostRef>,
    targets: Vec<PlayerHostRef>,
    bursts: Vec<PlayerHostRef>,
}

impl Default for Rigs {
    fn default() -> Self {
        Self::new()
    }
}

impl Rigs {
    pub fn new() -> Self {
        let rig = |name: &str, source: &str| {
            host_from_str(source)
                .unwrap_or_else(|error| panic!("rig {name} did not parse: {error}"))
        };
        Self {
            backdrop: rig("backdrop", BACKDROP),
            pivot: rig("blob", BLOB),
            pivot_pupils: rig("blob_pupils", BLOB_PUPILS),
            shots: (0..SHOT_SLOTS).map(|_| rig("coin", COIN)).collect(),
            targets: (0..TARGET_SLOTS).map(|_| rig("grunt", GRUNT)).collect(),
            bursts: (0..BURST_SLOTS).map(|_| rig("burst", BURST)).collect(),
        }
    }

    pub fn tick(&mut self, steps: u32) {
        if steps == 0 {
            return;
        }
        let dt = f64::from(steps) / 60.0;
        for host in [&self.backdrop, &self.pivot, &self.pivot_pupils]
            .into_iter()
            .chain(&self.shots)
            .chain(&self.targets)
            .chain(&self.bursts)
        {
            host.borrow_mut().tick_playback_fixed(dt);
        }
    }

    pub fn world_view(&self, world: &mut World, ctx: &RenderContext, vp: [f32; 2]) -> View {
        let s = grid_scale(vp);
        let shake = shake_offset(world, s);
        let mut layers =
            vec![RBox(cover_box(vp)).child(actors_view(self.backdrop.clone(), ctx.clone()))];
        layers.extend(wall_layer(world, vp, s, shake));
        layers.extend(actors(
            world,
            ctx,
            vp,
            s,
            shake,
            &self.targets,
            &self.shots,
            &self.bursts,
        ));
        if let Some(guide) = aim_guide(world, vp, s, shake) {
            layers.push(guide);
        }
        if let Some((pos, charge, look)) = pivot_body(world) {
            let size = crate::sim::state::PIVOT_R * (1.0 + 0.05 * charge) * 2.0;
            layers.push(actor(&self.pivot, pos + shake, size, 1.0, vp, s, ctx));
            layers.push(actor(
                &self.pivot_pupils,
                pos + shake + look * PUPIL_LOOK,
                size,
                1.0,
                vp,
                s,
                ctx,
            ));
        }
        ZStack(
            Modifier::new()
                .fill_max_size()
                .content_alignment(Alignment::Center),
        )
        .child(layers)
    }
}

fn actors(
    world: &mut World,
    ctx: &RenderContext,
    vp: [f32; 2],
    s: f32,
    shake: Vec2,
    targets: &[PlayerHostRef],
    shots: &[PlayerHostRef],
    bursts: &[PlayerHostRef],
) -> Vec<View> {
    let mut layers = Vec::new();
    if world.resource::<RunState>().playing() {
        for (target, host) in world.query::<&Target>().iter(world).zip(targets.iter()) {
            let enter = entrance(target.entered / TARGET_ENTER);
            // A damaged target shrinks, so armour reads at a glance.
            let armour = f32::from(target.hp < target.max_hp);
            let size = TARGET_R * 2.0 * enter * (1.0 - 0.16 * armour);
            let blink = if target.hurt > 0.0 { 0.55 } else { 1.0 };
            layers.push(actor(host, target.pos + shake, size, blink, vp, s, ctx));
        }
        for (shot, host) in world.query::<&Shot>().iter(world).zip(shots.iter()) {
            let stretch = 1.0 + 0.9 * (shot.vel.length() / 3000.0).min(1.0);
            layers.push(actor(
                host,
                shot.pos + shake,
                SHOT_R * 2.0 * stretch,
                0.95,
                vp,
                s,
                ctx,
            ));
        }
    }
    for (index, (pos, t)) in world.resource::<Pops>().bursts.iter().enumerate() {
        let frac = 1.0 - (t / BURST_LIFE).clamp(0.0, 1.0);
        layers.push(actor(
            &bursts[index % BURST_SLOTS],
            *pos + shake,
            TARGET_R * 2.0 * (1.5 + frac * 1.7),
            burst_alpha(frac),
            vp,
            s,
            ctx,
        ));
    }
    layers
}

/// The dotted aim line plus a charge bead. In a banking game the player has to
/// read the heading before the shot exists, so this has to be drawn even when
/// nothing is in flight.
fn aim_guide(world: &mut World, vp: [f32; 2], s: f32, shake: Vec2) -> Option<View> {
    if !world.resource::<RunState>().playing() {
        return None;
    }
    let entity = crate::sim::state::pivot_entity(world)?;
    let target = world.resource::<InputState>().aim_target;
    let charge = world.get::<Pivot>(entity)?.charge;
    let pos = world.get::<Pivot>(entity)?.pos;
    let dir = (target - pos).normalize_or_zero();
    if dir == Vec2::ZERO {
        return None;
    }
    let mut layers: Vec<View> = Vec::with_capacity(AIM_DOTS + 2);
    for index in 0..AIM_DOTS {
        let at = pos + dir * (crate::sim::state::PIVOT_R + 26.0 + index as f32 * 30.0);
        layers.push(palette::disc(
            vp,
            s,
            (at + shake).to_array(),
            4.0 - index as f32 * 0.4,
            CYAN,
        ));
    }
    let bead = pos + dir * (crate::sim::state::PIVOT_R + 26.0 + charge * 30.0 * AIM_DOTS as f32);
    layers.push(palette::disc(vp, s, (bead + shake).to_array(), 7.0, GOLD));
    layers.push(palette::disc(
        vp,
        s,
        (pos + shake).to_array(),
        crate::sim::state::PIVOT_R + 3.0,
        INK,
    ));
    Some(ZStack(Modifier::new().fill_max_size()).child(layers))
}

fn wall_layer(world: &mut World, vp: [f32; 2], s: f32, shake: Vec2) -> Vec<View> {
    world
        .resource::<Arena>()
        .walls
        .iter()
        .map(|wall| {
            let half = wall.half;
            RBox(
                palette::rect(
                    vp,
                    s,
                    [0.0; 4],
                    [
                        wall.center.x - half.x + shake.x,
                        wall.center.y - half.y + shake.y,
                        wall.center.x + half.x + shake.x,
                        wall.center.y + half.y + shake.y,
                    ],
                )
                .background(SKY_DARK)
                .border(Dp(2.5), INK, Dp(8.0))
                .hit_passthrough(),
            )
            .child(repose_ui::Spacer())
        })
        .collect()
}

fn shake_offset(world: &mut World, s: f32) -> Vec2 {
    let run = world.resource::<RunState>();
    if run.shake < 0.01 {
        return Vec2::ZERO;
    }
    let a = run.level_time * 47.0;
    Vec2::new(a.sin(), a.cos() * 0.6) * run.shake * 11.0 * s
}

fn actor(
    host: &PlayerHostRef,
    pos: Vec2,
    size: f32,
    alpha: f32,
    vp: [f32; 2],
    s: f32,
    ctx: &RenderContext,
) -> View {
    let half = size * 0.5;
    let mut m = palette::rect(
        vp,
        s,
        [0.0; 4],
        [pos.x - half, pos.y - half, pos.x + half, pos.y + half],
    );
    if alpha < 1.0 {
        m = m.alpha(alpha.clamp(0.0, 1.0));
    }
    RBox(m).child(actors_view(host.clone(), ctx.clone()))
}

pub fn grid_scale(vp: [f32; 2]) -> f32 {
    (vp[0] / crate::ui::DESIGN[0])
        .max(vp[1] / crate::ui::DESIGN[1])
        .max(1e-6)
}

pub fn field_size(vp: [f32; 2]) -> [f32; 2] {
    let s = grid_scale(vp);
    [vp[0] / s, vp[1] / s]
}

fn cover_box(vp: [f32; 2]) -> Modifier {
    let aspect = crate::ui::DESIGN[0] / crate::ui::DESIGN[1];
    let w = vp[0].max(vp[1] * aspect);
    let h = vp[1].max(vp[0] / aspect);
    Modifier::new().size(Dp(w), Dp(h))
}

fn entrance(age: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let t = age.clamp(0.0, 1.0);
    let u = t - 1.0;
    1.0 + C3 * u * u * u + C1 * u * u
}

fn burst_alpha(frac: f32) -> f32 {
    const FADE_START: f32 = 0.45;
    if frac <= FADE_START {
        return 1.0;
    }
    let u = (frac - FADE_START) / (1.0 - FADE_START);
    (1.0 - u * u).clamp(0.0, 1.0)
}

fn pivot_body(world: &mut World) -> Option<(Vec2, f32, Vec2)> {
    let mut q = world.query::<&Pivot>();
    let body = q.iter(world).next()?;
    let target = world.resource::<InputState>().aim_target;
    let dir = (target - body.pos).normalize_or_zero();
    let look = if dir == Vec2::ZERO { Vec2::NEG_Y } else { dir };
    Some((body.pos, body.charge, look))
}
