use crate::game::BASE;
use bevy::prelude::*;

// The station's local +Z points towards the porch. Keep the walkable centre
// of the stair flight on the same axis as the storm door, at world X = 0.
pub const SCALE: Vec3 = vec3(1.5, 1.24, 1.7);
pub const DOOR: Vec2 = vec2(0., BASE.y + 1.4 * SCALE.z);
pub const STOVE: Vec2 = vec2(BASE.x - 2.077 * SCALE.x, BASE.y - 0.974 * SCALE.z);
// Centre the sleeper's hips so their head rests on the upper pillow.
pub const BED: Vec2 = vec2(BASE.x + 2.43 * SCALE.x, BASE.y - 0.97 * SCALE.z);
pub const MATTRESS: f32 = (1.834 + 0.189 + 0.044) * SCALE.y;
const LANDING: f32 = BASE.y + 2.59 * SCALE.z;
const FOOT: f32 = BASE.y + 3.4 * SCALE.z;
const FLOOR: f32 = 0.577 * SCALE.y;
const LANE: f32 = 0.60;

// Leave the centre aisle clear when the whole crew shelters together.
pub const REST: [Vec2; crate::game::SEATS] = [
    vec2(-2.5, -8.5),
    vec2(-2.5, -8.),
    vec2(-3.5, -7.),
    vec2(-3., -7.),
];

pub fn inside(p: Vec2) -> bool {
    (p.x - BASE.x).abs() < 3. * SCALE.x && p.y >= BASE.y - 2.1 * SCALE.z && p.y <= DOOR.y
}

pub fn on_steps(p: Vec2) -> bool {
    p.x.abs() <= LANE && p.y > DOOR.y && p.y < FOOT
}

pub fn near_door(p: Vec2) -> bool {
    (p.x - DOOR.x).abs() < 1.15 && (p.y - DOOR.y).abs() < 2.15
}

/// A continuous ramp across the stair treads keeps the camera and feet from
/// popping up and down. The rug covers the centre of the wood floor.
pub fn lift(p: Vec2) -> f32 {
    if inside(p) {
        let on_rug = (p - BASE - vec2(0.15, -0.08))
            .abs()
            .cmplt(vec2(2.04, 1.17))
            .all();
        FLOOR + if on_rug { 0.028 } else { 0. }
    } else if on_steps(p) {
        FLOOR * ((FOOT - p.y) / (FOOT - LANDING)).min(1.)
    } else {
        0.
    }
}

// Physical (unexpanded) footprints. The porch and the side rails leave one
// uninterrupted opening in the south wall, centred on the stair flight.
pub(super) fn walls() -> [Rect; 15] {
    let west = BASE.x - 3.29 * SCALE.x;
    let east = BASE.x + 3.29 * SCALE.x;
    let north = BASE.y - 2.34 * SCALE.z;
    let south = BASE.y + 1.64 * SCALE.z;
    let gap = LANE + 0.27;
    [
        Rect::new(west, north, east, north + 0.68),
        Rect::new(west, north, west + 0.68, south),
        Rect::new(east - 0.68, north, east, south),
        Rect::new(west, south - 0.68, -gap, south),
        Rect::new(gap, south - 0.68, east, south),
        // Porch, rails.
        Rect::new(-1.78, south, -gap, LANDING + 0.2),
        Rect::new(gap, south, 2.81, LANDING + 0.2),
        Rect::new(-1.42, LANDING, -gap, FOOT),
        Rect::new(gap, LANDING, 1.42, FOOT),
        // Stove and woodpile, table, bunk.
        Rect::new(west, north, STOVE.x + 0.85, STOVE.y + 0.92),
        Rect::new(west, north, STOVE.x - 0.1, BASE.y + 1.),
        Rect::new(BASE.x - 1.94, north, BASE.x + 0.54, BASE.y - 2.22),
        Rect::new(BASE.x + 2.82, north, east, BASE.y + 0.70),
        // Exterior logs and back ladder.
        Rect::new(east, north + 0.47, east + 0.80, BASE.y + 0.86),
        Rect::new(BASE.x - 3.54, north - 0.38, BASE.x - 2.37, north),
    ]
}
