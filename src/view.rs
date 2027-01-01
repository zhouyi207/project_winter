use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use winter_sim::{cabin, island};

/// A room is local to each camera, not a property of the shared building.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Room {
    #[default]
    Outside,
    Station,
    Hut(usize),
}

impl Room {
    pub fn at(p: Vec2) -> Self {
        if cabin::inside(p) {
            Self::Station
        } else {
            island::hut_index(p).map_or(Self::Outside, Self::Hut)
        }
    }
}

/// Clockwise quarter turns from north. Only the visual turn interpolates;
/// holding W through a turn never sends an off-axis movement to the host.
#[derive(Resource, Default, PartialEq)]
pub struct View {
    heading: i8,
    remaining: f32,
}

impl View {
    pub fn turn(&mut self, steps: i8, dt: f32) {
        self.heading = (self.heading + steps).rem_euclid(4);
        self.remaining += steps as f32;
        let travel = dt / 0.18;
        self.remaining -= self.remaining.clamp(-travel, travel);
    }

    pub fn bearing(&self) -> f32 {
        (self.heading as f32 - self.remaining) * FRAC_PI_2
    }

    pub fn world_direction(&self, screen: Vec2) -> Vec2 {
        [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y][self.heading as usize].rotate(screen)
    }

    pub fn follow(&self, focus: Vec3, room: Room) -> Transform {
        let (pitch, distance) = match room {
            Room::Outside => (FRAC_PI_4, 26.),
            Room::Station => (0.41, 5.7),
            Room::Hut(_) => (0.42, 4.35),
        };
        let rotation = Quat::from_euler(EulerRot::YXZ, -self.bearing(), -pitch, 0.);
        Transform::from_translation(focus + rotation * Vec3::Z * distance).with_rotation(rotation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winter_sim::game::{BASE, HEARTH};

    #[test]
    fn four_turns_align_walking_the_camera_and_absolute_north() {
        for step in [-1, 1] {
            let mut view = View::default();
            for i in 0..=4 {
                let forward = [
                    Vec2::NEG_Y,
                    Vec2::X * step as f32,
                    Vec2::Y,
                    Vec2::NEG_X * step as f32,
                ][i % 4];
                assert_eq!(view.world_direction(Vec2::NEG_Y), forward);
                for room in [Room::Outside, Room::Station, Room::Hut(0)] {
                    let camera = view.follow(Vec3::Y, room);
                    assert!(camera.forward().xz().normalize().distance(forward) < 1e-5);
                    let north = Vec2::from_angle(-view.bearing()).rotate(Vec2::NEG_Y);
                    assert!(view.world_direction(north).distance(Vec2::NEG_Y) < 1e-5);
                }
                view.turn(step, 0.25);
            }
        }
    }

    #[test]
    fn crossing_doorways_changes_the_lens_not_the_heading() {
        let mut view = View::default();
        view.turn(-1, 0.04);
        view.turn(1, 0.25);
        assert_eq!(view.bearing(), 0.);
        let outside = Room::at(HEARTH);
        assert_eq!(outside, Room::Outside);
        assert_eq!(Room::at(cabin::DOOR + Vec2::Y * 0.1), outside);
        assert_eq!(Room::at(cabin::DOOR - Vec2::Y * 0.1), Room::Station);
        let remote = island::map().huts;
        for (i, p) in remote.into_iter().enumerate() {
            assert_eq!(Room::at(p), Room::Hut(i));
            assert_eq!(Room::at(p + Vec2::Y * 2.), outside);
        }
        for p in [BASE, remote[0]] {
            let room = Room::at(p);
            let camera = view.follow(Vec3::ZERO, room);
            assert!(
                camera.translation.length() < view.follow(Vec3::ZERO, outside).translation.length()
            );
            assert_eq!(view.world_direction(Vec2::NEG_Y), Vec2::NEG_Y);
        }
    }
}
