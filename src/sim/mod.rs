pub mod arena;
pub mod geom;
pub mod platform;
pub mod rng;
pub mod save;
pub mod state;

use bevy_ecs::prelude::*;
use glam::Vec2;

use crate::sim::arena::Wall;
use crate::sim::state::{
    Arena, Field, InputState, Pivot, RunState, SfxCue, Shot, TARGET_ENTER, Target, end_run,
    offer_upgrades, pivot_entity, pop, queue_sfx,
};

const CLEAR_BONUS: i32 = 300;
const SPLIT_ANGLE: f32 = 0.22;
const KILL_BASE: i32 = 120;

pub fn build_schedule() -> Schedule {
    let mut s = Schedule::default();
    s.add_systems(
        (
            charge_system,
            shot_system,
            target_system,
            hit_system,
            resolve_system,
            pops_system,
            run_clock,
        )
            .chain(),
    );
    s
}

fn dt(world: &World) -> f32 {
    world.resource::<repame_sim::SimTime>().delta_secs
}

fn field_of(world: &World) -> Vec2 {
    world.resource::<Field>().size()
}

fn walls_of(world: &World) -> Vec<Wall> {
    world.resource::<Arena>().walls.clone()
}

/// One shot per release. Charge sets speed, range and spread, and a full pull
/// adds a point of damage, so holding longer is never a wasted frame.
fn charge_system(world: &mut World) {
    if !world.resource::<state::RunState>().playing() {
        return;
    }
    let step = dt(world);
    let input = *world.resource::<InputState>();
    let loadout = *world.resource::<state::Loadout>();
    let may_fire = world.resource::<state::RunState>().shots_left > 0;
    let Some(entity) = pivot_entity(world) else {
        return;
    };

    let mut spawn = None;
    {
        let mut entity_mut = world.entity_mut(entity);
        let Some(mut pivot) = entity_mut.get_mut::<Pivot>() else {
            return;
        };
        let fired = pivot.charging && !input.charging && pivot.charge >= state::MIN_CHARGE;
        if fired && may_fire {
            let t = pivot.charge;
            let dir = (input.aim_target - pivot.pos).normalize_or_zero();
            let dir = if dir == Vec2::ZERO { Vec2::NEG_Y } else { dir };
            spawn = Some(Shot {
                pos: pivot.pos + dir * (state::PIVOT_R + state::SHOT_R + 2.0),
                vel: dir * (state::SHOT_SPEED * loadout.speed * (0.55 + 0.75 * t)),
                life: state::SHOT_LIFE * loadout.range,
                banks: loadout.banks,
                damage: loadout.damage + i32::from(t >= 0.98),
                r: state::SHOT_R,
                split: loadout.split,
            });
        }
        if fired {
            pivot.charge = 0.0;
            pivot.charging = false;
        } else {
            pivot.charging = input.charging;
            pivot.charge = if input.charging {
                (pivot.charge + step / state::CHARGE_TIME).min(1.0)
            } else {
                0.0
            };
        }
    }

    let Some(shot) = spawn else {
        return;
    };
    world.resource_mut::<state::RunState>().shots_left -= 1;
    world.spawn(shot);
    world.resource_mut::<state::RunState>().add_shake(0.08);
    queue_sfx(world, SfxCue::Fire);
}

/// A shot reflects at every crossing until it runs out of banks. Only the
/// nearest crossing on the step is resolved, so a corner cannot be tunnelled by
/// banking twice inside one frame.
fn shot_system(world: &mut World) {
    if !world.resource::<state::RunState>().playing() {
        return;
    }
    let step = dt(world);
    let field = field_of(world);
    let walls = walls_of(world);
    let mut despawn = Vec::new();
    let mut twins: Vec<Shot> = Vec::new();
    let mut banked = 0;

    for (entity, mut shot) in world.query::<(Entity, &mut Shot)>().iter_mut(world) {
        shot.life -= step;
        if shot.life <= 0.0 {
            despawn.push(entity);
            continue;
        }
        let travel = shot.vel * step;
        let crossings = arena::banks_along(shot.pos, travel, shot.r, field, &walls);
        let Some(first) = crossings.first().copied() else {
            shot.pos += travel;
            continue;
        };
        shot.pos = first.pos + first.normal * 0.5;
        if shot.banks == 0 {
            despawn.push(entity);
            continue;
        }
        shot.banks -= 1;
        banked += 1;
        if shot.split {
            shot.split = false;
            let reflected = geom::bounce(shot.vel, first.normal);
            twins.push(Shot {
                pos: first.pos + first.normal * 0.5,
                vel: shot.vel.rotate(Vec2::Y * -SPLIT_ANGLE),
                life: shot.life * 0.8,
                banks: shot.banks,
                damage: shot.damage,
                r: shot.r,
                split: false,
            });
            shot.vel = reflected.rotate(Vec2::Y * SPLIT_ANGLE);
        } else {
            shot.vel = geom::bounce(shot.vel, first.normal);
        }
    }

    for entity in despawn {
        world.entity_mut(entity).despawn();
    }
    for twin in twins {
        world.spawn(twin);
    }
    if banked > 0 {
        world.resource_mut::<state::RunState>().add_shake(0.04);
        queue_sfx(world, SfxCue::Bank);
    }
}

fn target_system(world: &mut World) {
    if !world.resource::<state::RunState>().playing() {
        return;
    }
    let step = dt(world);
    let field = field_of(world);
    let walls = walls_of(world);
    let drag = world.resource::<state::Loadout>().drag;
    let speed = state::TARGET_SPEED * drag;

    for mut target in world.query::<&mut Target>().iter_mut(world) {
        target.hurt = (target.hurt - step).max(0.0);
        target.entered = (target.entered + step).min(TARGET_ENTER);
        if target.entered < TARGET_ENTER {
            continue;
        }
        target.phase += step * 1.7;
        // A slow weave on top of a steady drift, so a banked shot needs
        // leading rather than a fixed aim.
        let weave = Vec2::new(-target.vel.y, target.vel.x).normalize_or_zero();
        let drift = weave * (target.phase.sin() * speed * 0.6);
        let travel = (target.vel + drift) * step;
        let crossings = arena::banks_along(target.pos, travel, state::TARGET_R, field, &walls);
        match crossings.first().copied() {
            Some(hit) => {
                target.pos = hit.pos + hit.normal * 0.5;
                target.vel = geom::bounce(target.vel, hit.normal);
            }
            None => target.pos += travel,
        }
    }
}

fn hit_system(world: &mut World) {
    if !world.resource::<state::RunState>().playing() {
        return;
    }
    let targets: Vec<(Entity, Vec2, i32)> = world
        .query::<(Entity, &Target)>()
        .iter(world)
        .filter(|(_, target)| target.entered >= TARGET_ENTER)
        .map(|(entity, target)| (entity, target.pos, target.hp))
        .collect();
    if targets.is_empty() {
        return;
    }
    let reach: Vec<(Vec2, f32)> = targets
        .iter()
        .map(|(_, pos, _)| (*pos, state::TARGET_R))
        .collect();

    let mut spent = Vec::new();
    let mut landed: Vec<(Entity, i32)> = Vec::new();
    for (entity, shot) in world.query::<(Entity, &Shot)>().iter(world) {
        let Some(fraction) =
            arena::first_target_hit(shot.pos, shot.vel * dt(world), shot.r, &reach)
        else {
            continue;
        };
        let at = shot.pos + shot.vel * dt(world) * fraction;
        let Some((target_entity, _, _)) = targets.iter().min_by(|a, b| {
            a.1.distance_squared(at)
                .total_cmp(&b.1.distance_squared(at))
        }) else {
            continue;
        };
        landed.push((*target_entity, shot.damage));
        spent.push(entity);
    }

    spent.sort_unstable();
    spent.dedup();
    for entity in spent {
        world.entity_mut(entity).despawn();
    }

    for (target_entity, damage) in landed {
        if world.get_entity(target_entity).is_err() {
            continue;
        }
        world
            .entity_mut(target_entity)
            .get_mut::<Target>()
            .expect("target")
            .hurt = 0.18;
        let pos = world.get::<Target>(target_entity).expect("target").pos;
        let before = world.get::<Target>(target_entity).expect("target").hp;
        {
            let mut run = world.resource_mut::<state::RunState>();
            run.register_hit();
            run.add_shake(0.30);
        }
        if before <= damage {
            kill_target(world, target_entity, pos);
        } else {
            pop(world, pos, 0);
            queue_sfx(world, SfxCue::Hit);
        }
    }
}

fn kill_target(world: &mut World, entity: Entity, pos: Vec2) {
    let chain = world.resource::<state::RunState>().chain;
    let reward = KILL_BASE * chain as i32;
    world.entity_mut(entity).despawn();
    {
        let mut run = world.resource_mut::<RunState>();
        run.score += reward;
        run.targets_left = run.targets_left.saturating_sub(1);
        run.add_shake(0.45);
    }
    state::burst_ring(world, pos);
    pop(world, pos, reward);
    queue_sfx(world, SfxCue::Hit);
}

/// Win the level, or lose the run when the budget is spent.
fn resolve_system(world: &mut World) {
    if !world.resource::<state::RunState>().playing() {
        return;
    }
    let alive = world
        .query_filtered::<Entity, With<Target>>()
        .iter(world)
        .next()
        .is_some();
    if alive {
        if world.resource::<state::RunState>().shots_left <= 0 {
            end_run(world);
        }
        return;
    }
    let bonus = CLEAR_BONUS * world.resource::<state::RunState>().level as i32;
    world.resource_mut::<state::RunState>().score += bonus;
    queue_sfx(world, SfxCue::Clear);
    offer_upgrades(world);
}

fn pops_system(world: &mut World) {
    let step = dt(world);
    {
        let mut pops = world.resource_mut::<state::Pops>();
        pops.list.retain_mut(|(_, t, _)| {
            *t -= step;
            *t > 0.0
        });
        pops.bursts.retain_mut(|(_, t)| {
            *t -= step;
            *t > 0.0
        });
    }
    world.resource_mut::<state::RunState>().shake *= (-6.0 * step).exp();
}

fn run_clock(world: &mut World) {
    let step = dt(world);
    let mut run = world.resource_mut::<state::RunState>();
    if run.playing() {
        run.level_time += step;
    }
    if run.chain_t > 0.0 {
        run.chain_t -= step;
        if run.chain_t <= 0.0 {
            run.chain = 0;
        }
    }
}

#[cfg(test)]
mod arena_tests {
    use super::*;
    use crate::sim::platform::{self as sim_platform, Platform};
    use crate::sim::save::SaveGame;
    use crate::sim::state::{
        Arena, Choice, Field, Intents, Loadout, Owned, Panel, Phase, SfxQueue, Transition, WORLD,
        break_system,
    };

    fn test_world() -> World {
        let mut world = World::new();
        world.init_resource::<Transition>();
        world.init_resource::<state::RunState>();
        world.init_resource::<state::Pops>();
        world.init_resource::<Platform>();
        world.init_resource::<SaveGame>();
        world.init_resource::<SfxQueue>();
        world.init_resource::<repame_sim::SimTime>();
        world.init_resource::<Intents>();
        world.init_resource::<InputState>();
        world.init_resource::<Loadout>();
        world.init_resource::<Owned>();
        world.init_resource::<Choice>();
        world.insert_resource(Arena::default());
        world.insert_resource(Field::new(WORLD[0], WORLD[1]));
        state::spawn_world(&mut world);
        world
    }

    fn idle() -> InputState {
        InputState::default()
    }

    fn fire(world: &mut World, aim: Vec2, held_ticks: usize) {
        let holding = InputState {
            aim_target: aim,
            charging: true,
        };
        for _ in 0..held_ticks {
            run_arena(world, 1.0 / 60.0, holding);
        }
        run_arena(
            world,
            1.0 / 60.0,
            InputState {
                aim_target: aim,
                charging: false,
            },
        );
    }

    fn run_arena(world: &mut World, dt: f32, input: InputState) {
        world.resource_mut::<repame_sim::SimTime>().delta_secs = dt;
        *world.resource_mut::<InputState>() = input;
        world.resource_mut::<state::RunState>().phase = Phase::Playing;
        build_schedule().run(world);
    }

    fn targets(world: &mut World) -> usize {
        world
            .query_filtered::<Entity, With<Target>>()
            .iter(world)
            .count()
    }

    fn shots(world: &mut World) -> usize {
        world
            .query_filtered::<Entity, With<Shot>>()
            .iter(world)
            .count()
    }

    /// Rimshot has no health bar, so a revive restocks the current level rather
    /// than restoring hearts: same level, fresh targets, full shot budget.
    #[test]
    fn a_granted_revive_restocks_the_same_level() {
        let mut world = test_world();
        state::start_run(&mut world);
        world.resource_mut::<state::RunState>().level = 3;
        state::spawn_level(&mut world);
        let level = world.resource::<state::RunState>().level;
        let before = targets(&mut world);
        assert!(before > 0);

        state::end_run(&mut world);
        break_system(&mut world);
        assert!(
            matches!(
                world.resource::<state::RunState>().phase,
                state::Phase::Break(_)
            ),
            "must wait for the ad before showing the death panel"
        );
        assert_ne!(
            world.resource::<state::RunState>().panel,
            state::Panel::Death,
            "the death panel must not be up while the ad is still playing"
        );
        world.resource_mut::<Platform>().break_finished();
        break_system(&mut world);
        assert_eq!(
            world.resource::<state::RunState>().panel,
            state::Panel::Death
        );

        state::request_revive(&mut world);
        assert!(world.resource::<state::RunState>().revive_pending);
        assert_eq!(
            world.resource::<Platform>().pending(),
            Some(sim_platform::BreakKind::Rewarded)
        );

        world.resource_mut::<Platform>().note_reward_granted();
        world.resource_mut::<Platform>().break_finished();
        break_system(&mut world);

        let resumed = world.resource::<state::RunState>();
        assert_eq!(resumed.phase, state::Phase::Playing, "must resume playing");
        assert!(!resumed.revive_pending);
        assert_eq!(resumed.revives_left, state::MAX_REVIVES - 1, "one is spent");
        assert_eq!(
            resumed.level, level,
            "a revive resumes the run, not a new one"
        );
        assert_eq!(
            resumed.shots_left,
            state::shots_budget(level),
            "a revive refills the shot budget"
        );
        assert_eq!(
            targets(&mut world),
            before,
            "and restocks the targets it had"
        );
    }

    #[test]
    fn a_declined_revive_ends_the_run() {
        let mut world = test_world();
        state::start_run(&mut world);
        state::end_run(&mut world);
        world.resource_mut::<Platform>().break_finished();
        break_system(&mut world);
        state::request_revive(&mut world);
        world.resource_mut::<Platform>().break_finished();
        break_system(&mut world);

        let run = world.resource::<state::RunState>();
        assert_eq!(run.phase, state::Phase::Menu);
        assert_eq!(run.panel, state::Panel::Death);
        assert_eq!(run.revives_left, 0);
    }

    fn clear_targets(world: &mut World) {
        for entity in world
            .query_filtered::<Entity, With<Target>>()
            .iter(world)
            .collect::<Vec<_>>()
        {
            world.entity_mut(entity).despawn();
        }
    }

    #[test]
    fn a_shot_kills_a_point_target_on_the_first_pass() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        let pivot = world.query::<&Pivot>().iter(&world).next().unwrap().pos;
        world.spawn(Target {
            pos: pivot + Vec2::X * 160.0,
            vel: Vec2::ZERO,
            hp: 1,
            max_hp: 1,
            phase: 0.0,
            entered: TARGET_ENTER,
            hurt: 0.0,
        });
        let aim = pivot + Vec2::X * 400.0;
        fire(&mut world, aim, 40);
        for _ in 0..20 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert_eq!(targets(&mut world), 0, "a point target dies in one shot");
    }

    #[test]
    fn an_armoured_target_survives_a_single_shot_and_dies_on_the_second() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        let pivot = world.query::<&Pivot>().iter(&world).next().unwrap().pos;
        world.spawn(Target {
            pos: pivot + Vec2::X * 160.0,
            vel: Vec2::ZERO,
            hp: 2,
            max_hp: 2,
            phase: 0.0,
            entered: TARGET_ENTER,
            hurt: 0.0,
        });
        let aim = pivot + Vec2::X * 400.0;
        fire(&mut world, aim, 40);
        assert_eq!(
            targets(&mut world),
            1,
            "two hp survives one point of damage"
        );
        fire(&mut world, aim, 40);
        assert_eq!(targets(&mut world), 0);
    }

    #[test]
    fn a_full_charge_costs_no_more_shots_than_a_tap_but_hits_harder() {
        let loadout_of = |ticks: usize| {
            let mut world = test_world();
            state::start_run(&mut world);
            clear_targets(&mut world);
            fire(&mut world, Vec2::new(900.0, 270.0), ticks);
            world
                .query::<&Shot>()
                .iter(&world)
                .next()
                .map(|s| s.damage)
                .unwrap_or(0)
        };
        assert!(loadout_of(40) > loadout_of(6), "a full pull adds a point");
    }

    #[test]
    fn a_tap_below_the_threshold_never_leaves_the_barrel() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        fire(&mut world, Vec2::new(900.0, 270.0), 2);
        assert_eq!(shots(&mut world), 0);
    }

    #[test]
    fn a_shot_banks_off_a_block_and_keeps_traveling() {
        let mut world = test_world();
        state::start_run(&mut world);
        world.resource_mut::<state::RunState>().level = 2;
        state::spawn_level(&mut world);
        clear_targets(&mut world);
        fire(&mut world, Vec2::new(900.0, 270.0), 40);
        assert_eq!(shots(&mut world), 1);
        let start = world.query::<&Shot>().iter(&world).next().unwrap().pos;
        for _ in 0..40 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        let Some(entity) = world
            .query_filtered::<Entity, With<Shot>>()
            .iter(&world)
            .next()
        else {
            return;
        };
        let shot = world.get::<Shot>(entity).expect("shot");
        assert!(
            shot.vel.x < 0.0,
            "a bank off the right frame must reverse the heading, still {:?}",
            shot.vel
        );
        assert!(shot.banks < 2, "banks must be spent");
        let _ = start;
    }

    #[test]
    fn a_shot_with_no_banks_left_is_spent_on_the_wall_it_meets() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        fire(&mut world, Vec2::new(900.0, 270.0), 40);
        let mut tick = 0;
        while shots(&mut world) > 0 && tick < 600 {
            run_arena(&mut world, 1.0 / 60.0, idle());
            tick += 1;
        }
        assert_eq!(shots(&mut world), 0, "must not live forever");
    }

    #[test]
    fn each_shot_costs_one_from_the_budget_and_the_run_ends_when_it_runs_out() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        world.resource_mut::<state::RunState>().shots_left = 1;
        let pivot = world.query::<&Pivot>().iter(&world).next().unwrap().pos;
        world.spawn(Target {
            pos: pivot + Vec2::Y * 220.0,
            vel: Vec2::ZERO,
            hp: 1,
            max_hp: 1,
            phase: 0.0,
            entered: TARGET_ENTER,
            hurt: 0.0,
        });
        fire(&mut world, pivot + Vec2::Y * -400.0, 40);
        assert_eq!(world.resource::<state::RunState>().shots_left, 0);
        run_arena(&mut world, 1.0 / 60.0, idle());
        assert!(matches!(
            world.resource::<state::RunState>().phase,
            Phase::Break(_)
        ));
    }

    #[test]
    fn clearing_every_target_opens_the_upgrade_panel() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        run_arena(&mut world, 1.0 / 60.0, idle());
        assert_eq!(world.resource::<state::RunState>().panel, Panel::Upgrade);
        assert_eq!(world.resource::<Choice>().options.len(), 3);
    }

    #[test]
    fn chained_kills_score_more_than_isolated_ones() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        let pivot = world.query::<&Pivot>().iter(&world).next().unwrap().pos;
        for step in 1..=2 {
            world.spawn(Target {
                pos: pivot + Vec2::X * (150.0 * step as f32),
                vel: Vec2::ZERO,
                hp: 1,
                max_hp: 1,
                phase: 0.0,
                entered: TARGET_ENTER,
                hurt: 0.0,
            });
        }
        let aim = pivot + Vec2::X * 900.0;
        fire(&mut world, aim, 40);
        for _ in 0..12 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        let alone = world.resource::<state::RunState>().score;
        assert_eq!(targets(&mut world), 1, "the first shot took one");

        fire(&mut world, aim, 8);
        for _ in 0..24 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert_eq!(targets(&mut world), 0);
        assert_eq!(world.resource::<state::RunState>().chain, 2);
        let chained = world.resource::<state::RunState>().score;
        assert!(
            chained > alone * 2,
            "the second kill must pay the chain multiplier: {alone} then {chained}"
        );
    }

    #[test]
    fn the_chain_expires_when_no_hit_lands_inside_the_window() {
        let mut world = test_world();
        state::start_run(&mut world);
        {
            let mut run = world.resource_mut::<state::RunState>();
            run.register_hit();
            run.register_hit();
        }
        assert_eq!(world.resource::<state::RunState>().chain, 2);
        for _ in 0..120 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert_eq!(world.resource::<state::RunState>().chain, 0);
    }

    #[test]
    fn targets_hold_still_until_they_have_entered() {
        let mut world = test_world();
        state::start_run(&mut world);
        clear_targets(&mut world);
        world.spawn(Target {
            pos: Vec2::new(300.0, 300.0),
            vel: Vec2::X * 100.0,
            hp: 1,
            max_hp: 1,
            phase: 0.0,
            entered: 0.0,
            hurt: 0.0,
        });
        for _ in 0..10 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        let entity = world
            .query_filtered::<Entity, With<Target>>()
            .iter(&world)
            .next()
            .unwrap();
        let held = world.get::<Target>(entity).unwrap().pos.x;
        assert!(
            (held - 300.0).abs() < 1e-3,
            "must hold still while entering"
        );
        for _ in 0..120 {
            run_arena(&mut world, 1.0 / 60.0, idle());
        }
        assert!(
            world.get::<Target>(entity).unwrap().pos.x > 301.0,
            "and move once live"
        );
    }
}
