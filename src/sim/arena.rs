//! Arena geometry for a bank-shot arena. Same frame and block conventions as
//! Kickback: origin top-left, +Y down, play area is the whole field. What
//! differs is that a shot survives contact, so `move_shot` reports every
//! crossing along its path instead of stopping at the first one.

use glam::Vec2;

use super::geom;

#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub center: Vec2,
    pub half: Vec2,
}

type Block = ([f32; 2], f32);

const LAYOUTS: [&[Block]; 4] = [
    &[],
    &[
        ([0.25, 0.30], 0.070),
        ([0.25, 0.70], 0.070),
        ([0.75, 0.30], 0.070),
        ([0.75, 0.70], 0.070),
    ],
    &[
        ([0.50, 0.25], 0.075),
        ([0.50, 0.75], 0.075),
        ([0.20, 0.50], 0.055),
        ([0.80, 0.50], 0.055),
    ],
    &[
        ([0.32, 0.32], 0.060),
        ([0.68, 0.32], 0.060),
        ([0.32, 0.68], 0.060),
        ([0.68, 0.68], 0.060),
        ([0.50, 0.50], 0.055),
    ],
];

pub fn walls(field: Vec2, level: u32) -> Vec<Wall> {
    let level = level.max(1);
    let short = field.x.min(field.y);
    let mut blocks: Vec<Block> = LAYOUTS[((level - 1) % 4) as usize].to_vec();
    if level > 4 {
        let extra = ((level - 5) / 4).min(6) as usize;
        let spots = [
            [0.10, 0.10],
            [0.90, 0.10],
            [0.10, 0.90],
            [0.90, 0.90],
            [0.40, 0.14],
            [0.60, 0.86],
        ];
        blocks.extend(spots.iter().take(extra).map(|p| (*p, 0.048)));
    }
    blocks
        .into_iter()
        .map(|(at, size)| {
            let half = Vec2::splat(short * size * 0.5);
            Wall {
                center: Vec2::new(field.x * at[0], field.y * at[1]),
                half,
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Bank {
    pub pos: Vec2,
    pub normal: Vec2,
    pub fraction: f32,
}

/// Every frame and block crossing along `disp`, nearest first. A shot bounces
/// at each one, so returning only the first would end the shot on any wall it
/// happens to meet rather than letting it bank.
pub fn banks_along(pos: Vec2, disp: Vec2, radius: f32, field: Vec2, walls: &[Wall]) -> Vec<Bank> {
    let mut out = Vec::new();
    for wall in walls {
        if let Some(hit) = geom::swept_circle_aabb(pos, disp, radius, wall.center, wall.half) {
            out.push(Bank {
                pos: pos + disp * hit.fraction,
                normal: hit.normal,
                fraction: hit.fraction,
            });
        }
    }
    for (axis, lo, hi, normal) in [
        (pos.x, radius, field.x - radius, (Vec2::NEG_X, Vec2::X)),
        (pos.y, radius, field.y - radius, (Vec2::NEG_Y, Vec2::Y)),
    ] {
        let d = if axis == pos.x { disp.x } else { disp.y };
        let (outward, inward) = normal;
        let crossed = if d > 0.0 && axis + d > hi {
            Some(((hi - axis) / d, outward))
        } else if d < 0.0 && axis + d < lo {
            Some(((lo - axis) / d, inward))
        } else {
            None
        };
        if let Some((fraction, normal)) = crossed
            && (0.0..=1.0).contains(&fraction)
        {
            out.push(Bank {
                pos: pos + disp * fraction,
                normal,
                fraction,
            });
        }
    }
    out.sort_by(|a, b| a.fraction.total_cmp(&b.fraction));
    out
}

/// Contact the nearest target, nearest first, so a shot that grazes two enemies
/// resolves the one it actually reached.
pub fn first_target_hit(
    pos: Vec2,
    disp: Vec2,
    radius: f32,
    targets: &[(Vec2, f32)],
) -> Option<f32> {
    targets
        .iter()
        .map(|(target, r)| {
            let reach = radius + r;
            (swept_segment_circle(pos, disp, *target, reach), *target)
        })
        .filter(|(t, _)| t.is_some())
        .min_by(|a, b| a.0.unwrap().total_cmp(&b.0.unwrap()))
        .and_then(|(t, _)| t)
}

/// Fraction along `disp` at which a moving point's swept circle touches
/// `target`. Solved by bisection on the closest-approach function, which is
/// unimodal over a single straight step.
fn swept_segment_circle(start: Vec2, disp: Vec2, target: Vec2, radius: f32) -> Option<f32> {
    // A shot can begin a tick already overlapping: at 1170px/s it covers more
    // ground per frame than the contact radius is wide. The quadratic only has
    // an entry root when it starts outside, so check containment first or the
    // hit is silently dropped.
    if start.distance(target) <= radius {
        return Some(0.0);
    }
    let delta = start - target;
    let a = disp.length_squared();
    if a < 1e-9 {
        return (delta.length() <= radius).then_some(0.0);
    }
    let b = 2.0 * delta.dot(disp);
    let c = delta.length_squared() - radius * radius;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let root = (-b - disc.sqrt()) / (2.0 * a);
    (0.0..=1.0).contains(&root).then_some(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> Vec2 {
        Vec2::new(960.0, 540.0)
    }

    #[test]
    fn level_one_is_an_open_arena_and_later_ones_add_blocks() {
        assert!(walls(field(), 1).is_empty());
        assert_eq!(walls(field(), 2).len(), 4);
        assert!(walls(field(), 21).len() > walls(field(), 5).len());
    }

    #[test]
    fn every_crossing_on_the_path_is_reported_nearest_first() {
        let f = field();
        let blocks = walls(f, 2);
        let hits = banks_along(
            Vec2::new(40.0, f.y * 0.30),
            Vec2::X * (f.x * 0.85),
            5.0,
            f,
            &blocks,
        );
        assert!(
            hits.len() >= 2,
            "must pass both pillar columns, got {}",
            hits.len()
        );
        for pair in hits.windows(2) {
            assert!(pair[0].fraction <= pair[1].fraction);
        }
        assert!(
            hits[0].pos.x < blocks[0].center.x,
            "stops on the block face"
        );
    }

    #[test]
    fn a_shot_that_crosses_nothing_reports_nothing() {
        let f = field();
        assert!(banks_along(Vec2::new(480.0, 270.0), Vec2::new(40.0, 0.0), 5.0, f, &[]).is_empty());
    }

    #[test]
    fn a_frame_crossing_is_reported_with_the_normal_facing_back() {
        let f = field();
        let hits = banks_along(Vec2::new(900.0, 270.0), Vec2::X * 200.0, 5.0, f, &[]);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].normal.x < 0.0);
        assert!(hits[0].pos.x <= f.x - 5.0 + 1e-3);
    }

    #[test]
    fn the_nearest_target_wins_when_two_overlap_the_step() {
        let step = Vec2::new(200.0, 0.0);
        let start = Vec2::new(100.0, 100.0);
        let targets = vec![
            (Vec2::new(250.0, 100.0), 20.0),
            (Vec2::new(180.0, 100.0), 20.0),
        ];
        let hit = first_target_hit(start, step, 5.0, &targets).expect("a hit");
        let at = start + step * hit;
        assert!(at.x < 200.0, "must resolve the near target, got {at:?}");
    }

    #[test]
    fn a_step_that_starts_already_overlapping_the_target_still_hits() {
        let hit = first_target_hit(
            Vec2::new(100.0, 0.0),
            Vec2::new(40.0, 0.0),
            6.0,
            &[(Vec2::new(110.0, 0.0), 20.0)],
        );
        assert_eq!(hit, Some(0.0), "overlap at t=0 must still count");
    }

    #[test]
    fn a_step_that_ends_before_the_target_is_a_miss() {
        assert!(
            first_target_hit(
                Vec2::new(0.0, 0.0),
                Vec2::new(50.0, 0.0),
                5.0,
                &[(Vec2::new(400.0, 0.0), 20.0)]
            )
            .is_none()
        );
    }
}
