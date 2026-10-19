use bevy_ecs::prelude::*;
use glam::Vec2;
use repame_sim::rng::{Rng as _, SimRng};

use super::arena::{self, Wall};
use super::platform::Platform;
use super::save::SaveGame;

pub const WORLD: [f32; 2] = [960.0, 540.0];

pub const PIVOT_R: f32 = 24.0;
pub const CHARGE_TIME: f32 = 0.60;
pub const MIN_CHARGE: f32 = 0.20;

pub const SHOT_R: f32 = 7.0;
pub const SHOT_SPEED: f32 = 900.0;
pub const SHOT_LIFE: f32 = 3.2;
pub const SPREAD_MIN: f32 = 0.03;
pub const SPREAD_MAX: f32 = 0.16;

pub const TARGET_R: f32 = 26.0;
pub const TARGET_SPEED: f32 = 46.0;
pub const TARGET_ENTER: f32 = 0.45;

pub const CHAIN_WINDOW: f32 = 1.40;
pub const POP_LIFE: f32 = 0.70;
pub const BURST_LIFE: f32 = 0.34;
pub const MAX_TARGETS: usize = 24;

pub const PLACEMENT_GAME_OVER: &str = "game_over";
pub const PLACEMENT_REVIVE: &str = "revive";
pub const MAX_REVIVES: i32 = 1;

#[derive(Resource, Clone, Copy, Debug)]
pub struct Field {
    pub width: f32,
    pub height: f32,
}

impl Field {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Menu,
    Playing,
    Break(BreakThen),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakThen {
    GameOver,
    Revive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Main,
    Death,
    Upgrade,
    None,
}

#[derive(Resource, Clone, Debug)]
pub struct RunState {
    pub phase: Phase,
    pub panel: Panel,
    pub paused: bool,
    pub level: u32,
    pub targets_left: u32,
    pub chain: u32,
    pub chain_t: f32,
    pub score: i32,
    pub best: i32,
    pub record: bool,
    pub revives_left: i32,
    pub transition: bool,
    pub revive_pending: bool,
    pub break_t: f32,
    pub level_time: f32,
    pub shots_left: i32,
    pub shake: f32,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            phase: Phase::Menu,
            panel: Panel::Main,
            paused: false,
            level: 0,
            targets_left: 0,
            chain: 0,
            chain_t: 0.0,
            score: 0,
            best: 0,
            record: false,
            revives_left: MAX_REVIVES,
            transition: false,
            revive_pending: false,
            break_t: 0.0,
            level_time: 0.0,
            shots_left: shots_budget(1),
            shake: 0.0,
        }
    }
}

impl RunState {
    pub fn playing(&self) -> bool {
        self.phase == Phase::Playing && !self.paused
    }

    pub fn transitional(&self) -> bool {
        self.modal() || self.transition
    }

    pub fn modal(&self) -> bool {
        matches!(self.phase, Phase::Break(_)) || self.revive_pending
    }

    pub fn add_shake(&mut self, amount: f32) {
        self.shake = (self.shake + amount).min(1.6);
    }

    /// Chain survives only inside the window; the multiplier shown to the player
    /// is one more than the count of banks still live.
    pub fn register_hit(&mut self) {
        self.chain += 1;
        self.chain_t = CHAIN_WINDOW;
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Pivot {
    pub pos: Vec2,
    pub charge: f32,
    pub charging: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Shot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub banks: u32,
    pub damage: i32,
    pub r: f32,
    pub split: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Target {
    pub pos: Vec2,
    pub vel: Vec2,
    pub hp: i32,
    pub max_hp: i32,
    pub phase: f32,
    pub entered: f32,
    pub hurt: f32,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Loadout {
    pub banks: u32,
    pub damage: i32,
    pub speed: f32,
    pub range: f32,
    pub split: bool,
    pub drag: f32,
}

impl Default for Loadout {
    fn default() -> Self {
        Self {
            banks: 2,
            damage: 1,
            speed: 1.0,
            range: 1.0,
            split: false,
            drag: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    ExtraBank,
    HeavyCore,
    HotCore,
    LongLife,
    Splitter,
    Chilled,
}

impl Upgrade {
    pub fn title(self) -> &'static str {
        match self {
            Self::ExtraBank => "EXTRA BANK",
            Self::HeavyCore => "HEAVY CORE",
            Self::HotCore => "HOT CORE",
            Self::LongLife => "LONG LIFE",
            Self::Splitter => "SPLITTER",
            Self::Chilled => "CHILLED",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Self::ExtraBank => "SHOTS BANK ONE MORE TIME",
            Self::HeavyCore => "SHOTS CARRY MORE DAMAGE",
            Self::HotCore => "SHOTS LEAVE THE PIVOT FASTER",
            Self::LongLife => "SHOTS SURVIVE LONGER",
            Self::Splitter => "EVERY SHOT SPLITS ONCE",
            Self::Chilled => "TARGETS DRIFT HALF AS FAST",
        }
    }

    pub const ALL: [Upgrade; 6] = [
        Self::ExtraBank,
        Self::HeavyCore,
        Self::HotCore,
        Self::LongLife,
        Self::Splitter,
        Self::Chilled,
    ];

    pub fn apply(self, out: &mut Loadout) {
        match self {
            Self::ExtraBank => out.banks = (out.banks + 1).min(7),
            Self::HeavyCore => out.damage += 1,
            Self::HotCore => out.speed *= 1.16,
            Self::LongLife => out.range *= 1.28,
            Self::Splitter => out.split = true,
            Self::Chilled => out.drag = (out.drag * 0.5).max(0.15),
        }
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Choice {
    pub options: Vec<Upgrade>,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Owned {
    pub taken: Vec<Upgrade>,
}

impl Owned {
    fn offer(&mut self, rng: &mut SimRng) -> Vec<Upgrade> {
        let pool: Vec<Upgrade> = Upgrade::ALL
            .into_iter()
            .filter(|u| {
                !self.taken.contains(u)
                    || match u {
                        // repeatable, but capped so a run cannot soft-lock
                        Upgrade::ExtraBank => self.taken.iter().filter(|t| **t == *u).count() < 3,
                        Upgrade::HeavyCore => self.taken.iter().filter(|t| **t == *u).count() < 5,
                        _ => false,
                    }
            })
            .collect();
        let mut out = Vec::with_capacity(3);
        let mut remaining = pool;
        while out.len() < 3 && !remaining.is_empty() {
            let index = (rng.unit_f32() * remaining.len() as f32) as usize % remaining.len();
            out.push(remaining.remove(index));
        }
        out
    }
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct InputState {
    pub aim_target: Vec2,
    pub charging: bool,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Arena {
    pub walls: Vec<Wall>,
    field: Vec2,
    level: u32,
}

impl Arena {
    pub fn rebuild(&mut self, field: Vec2, level: u32) {
        self.walls = arena::walls(field, level);
        self.field = field;
        self.level = level;
    }

    pub fn stale(&self, field: Vec2, level: u32) -> bool {
        self.field != field || self.level != level
    }
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Transition {
    pub phase: TransitionPhase,
    pub t: f32,
    pub pending: Option<PendingAction>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionPhase {
    #[default]
    None,
    Filling,
    Holding,
    Revealing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingAction {
    Start,
    Menu,
}

pub const FILL_TIME: f32 = 0.22;
pub const HOLD_TIME: f32 = 0.08;
pub const REVEAL_TIME: f32 = 0.35;

impl Transition {
    pub fn running(&self) -> bool {
        self.phase != TransitionPhase::None
    }

    pub fn disc(&self) -> Option<f32> {
        match self.phase {
            TransitionPhase::None => None,
            TransitionPhase::Filling => Some((self.t / FILL_TIME).clamp(0.0, 1.0)),
            TransitionPhase::Holding => Some(1.0),
            TransitionPhase::Revealing => Some(1.0 - (self.t / REVEAL_TIME).clamp(0.0, 1.0)),
        }
    }
}

pub fn begin(world: &mut World, action: PendingAction) {
    {
        let mut transition = world.resource_mut::<Transition>();
        transition.phase = TransitionPhase::Filling;
        transition.t = 0.0;
        transition.pending = Some(action);
    }
    world.resource_mut::<RunState>().transition = true;
}

pub fn transition_system(world: &mut World) {
    let phase = world.resource::<Transition>().phase;
    if phase == TransitionPhase::None {
        return;
    }
    let dt = world.resource::<repame_sim::SimTime>().delta_secs;
    let action = {
        let mut transition = world.resource_mut::<Transition>();
        transition.t += dt;
        let mut covered = false;
        match phase {
            TransitionPhase::Filling if transition.t >= FILL_TIME => {
                transition.phase = TransitionPhase::Holding;
                transition.t = 0.0;
                covered = true;
            }
            TransitionPhase::Holding if transition.t >= HOLD_TIME => {
                transition.phase = TransitionPhase::Revealing;
                transition.t = 0.0;
            }
            TransitionPhase::Revealing if transition.t >= REVEAL_TIME => {
                transition.phase = TransitionPhase::None;
                transition.t = 0.0;
            }
            _ => {}
        }
        if covered {
            transition.pending.take()
        } else {
            None
        }
    };
    world.resource_mut::<RunState>().transition = world.resource::<Transition>().running();
    match action {
        Some(PendingAction::Start) => start_run(world),
        Some(PendingAction::Menu) => to_menu(world),
        None => {}
    }
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Intents {
    pub play: bool,
    pub retry: bool,
    pub revive: bool,
    pub menu: bool,
    pub toggle_pause: bool,
    pub toggle_mute: bool,
    pub take_upgrade: Option<u8>,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Pops {
    pub list: Vec<(Vec2, f32, i32)>,
    pub bursts: Vec<(Vec2, f32)>,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct SfxQueue {
    pub events: Vec<SfxCue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxCue {
    Fire,
    Bank,
    Hit,
    Clear,
    Ui,
    Death,
    Revive,
}

pub fn queue_sfx(world: &mut World, cue: SfxCue) {
    world.resource_mut::<SfxQueue>().events.push(cue);
}

pub fn pop(world: &mut World, pos: Vec2, amount: i32) {
    world
        .resource_mut::<Pops>()
        .list
        .push((pos, POP_LIFE, amount));
}

pub fn burst_ring(world: &mut World, pos: Vec2) {
    world.resource_mut::<Pops>().bursts.push((pos, BURST_LIFE));
}

pub fn start_run(world: &mut World) {
    {
        let mut run = world.resource_mut::<RunState>();
        run.phase = Phase::Playing;
        run.panel = Panel::None;
        run.paused = false;
        run.score = 0;
        run.record = false;
        run.revives_left = MAX_REVIVES;
        run.revive_pending = false;
        run.level = 1;
        run.level_time = 0.0;
        run.shake = 0.0;
        run.chain = 0;
        run.chain_t = 0.0;
        run.shots_left = shots_budget(1);
    }
    *world.resource_mut::<Loadout>() = Loadout::default();
    *world.resource_mut::<Owned>() = Owned::default();
    world.resource_mut::<Pops>().list.clear();
    world.resource_mut::<Pops>().bursts.clear();
    world.resource_mut::<Platform>().gameplay_start();
    spawn_level(world);
    queue_sfx(world, SfxCue::Ui);
}

pub fn end_run(world: &mut World) {
    let score = world.resource::<RunState>().score;
    let best = {
        let mut save = world.resource_mut::<SaveGame>();
        save.data.best_score = save.data.best_score.max(score);
        save.save_data();
        save.data.best_score
    };
    {
        let mut run = world.resource_mut::<RunState>();
        run.record = score > 0 && score >= best;
        run.best = best;
        run.paused = false;
        run.revive_pending = false;
    }
    world
        .resource_mut::<Platform>()
        .commercial_break(PLACEMENT_GAME_OVER);
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Break(BreakThen::GameOver);
    run.break_t = super::platform::BREAK_TIMEOUT;
}

/// No life bar: the only way to lose a run is to run the clock out on the last
/// target, so a revive restocks the level rather than the health bar.
pub fn request_revive(world: &mut World) {
    let run = world.resource::<RunState>();
    if run.phase != Phase::Menu
        || run.panel != Panel::Death
        || run.revive_pending
        || run.revives_left <= 0
    {
        return;
    }
    if !world
        .resource_mut::<Platform>()
        .rewarded_break(PLACEMENT_REVIVE)
    {
        return;
    }
    let mut run = world.resource_mut::<RunState>();
    run.revive_pending = true;
    run.phase = Phase::Break(BreakThen::Revive);
    run.break_t = super::platform::REWARD_TIMEOUT;
}

fn apply_revive(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_start();
    {
        let mut run = world.resource_mut::<RunState>();
        run.phase = Phase::Playing;
        run.panel = Panel::None;
        run.level_time = 0.0;
        run.revives_left -= 1;
        run.revive_pending = false;
    }
    clear_level(world);
    spawn_level(world);
    queue_sfx(world, SfxCue::Revive);
}

fn deny_revive(world: &mut World) {
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Death;
    run.revives_left = 0;
    run.revive_pending = false;
}

pub fn to_menu(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_stop();
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Main;
    run.paused = false;
    run.revive_pending = false;
}

fn to_death_panel(world: &mut World) {
    world.resource_mut::<Platform>().gameplay_stop();
    world.resource_mut::<Pops>().list.clear();
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Death;
    run.paused = false;
    run.revive_pending = false;
}

pub fn offer_upgrades(world: &mut World) {
    let mut rng = SimRng::seeded(0xB1A9 ^ world.resource::<RunState>().level as u64);
    let options = world.resource_mut::<Owned>().offer(&mut rng);
    world.resource_mut::<Choice>().options = options;
    world.resource_mut::<Platform>().gameplay_stop();
    let mut run = world.resource_mut::<RunState>();
    run.phase = Phase::Menu;
    run.panel = Panel::Upgrade;
}

pub fn take_upgrade(world: &mut World, index: u8) {
    let Some(upgrade) = world
        .resource::<Choice>()
        .options
        .get(index as usize)
        .copied()
    else {
        return;
    };
    world.resource_mut::<Choice>().options.clear();
    {
        let mut owned = world.resource_mut::<Owned>();
        if !owned.taken.contains(&upgrade) {
            owned.taken.push(upgrade);
        }
    }
    upgrade.apply(&mut world.resource_mut::<Loadout>());
    {
        let mut run = world.resource_mut::<RunState>();
        run.level += 1;
        run.level_time = 0.0;
        run.chain = 0;
        run.chain_t = 0.0;
        run.phase = Phase::Playing;
        run.panel = Panel::None;
    }
    world.resource_mut::<Platform>().gameplay_start();
    spawn_level(world);
    queue_sfx(world, SfxCue::Ui);
}

pub fn apply_intents(world: &mut World) {
    let intents = *world.resource::<Intents>();
    if intents == Intents::default() {
        return;
    }
    *world.resource_mut::<Intents>() = Intents::default();
    let phase = world.resource::<RunState>().phase;
    let panel = world.resource::<RunState>().panel;
    if intents.toggle_pause && phase == Phase::Playing && !world.resource::<RunState>().modal() {
        world.resource_mut::<RunState>().paused ^= true;
        queue_sfx(world, SfxCue::Ui);
    }
    if intents.toggle_mute {
        let muted = {
            let mut save = world.resource_mut::<SaveGame>();
            save.data.muted = !save.data.muted;
            save.save_data();
            save.data.muted
        };
        log::info!("rimshot: muted {muted}");
    }
    let transitioning = world.resource::<Transition>().running();
    if intents.play && phase == Phase::Menu && panel != Panel::None && !transitioning {
        begin(world, PendingAction::Start);
    }
    if intents.retry && phase == Phase::Menu && !transitioning {
        begin(world, PendingAction::Start);
    }
    if intents.revive && !transitioning {
        request_revive(world);
    }
    if intents.menu && (phase != Phase::Menu || panel == Panel::Death) && !transitioning {
        begin(world, PendingAction::Menu);
    }
    if let Some(index) = intents.take_upgrade
        && phase == Phase::Menu
        && panel == Panel::Upgrade
        && !transitioning
    {
        take_upgrade(world, index);
    }
}

pub fn pivot_entity(world: &mut World) -> Option<Entity> {
    let mut q = world.query_filtered::<Entity, With<Pivot>>();
    q.iter(world).next()
}

fn entities_of<T: Component>(world: &mut World) -> Vec<Entity> {
    let mut q = world.query_filtered::<Entity, With<T>>();
    q.iter(world).collect()
}

pub fn spawn_world(world: &mut World) {
    let field = world.resource::<Field>().size();
    let level = world.resource::<RunState>().level.max(1);
    world.resource_mut::<Arena>().rebuild(field, level);
    clear_level(world);
    let _ = level;
}

fn clear_level(world: &mut World) {
    for entity in entities_of::<Shot>(world) {
        world.entity_mut(entity).despawn();
    }
    for entity in entities_of::<Target>(world) {
        world.entity_mut(entity).despawn();
    }
    world.resource_mut::<RunState>().targets_left = 0;
}

fn spawn_pivot(world: &mut World) {
    let field = world.resource::<Field>().size();
    for entity in entities_of::<Pivot>(world) {
        world.entity_mut(entity).despawn();
    }
    world.spawn(Pivot {
        pos: Vec2::new(field.x * 0.5, field.y * 0.5),
        charge: 0.0,
        charging: false,
    });
}

/// Shots allowed per level. Running the budget out is the only way to
/// lose, so the pressure is accuracy rather than a health bar.
pub fn shots_budget(level: u32) -> i32 {
    10 + level as i32 * 2
}

pub fn targets_for_level(level: u32) -> usize {
    (3 + level as usize).min(MAX_TARGETS)
}

/// Level one is a single point target; later levels add bodies and armour.
pub fn target_hp(level: u32, index: usize) -> i32 {
    if level <= 1 {
        return 1;
    }
    let tier = ((level - 2) / 3) as i32 + 1;
    if index % 4 == 3 {
        tier.min(5)
    } else {
        ((tier + 1) / 2).max(1)
    }
}

pub fn spawn_level(world: &mut World) {
    let field = world.resource::<Field>().size();
    let level = world.resource::<RunState>().level.max(1);
    world.resource_mut::<Arena>().rebuild(field, level);
    clear_level(world);
    spawn_pivot(world);

    let mut rng = SimRng::seeded(0x7A11 ^ level as u64);
    let count = targets_for_level(level);
    for index in 0..count {
        let angle = rng.random_range(0.0..std::f32::consts::TAU);
        let radius = 0.16 + rng.unit_f32() * 0.26;
        let hp = target_hp(level, index);
        let dir = Vec2::new(angle.cos(), angle.sin());
        world.spawn(Target {
            pos: Vec2::new(field.x * 0.5, field.y * 0.5) + dir * (field.x.min(field.y) * radius),
            vel: dir * TARGET_SPEED * rng.random_range(0.6_f32..1.4_f32),
            hp,
            max_hp: hp,
            phase: rng.random_range(0.0..std::f32::consts::TAU),
            entered: 0.0,
            hurt: 0.0,
        });
    }
    {
        let mut run = world.resource_mut::<RunState>();
        run.targets_left = count as u32;
        run.shots_left = shots_budget(level);
    }
}

pub fn break_system(world: &mut World) {
    let wall = world.resource::<repame_sim::SimTime>().delta_secs;
    let (phase, break_t) = {
        let run = world.resource::<RunState>();
        (run.phase, run.break_t)
    };
    let Phase::Break(then) = phase else {
        return;
    };
    let still_pending = world
        .get_resource::<Platform>()
        .and_then(Platform::pending)
        .is_some();
    if !still_pending {
        resolve_break(world, then);
        return;
    }
    if break_t - wall <= 0.0 {
        world.resource_mut::<Platform>().break_finished();
        resolve_break(world, then);
        return;
    }
    world.resource_mut::<RunState>().break_t = break_t - wall;
}

fn resolve_break(world: &mut World, then: BreakThen) {
    let granted = world.resource::<Platform>().reward_granted();
    {
        let mut run = world.resource_mut::<RunState>();
        run.break_t = 0.0;
        run.revive_pending = false;
        run.phase = Phase::Menu;
        run.panel = Panel::Main;
        run.paused = false;
    }
    match then {
        BreakThen::GameOver => to_death_panel(world),
        BreakThen::Revive => {
            if granted {
                apply_revive(world);
            } else {
                deny_revive(world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_world() -> World {
        let mut world = World::new();
        world.init_resource::<Transition>();
        world.init_resource::<RunState>();
        world.init_resource::<Pops>();
        world.init_resource::<Platform>();
        world.init_resource::<SaveGame>();
        world.init_resource::<SfxQueue>();
        world.init_resource::<repame_sim::SimTime>();
        world.init_resource::<Intents>();
        world.init_resource::<Loadout>();
        world.init_resource::<Owned>();
        world.init_resource::<Choice>();
        world.init_resource::<Arena>();
        world.insert_resource(Field::new(WORLD[0], WORLD[1]));
        world
    }

    fn advance(world: &mut World, secs: f32) {
        world.resource_mut::<repame_sim::SimTime>().delta_secs = secs;
        transition_system(world);
    }

    #[test]
    fn the_scene_swaps_on_the_tick_the_disc_closes() {
        let mut world = test_world();
        begin(&mut world, PendingAction::Start);
        advance(&mut world, FILL_TIME * 0.5);
        assert_eq!(world.resource::<RunState>().phase, Phase::Menu);
        advance(&mut world, FILL_TIME * 0.5);
        assert_eq!(
            world.resource::<Transition>().phase,
            TransitionPhase::Holding
        );
        advance(&mut world, HOLD_TIME);
        assert_eq!(world.resource::<RunState>().phase, Phase::Playing);
        advance(&mut world, REVEAL_TIME);
        assert_eq!(world.resource::<Transition>().disc(), None);
    }

    #[test]
    fn a_run_starts_on_level_one_with_a_single_point_target() {
        let mut world = test_world();
        start_run(&mut world);
        assert_eq!(world.resource::<RunState>().level, 1);
        assert_eq!(world.resource::<RunState>().targets_left, 4);
        assert_eq!(world.resource::<RunState>().shots_left, shots_budget(1));
        assert_eq!(world.resource::<Loadout>().banks, 2);
        assert!(world.resource_mut::<Owned>().taken.is_empty());
    }

    #[test]
    fn levels_add_targets_and_some_gain_armour() {
        assert_eq!(targets_for_level(1), 4);
        assert!(targets_for_level(9) > targets_for_level(2));
        assert_eq!(targets_for_level(100), MAX_TARGETS);
        assert_eq!(target_hp(1, 0), 1, "level one must be a clean sweep");
        assert!(target_hp(5, 3) > 1, "armoured targets appear later");
    }

    #[test]
    fn the_upgrade_panel_freezes_the_sim_and_offers_three() {
        let mut world = test_world();
        start_run(&mut world);
        offer_upgrades(&mut world);
        assert_eq!(world.resource::<RunState>().panel, Panel::Upgrade);
        assert!(!world.resource::<RunState>().playing());
        assert_eq!(world.resource::<Choice>().options.len(), 3);
    }

    #[test]
    fn taking_an_upgrade_advances_the_level_and_the_loadout() {
        let mut world = test_world();
        start_run(&mut world);
        world.resource_mut::<Choice>().options =
            vec![Upgrade::ExtraBank, Upgrade::HeavyCore, Upgrade::HotCore];
        take_upgrade(&mut world, 0);
        assert_eq!(world.resource::<RunState>().level, 2);
        assert_eq!(world.resource::<Loadout>().banks, 3);
        assert_eq!(world.resource::<Owned>().taken, vec![Upgrade::ExtraBank]);
    }

    #[test]
    fn an_out_of_range_pick_does_nothing() {
        let mut world = test_world();
        start_run(&mut world);
        offer_upgrades(&mut world);
        take_upgrade(&mut world, 7);
        assert_eq!(world.resource::<RunState>().level, 1);
        assert_eq!(world.resource::<RunState>().panel, Panel::Upgrade);
    }

    #[test]
    fn repeatable_upgrades_stop_offering_past_their_cap() {
        let mut owned = Owned {
            taken: vec![Upgrade::ExtraBank, Upgrade::ExtraBank, Upgrade::ExtraBank],
        };
        let mut rng = SimRng::seeded(4);
        for _ in 0..12 {
            assert!(!owned.offer(&mut rng).contains(&Upgrade::ExtraBank));
        }
    }

    #[test]
    fn every_hit_rearms_the_chain_window() {
        let mut run = RunState::default();
        run.register_hit();
        run.chain_t -= 0.5;
        run.register_hit();
        assert_eq!(run.chain, 2);
        assert_eq!(run.chain_t, CHAIN_WINDOW, "the window reopens in full");
    }

    /// Pins the stream the offer is drawn from, `SimRng::seeded(0xB1A9 ^ level)`,
    /// so a dependency that moves a draw fails here instead of silently
    /// re-rolling what the player is offered.
    #[test]
    fn the_offer_for_the_first_level_is_pinned() {
        let mut owned = Owned::default();
        let mut rng = SimRng::seeded(0xB1A9 ^ 1);
        assert_eq!(
            owned.offer(&mut rng),
            vec![Upgrade::Splitter, Upgrade::HotCore, Upgrade::Chilled]
        );
    }
}
