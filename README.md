# Rimshot

One-input bank-shot arcade. Hold to charge the shot, release to fire it out of
the pivot at the centre of the arena; the ball caroms off the walls and banks
into the drifting marks. Clear every mark before the shot budget runs out,
then pick one upgrade and take the next level.

```
Cargo.toml / Cargo.lock      repame 0.3 from crates.io; commented [patch.crates-io]
                             block redirects to ../Repos
Trunk.toml / index.html      public_url = "./", so portals can serve from a subpath
playgama-bridge-config.json  ad placements: game_over (interstitial), revive (rewarded)
src/
  lib.rs / main.rs           desktop + wasm entries; wasm pulls the bridge before boot
  app/mod.rs                 the shell: frame loop, input merge, schedule gate, entries
  app/platform.rs            the only file that talks to Playgama (ads, pause, mute, cloud)
  app/audio.rs               procedural sfx, no audio files
  sim/state.rs               run state machine: menu, playing, break, death, revive, upgrades
  sim/arena.rs               arena geometry and the wall equations a bank shot bounces off
  sim/geom.rs                ray/segment maths shared by shots and targets
  sim/platform.rs            headless platform intents, no SDK types
  sim/save.rs                local file (localStorage on wasm) + cloud merge
  rigs.rs                    renamite rig hosts: art layer, playback, placement
  ui/                        HUD, panels, upgrade cards on a 960x540 design grid
assets/rigs/                 .svg authoring exports and .ren rig sources, Fredoka
```

## How a run works

- **Aim** by holding anywhere; the charge ring and dotted heading show the line.
- **Release** to fire. Shots are banked, not direct: the pivot sits at the
  centre, walls ricochet, and every carom keeps the shot alive for a while.
- **Marks drift.** They enter over `TARGET_ENTER` seconds and wander, so the
  line you pick is also the line they will have moved off by the time the ball
  gets there.
- **Chains pay.** A mark banked while `CHAIN_WINDOW` is still warm multiplies
  the kill score, so a well-planned line through two marks beats two shots.
- **Levels ramp.** Level `n` spawns `3 + n` marks (capped) against `10 + 2n`
  shots; all of them must fall.
- **Upgrades.** After each clear, pick one of three cards: EXTRA BANK, HEAVY
  CORE, HOT CORE, LONG LIFE, SPLITTER, CHILLED. Cards draw from a 6-upgrade
  pool with per-upgrade limits, so the build narrows as the run goes.
- **Run over** is OUT OF SHOTS, not too slow: one rewarded revive, then the
  interstitial, then retry. Best score merges with the cloud save.

## Build

```
cargo run                    # desktop
trunk build --release        # dist/ for the portal
```

## Platform contract

The sim never sees the SDK. `sim/platform.rs` queues intents
(`PlatformRequest`), `app/platform.rs` is the only file that talks to the
Playgama bridge, and the offline path resolves every request after a timeout so
a headless run exercises the same lifecycle: loading finished, gameplay
start/stop, commercial break before retry, rewarded break for the revive.
