use crate::{
    game::{BASE, EDGE, HEARTH},
    island::{self, Island, Scatter},
};
use bevy::prelude::*;
use std::sync::LazyLock;

// One metre per cell. The coastline clips this lattice only for rendering;
// the character controller samples the very same triangles up to the rim.
pub const W: usize = EDGE.x as usize * 2 + 1;
pub const D: usize = EDGE.y as usize * 2 + 1;

pub fn point(x: usize, z: usize) -> Vec2 {
    vec2(x as f32, z as f32) - EDGE
}

fn band(grid: &mut [f32], rng: &mut Scatter, step: usize, amplitude: f32) {
    let stride = (W - 1) / step + 2;
    let knots: Vec<_> = (0..stride * ((D - 1) / step + 2))
        .map(|_| rng.range(-amplitude, amplitude))
        .collect();
    let ease = |i| {
        let t = (i % step) as f32 / step as f32;
        t * t * (3. - 2. * t)
    };
    for (z, row) in grid.chunks_exact_mut(W).enumerate() {
        let v = ease(z);
        for (x, height) in row.iter_mut().enumerate() {
            let k = z / step * stride + x / step;
            let u = ease(x);
            let a = knots[k].lerp(knots[k + 1], u);
            let b = knots[k + stride].lerp(knots[k + stride + 1], u);
            *height += a.lerp(b, v);
        }
    }
}

fn generate(map: &Island) -> Vec<f32> {
    let mut rng = Scatter(map.seed ^ 0xa341_316c);
    let mut grid = vec![1.35; W * D];
    // Long ridges, rolling hills and short wind drifts. Limit each octave's
    // amplitude relative to its wavelength so a slope never becomes a wall.
    band(&mut grid, &mut rng, 26, 1.72);
    band(&mut grid, &mut rng, 13, 0.89);
    band(&mut grid, &mut rng, 6, 0.21);

    // Flat service pads, joined by a cut/fill slope. A smaller pad on a hillside
    // must fit the grade budget of every earlier one, not reshape its summit.
    const GRADE: f32 = 0.47;
    let mut pads: Vec<(Vec2, f32, f32)> = Vec::new();
    let mut pad = |p: Vec2, radius: f32, level: Option<f32>| {
        let cell = (p + EDGE).round().as_uvec2();
        let mut level = level.unwrap_or_else(|| grid[cell.y as usize * W + cell.x as usize]);
        for &(q, r, h) in &pads {
            let rise = GRADE * (p.distance(q) - radius - r).max(0.);
            level = level.clamp(h - rise, h + rise);
        }
        pads.push((p, radius, level));
        // All possible height differences fit within this local envelope.
        let span = radius + 8. / GRADE;
        let lo = (p + EDGE - span).as_uvec2();
        let hi = (p + EDGE + span).min(EDGE * 2.).as_uvec2();
        for z in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let reach = GRADE * (point(x, z).distance(p) - radius).max(0.);
                let h = &mut grid[z * W + x];
                *h = h.clamp(level - reach, level + reach);
            }
        }
        level
    };
    pad(BASE, 8.5, Some(0.));
    pad(HEARTH, 6.5, Some(0.));
    // The unbroken heightfield doubles as the bridge deck. Exposed water
    // between the rims is cut from the snow mesh and fenced off in physics.
    pad(map.airstrip().center(), 10.4, Some(1.25));
    pad(map.crossing().center(), 5.25, Some(1.25));
    pad(map.quay() + Vec2::X, 5.5, Some(-1.85));
    for machine in map.machinery() {
        pad(machine.center(), 4.25, None);
    }
    for (p, rise) in map.towers.into_iter().zip([5.65, 4.65, 4.0]) {
        pad(p, 4.5, Some(rise + rng.range(-0.4, 0.4)));
    }
    pad(map.car, 5.8, Some(-1.45));
    for hut in map.shelters().take(island::BUNKER) {
        pad(hut, 5.25, None);
    }
    // Excavate the vault below a ring of snow banks. The entrance is reached
    // on foot over the same graded triangles used for the snow and the physics.
    let floor = pad(map.bunker(), 6., Some(-0.5));
    for i in 0..12 {
        let rim = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.) * 14.;
        pad(map.bunker() + rim, 0.4, Some(floor + 3.5));
    }
    for b in map.boxes {
        pad(b, 3., None);
    }
    for p in map.ponds {
        pad(p, 4., None);
    }
    // Soften the lip of each cut, retaining a level interior for foundations.
    let mut north = [0.; W];
    north.copy_from_slice(&grid[..W]);
    for z in 1..D - 1 {
        let mut west = grid[z * W];
        for (x, up) in north.iter_mut().enumerate().take(W - 1).skip(1) {
            let i = z * W + x;
            let old = grid[i];
            grid[i] = old * 0.5 + (west + grid[i + 1] + *up + grid[i + W]) * 0.125;
            *up = old;
            west = old;
        }
    }
    grid
}

static HEIGHTS: LazyLock<Vec<f32>> = LazyLock::new(|| generate(island::map()));

pub fn height(p: Vec2) -> f32 {
    let grid = (p + EDGE).clamp(Vec2::ZERO, EDGE * 2.);
    let cell = grid.as_uvec2().min(uvec2(W as u32 - 2, D as u32 - 2));
    let idx = cell.y as usize * W + cell.x as usize;
    let t = grid - cell.as_vec2();
    let h = &*HEIGHTS;
    // Southwest to northeast diagonal, matching the snow mesh and heightfield.
    if t.x + t.y <= 1. {
        h[idx] + t.x * (h[idx + 1] - h[idx]) + t.y * (h[idx + W] - h[idx])
    } else {
        let top = h[idx + W + 1];
        top + (1. - t.x) * (h[idx + W] - top) + (1. - t.y) * (h[idx + 1] - top)
    }
}

pub fn vertices() -> &'static [f32] {
    &HEIGHTS
}

/// Average across a boot-width, avoiding jitter at triangle boundaries.
pub fn tilt(p: Vec2) -> Quat {
    let gradient = |v: Vec2| height(p + v * 0.4) - height(p - v * 0.4);
    let up = vec3(-gradient(Vec2::X), 0.8, -gradient(Vec2::Y)).normalize();
    Quat::from_rotation_arc(Vec3::Y, up)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towers_and_snowcat_have_level_landings_at_different_elevations() {
        let map = island::map();
        assert!(height(map.towers[0]) - height(map.car) > 4.);
        for (pos, radius) in map
            .towers
            .map(|p| (p, 2.4))
            .into_iter()
            .chain([(map.car, 3.7), (HEARTH, 4.)])
            .chain(map.huts.map(|p| (p, 3.2)))
            .chain(map.boxes.map(|p| (p, 1.)))
            .chain(map.ponds.map(|p| (p, 1.85)))
            .chain(map.machinery().map(|rect| (rect.center(), 2.25)))
            .chain([
                (map.airstrip().center(), 8.),
                (map.crossing().center(), 3.1),
                (map.quay(), 2.25),
            ])
        {
            for i in 0..32 {
                let edge = pos + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.) * radius;
                assert!(
                    (height(edge) - height(pos)).abs() < 0.025,
                    "uneven pad at {pos}"
                );
            }
        }
    }

    #[test]
    fn generated_hills_avoid_unclimbable_steps_between_landings() {
        for seed in [0, 1, 7397, 527891, u32::MAX] {
            let map = Island::generate(seed);
            let field = generate(&map);
            for z in 1..D {
                for x in 1..W {
                    let i = z * W + x;
                    let grade = vec2(field[i] - field[i - 1], field[i] - field[i - W]);
                    assert!(
                        grade.length() < 0.75,
                        "steep bank at {} on {seed}",
                        point(x, z)
                    );
                }
            }
        }
    }

    #[test]
    fn walking_between_vertices_tracks_both_snow_triangles() {
        for z in 0..D - 1 {
            for x in 0..W - 1 {
                let a = point(x, z);
                let b = a + Vec2::X;
                let c = a + Vec2::Y;
                let d = a + Vec2::ONE;
                for corner in [a, d] {
                    let mid = (corner + b + c) / 3.;
                    let y = (height(corner) + height(b) + height(c)) / 3.;
                    assert!((height(mid) - y).abs() < 1e-5);
                }
            }
        }
    }
}
