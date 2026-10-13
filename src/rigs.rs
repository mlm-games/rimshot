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
use crate::ui::palette::{self, BLOCK, CYAN, GOLD, INK, PLAYER_LIT};

const BACKDROP: &str = include_str!("../assets/rigs/backdrop.ren");
const TURRET: &str = include_str!("../assets/rigs/turret.ren");
const PELLET: &str = include_str!("../assets/rigs/pellet.ren");
const BURST: &str = include_str!("../assets/rigs/burst.ren");
const TARGET: &str = include_str!("../assets/rigs/target.ren");

const SHOT_SLOTS: usize = 24;
const TARGET_SLOTS: usize = 24;
const BURST_SLOTS: usize = 16;
const AIM_DOTS: usize = 6;

pub struct Rigs {
    backdrop: PlayerHostRef,
    pivot: PlayerHostRef,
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
            pivot: rig("turret", TURRET),
            shots: (0..SHOT_SLOTS).map(|_| rig("pellet", PELLET)).collect(),
            targets: (0..TARGET_SLOTS).map(|_| rig("target", TARGET)).collect(),
            bursts: (0..BURST_SLOTS).map(|_| rig("burst", BURST)).collect(),
        }
    }

    pub fn tick(&mut self, steps: u32) {
        if steps == 0 {
            return;
        }
        let dt = f64::from(steps) / 60.0;
        for host in [&self.backdrop, &self.pivot]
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
        if let Some((pos, charge)) = pivot_body(world) {
            let size = crate::sim::state::PIVOT_R * (1.0 + 0.05 * charge) * 2.0;
            layers.push(actor(&self.pivot, pos + shake, size, 1.0, vp, s, ctx));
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

/// In a banking game the player must read the heading before the shot exists,
/// so this stays drawn even with nothing in flight, and it gets louder and
/// longer as the shot fills.
fn aim_guide(world: &mut World, vp: [f32; 2], s: f32, shake: Vec2) -> Option<View> {
    if !world.resource::<RunState>().playing() {
        return None;
    }
    let entity = crate::sim::state::pivot_entity(world)?;
    let target = world.resource::<InputState>().aim_target;
    let pivot = world.get::<Pivot>(entity)?;
    let charge = pivot.charge;
    let pos = pivot.pos;
    let dir = (target - pos).normalize_or_zero();
    if dir == Vec2::ZERO {
        return None;
    }
    let reach = 34.0 + charge * 30.0 * AIM_DOTS as f32;
    let mut layers: Vec<View> = Vec::with_capacity(AIM_DOTS + 3);
    for index in 0..AIM_DOTS {
        let frac = index as f32 / AIM_DOTS as f32;
        let at = pos + dir * (crate::sim::state::PIVOT_R + 26.0 + frac * reach);
        let radius = 5.0 - frac * 1.8 + charge * 1.5;
        let tint = palette::mix(CYAN, GOLD, charge * frac);
        layers.push(palette::disc(vp, s, (at + shake).to_array(), radius, tint));
    }
    let bead = pos + dir * (crate::sim::state::PIVOT_R + 22.0 + reach);
    layers.push(palette::disc(
        vp,
        s,
        (bead + shake).to_array(),
        8.0 + 3.5 * charge,
        GOLD,
    ));
    layers.push(palette::ring(
        vp,
        s,
        (pos + shake).to_array(),
        crate::sim::state::PIVOT_R + 6.0 + 6.0 * charge,
        3.0,
        if charge > 0.02 { GOLD } else { PLAYER_LIT },
    ));
    Some(ZStack(Modifier::new().fill_max_size()).child(layers))
}

/// Blocks are sandstone, so they get hand-cut corners and a lit top edge rather
/// than a uniform rounded square. The seed is the block's position, so the same
/// block keeps its shape across frames instead of jittering every tick.
fn wall_layer(world: &mut World, vp: [f32; 2], s: f32, shake: Vec2) -> Vec<View> {
    world
        .resource::<Arena>()
        .walls
        .iter()
        .enumerate()
        .map(|(index, wall)| {
            let half = wall.half;
            let seed =
                (wall.center.x as i32 as u32) << 8 | (wall.center.y as i32 as u32) ^ index as u32;
            let lit = RBox(
                palette::rect(
                    vp,
                    s,
                    [0.0; 4],
                    [
                        wall.center.x - half.x * 0.74 + shake.x,
                        wall.center.y - half.y + shake.y,
                        wall.center.x + half.x * 0.74 + shake.x,
                        wall.center.y - half.y * 0.62 + shake.y,
                    ],
                )
                .background(palette::BLOCK_LIT)
                .hit_passthrough(),
            )
            .child(repose_ui::Spacer());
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
                .background(BLOCK)
                .border_radii(Dp(2.5 * s), INK, palette::hand_cut(8.0, seed))
                .hit_passthrough(),
            )
            .child((lit, repose_ui::Spacer()))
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

fn pivot_body(world: &mut World) -> Option<(Vec2, f32)> {
    let mut q = world.query::<&Pivot>();
    let body = q.iter(world).next()?;
    Some((body.pos, body.charge))
}
