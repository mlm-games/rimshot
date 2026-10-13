//! Swept circle-vs-AABB collision and wall bounce, ported from nt-rewrite's
//! `projectile_math.rs` (glam `Vec2`). The broad phase rejects a segment miss
//! with a slab test; the narrow phase ternary-searches the closest approach and
//! bisects the entry point, so a pellet cannot tunnel through a thin wall at
//! any speed.

use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swept {
    pub normal: Vec2,
    pub penetration: f32,
    pub fraction: f32,
}

/// Symmetric cone around `dir`. `pellets` 1 is the bare direction; higher
/// counts spread evenly across `spread` radians and stay symmetric so the
/// pattern does not bias left or right.
pub fn cone(dir: Vec2, pellets: u8, spread: f32) -> Vec<Vec2> {
    let n = pellets.max(1) as usize;
    let base = if dir.length_squared() > 1e-6 {
        dir.normalize().y.atan2(dir.normalize().x)
    } else {
        0.0
    };
    if n == 1 {
        return vec![dir.normalize_or_zero()];
    }
    (0..n)
        .map(|i| {
            let t = (i as f32 / (n - 1) as f32) * 2.0 - 1.0;
            let a = base + t * spread * 0.5;
            Vec2::new(a.cos(), a.sin())
        })
        .collect()
}

pub fn circle_aabb_normal(pos: Vec2, radius: f32, center: Vec2, half: Vec2) -> Option<Vec2> {
    let half = half.abs();
    let closest = pos.clamp(center - half, center + half);
    let delta = pos - closest;
    if delta.length_squared() > radius * radius {
        return None;
    }
    if delta.length_squared() > 1e-8 {
        return Some(delta.normalize());
    }
    let d = pos - center;
    Some(axis_least_penetrating(d, half))
}

pub fn circle_aabb_penetration(pos: Vec2, radius: f32, center: Vec2, half: Vec2) -> Option<f32> {
    let half = half.abs();
    let closest = pos.clamp(center - half, center + half);
    let delta = pos - closest;
    let distance = delta.length();
    if distance > radius {
        return None;
    }
    if distance > 1e-8 {
        return Some(radius - distance);
    }
    let d = pos - center;
    Some(radius + (half.x - d.x.abs()).min(half.y - d.y.abs()))
}

pub fn circle_aabb_overlap(
    pos: Vec2,
    radius: f32,
    center: Vec2,
    half: Vec2,
) -> Option<(Vec2, f32)> {
    let half = half.abs();
    let closest = pos.clamp(center - half, center + half);
    let delta = pos - closest;
    let d2 = delta.length_squared();
    if d2 > radius * radius {
        return None;
    }
    let distance = delta.length();
    if distance > radius {
        return None;
    }
    Some((
        if d2 > 1e-8 {
            delta.normalize()
        } else {
            axis_least_penetrating(pos - center, half)
        },
        if distance > 1e-8 {
            radius - distance
        } else {
            let d = pos - center;
            radius + (half.x - d.x.abs()).min(half.y - d.y.abs())
        },
    ))
}

/// Deepest-circle centre (inside the box) resolves to the face with the
/// shallowest exit rather than the nearest edge, so a body can never escape
/// through the near side.
fn axis_least_penetrating(delta: Vec2, half: Vec2) -> Vec2 {
    let dx = half.x - delta.x.abs();
    let dy = half.y - delta.y.abs();
    if dx < dy {
        Vec2::new(if delta.x < 0.0 { -1.0 } else { 1.0 }, 0.0)
    } else {
        Vec2::new(0.0, if delta.y < 0.0 { -1.0 } else { 1.0 })
    }
}

fn distance_to_box(p: Vec2, center: Vec2, half: Vec2) -> f32 {
    (p - p.clamp(center - half, center + half)).length()
}

pub fn swept_circle_aabb(
    start: Vec2,
    displacement: Vec2,
    radius: f32,
    center: Vec2,
    half: Vec2,
) -> Option<Swept> {
    let half = half.abs();
    let radius = radius.max(0.0);
    let grow = radius + 1e-3;
    let end = start + displacement;
    let (mut t_lo, mut t_hi) = (0.0f32, 1.0f32);
    for (p, d, lo, hi) in [
        (
            start.x,
            end.x - start.x,
            center.x - half.x - grow,
            center.x + half.x + grow,
        ),
        (
            start.y,
            end.y - start.y,
            center.y - half.y - grow,
            center.y + half.y + grow,
        ),
    ] {
        if d == 0.0 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let (mut a, mut b) = ((lo - p) / d, (hi - p) / d);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t_lo = t_lo.max(a);
        t_hi = t_hi.min(b);
        if t_lo > t_hi {
            return None;
        }
    }

    if distance_to_box(start, center, half) <= radius + 1e-5 {
        return Some(Swept {
            normal: circle_aabb_normal(start, radius, center, half)
                .unwrap_or_else(|| axis_least_penetrating(start - center, half)),
            penetration: circle_aabb_penetration(start, radius, center, half).unwrap_or(0.0),
            fraction: 0.0,
        });
    }

    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..48 {
        let m1 = lo + (hi - lo) / 3.0;
        let m2 = hi - (hi - lo) / 3.0;
        if distance_to_box(start + displacement * m1, center, half)
            < distance_to_box(start + displacement * m2, center, half)
        {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    let min_t = (lo + hi) * 0.5;
    if distance_to_box(start + displacement * min_t, center, half) > radius + 1e-4 {
        return None;
    }

    let (mut lo, mut hi) = (0.0f32, min_t);
    for _ in 0..40 {
        let mid = (lo + hi) * 0.5;
        if distance_to_box(start + displacement * mid, center, half) <= radius + 1e-5 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let fraction = hi.clamp(0.0, 1.0);
    let point = start + displacement * fraction;
    let normal = circle_aabb_normal(point, radius + 1e-3, center, half)
        .unwrap_or_else(|| (point - point.clamp(center - half, center + half)).normalize_or_zero());
    Some(Swept {
        normal,
        penetration: circle_aabb_penetration(point, radius, center, half).unwrap_or(0.0),
        fraction,
    })
}

/// Outward normal of the arena rectangle at `pos`, or `None` inside it.
pub fn arena_wall_normal(pos: Vec2, radius: f32, w: f32, h: f32) -> Option<Vec2> {
    let hx = w * 0.5 - radius;
    let hy = h * 0.5 - radius;
    let mut n = Vec2::ZERO;
    if pos.x > hx {
        n.x = 1.0;
    } else if pos.x < -hx {
        n.x = -1.0;
    }
    if pos.y > hy {
        n.y = 1.0;
    } else if pos.y < -hy {
        n.y = -1.0;
    }
    if n == Vec2::ZERO {
        None
    } else {
        Some(n.normalize_or_zero())
    }
}

pub fn bounce(vel: Vec2, normal: Vec2) -> Vec2 {
    vel - 2.0 * vel.dot(normal) * normal
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL_C: Vec2 = Vec2::new(100.0, 0.0);
    const WALL_H: Vec2 = Vec2::new(10.0, 200.0);

    #[test]
    fn a_fast_pellet_cannot_tunnel_through_a_thin_wall() {
        let start = Vec2::new(0.0, 0.0);
        let speed = 20000.0;
        let dt = 1.0 / 60.0;
        let hit = swept_circle_aabb(start, Vec2::X * speed * dt, 4.0, WALL_C, WALL_H)
            .expect("one frame at 20000px/s must still register");
        assert!(hit.fraction > 0.0 && hit.fraction < 1.0);
        assert!(hit.normal.x < 0.0, "normal must face the incoming pellet");
    }

    #[test]
    fn a_segment_that_misses_the_grown_box_is_rejected_outright() {
        assert!(
            swept_circle_aabb(
                Vec2::new(-200.0, 250.0),
                Vec2::new(600.0, 0.0),
                4.0,
                WALL_C,
                WALL_H
            )
            .is_none(),
            "a segment that passes 50px clear of the box must be rejected"
        );
    }

    #[test]
    fn a_pellet_starting_inside_reports_zero_fraction() {
        let hit = swept_circle_aabb(WALL_C, Vec2::X * 10.0, 4.0, WALL_C, WALL_H).unwrap();
        assert_eq!(hit.fraction, 0.0);
    }

    #[test]
    fn restitution_mirrors_the_velocity_about_the_normal() {
        let out = bounce(Vec2::new(100.0, 30.0), Vec2::X);
        assert!((out.x + 100.0).abs() < 1e-4);
        assert!((out.y - 30.0).abs() < 1e-4);
        let head_on = bounce(Vec2::new(100.0, 0.0), Vec2::X);
        assert!(head_on.x < -99.0, "a square hit reflects straight back");
    }

    #[test]
    fn the_arena_normal_only_fires_on_the_face_you_are_past() {
        assert_eq!(arena_wall_normal(Vec2::ZERO, 10.0, 400.0, 400.0), None);
        assert_eq!(
            arena_wall_normal(Vec2::new(195.0, 0.0), 10.0, 400.0, 400.0),
            Some(Vec2::X)
        );
        assert_eq!(
            arena_wall_normal(Vec2::new(0.0, -195.0), 10.0, 400.0, 400.0),
            Some(-Vec2::Y)
        );
    }

    #[test]
    fn a_centre_covered_by_a_box_exits_through_the_shallow_face() {
        assert_eq!(
            circle_aabb_normal(Vec2::new(100.0, 0.0), 5.0, WALL_C, WALL_H),
            Some(Vec2::X)
        );
        assert_eq!(
            circle_aabb_normal(Vec2::new(100.0, 190.0), 5.0, WALL_C, WALL_H),
            Some(Vec2::Y)
        );
    }

    #[test]
    fn a_cone_is_symmetric_and_a_single_pellet_is_the_bare_direction() {
        let dir = Vec2::new(1.0, 0.0);
        assert_eq!(cone(dir, 1, 0.9), vec![Vec2::X]);
        let spread = cone(dir, 5, 0.6);
        assert_eq!(spread.len(), 5);
        assert!((spread[0].y + spread[4].y).abs() < 1e-5);
        assert!(spread[0].x < spread[2].x, "outer pellets must fan wider");
    }
}
