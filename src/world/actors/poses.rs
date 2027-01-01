use super::*;
use Supply::*;
use drops::{Grip, Hands};
use winter_sim::arsenal::ranged;

// art/ranger.py: all suit joints have identity bind rotations. Cache only the
// entity IDs for this imported instance; changing suits replaces the whole rig.
pub(super) const JOINTS: [&str; 10] = [
    "Spine",
    "Chest",
    "Neck",
    "Head",
    "RightUpperArm",
    "RightForearm",
    "RightHand",
    "LeftUpperArm",
    "LeftForearm",
    "LeftHand",
];

#[derive(Component)]
pub(in crate::world) struct UpperBody(pub(super) [Entity; JOINTS.len()]);

impl UpperBody {
    pub(super) fn right_hand(&self) -> Entity {
        self.0[6]
    }
    pub(super) fn left_hand(&self) -> Entity {
        self.0[9]
    }
}

pub(in crate::world) const RIGHT_PALM: Vec3 = vec3(0.015, -0.082, 0.027);
pub(super) const LEFT_PALM: Vec3 = vec3(-0.015, -0.082, 0.027);

// The gloves point down at bind; in the firing frame their thumbs face up.
pub(in crate::world) fn aimed(kind: Supply) -> Transform {
    let palm = if kind == Bow { LEFT_PALM } else { RIGHT_PALM };
    let mut mount =
        Transform::from_translation(palm).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    match kind {
        Axe => mount.rotate_local_y(-FRAC_PI_2),
        Stone => {
            mount.scale = Vec3::splat(0.62);
            mount.translation += vec3(0., -0.045, 0.012);
        }
        _ => (),
    }
    mount
}

pub(super) const FULL_DRAW: f32 = 0.555;

// Relative to the chest pivot, in actor axes. Left mitten holds the bow,
// right mitten holds the other weapons. Keep the butt against the shoulder.
pub(super) fn grip_point(kind: Supply) -> Vec3 {
    match kind {
        Bow => vec3(-0.065, 0.17, 0.675),
        Crossbow => vec3(-0.13, 0.062, 0.32),
        Pistol => vec3(-0.055, 0.095, 0.51),
        Rifle => vec3(-0.165, 0.078, 0.305),
        Shotgun => vec3(-0.155, 0.052, 0.31),
        _ => vec3(-0.23, 0.42, 0.48),
    }
}

fn ease(from: f32, to: f32, t: f32) -> f32 {
    let u = ((t - from) / (to - from)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

#[derive(Component)]
pub(super) struct Slide(Entity);

pub(in crate::world) fn bind_slide(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name, Without<Mesh3d>>,
) {
    let slide = children
        .iter_descendants(event.entity)
        .find(|&e| names.get(e).is_ok_and(|name| name.as_str() == "Slide"))
        .expect("Gun mechanism");
    commands.entity(event.entity).insert(Slide(slide));
}

fn angles(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)
}

// Presentation only. Keep the last *displayed* rotations, not an animation
// clip or an old target: a second swap can interrupt the first one anywhere.
#[derive(Default)]
pub(super) struct Layer {
    rig: Option<Entity>,
    tick: u64,
    hands: Option<Hands>,
    phase: f32,
    last: [Quat; 9],
    fired: Option<(u64, Supply)>,
    age: f32,
    draw: f32,
    released: f32,
    reloading: Option<Supply>,
    reload: f32,
}

// Follow the charge and recovery counters between packets. Never run ahead of
// a confirmed sample; close larger gaps faster without jumping to the new pose.
fn follow(value: f32, target: f32, seconds: f32, dt: f32) -> f32 {
    let gap = target - value;
    let step = dt * seconds.recip().max(12. * gap.abs());
    value + gap.clamp(-step, step)
}

impl Layer {
    fn transition(&mut self, hands: Hands, dt: f32) -> f32 {
        if self.hands != Some(hands) {
            self.phase = if self.hands.is_none() { 1. } else { 0. };
            self.hands = Some(hands);
        }
        if self.phase >= 1. {
            return 1.;
        }
        let seconds = match hands {
            Hands::FollowThrough(_) => 0.12,
            Hands::Work(_) | Hands::Empty => 0.09,
            Hands::Guard(_) => 0.145,
            Hands::Aim(Axe | Spear | Stone) => 0.18,
            _ => 0.22,
        };
        let remaining = 1. - ease(0., 1., self.phase);
        self.phase = (self.phase + dt / seconds).min(1.);
        // Incremental smoothstep, so a moving target can't flip the slerp
        // hemisphere halfway through a blend with a frozen source frame.
        if self.phase == 1. || remaining == 0. {
            1.
        } else {
            1. - (1. - ease(0., 1., self.phase)) / remaining
        }
    }

    fn sample(&mut self, game: &Game, grip: &Grip, dt: f32) {
        let seat = grip.seat;
        let kit = &game.arsenal.kits[seat];
        let fresh = self.hands.is_none();
        if let Some(shot) = game.arsenal.latest(seat)
            && self.fired != Some((shot.fired, shot.kind))
        {
            self.fired = Some((shot.fired, shot.kind));
            // Match flight::Cue for recent releases. On a room/rig cut go
            // straight to the observed part of the cycle, never replay it.
            let age = shot.age(game);
            self.age = if fresh || age >= 0.23 { age } else { 0. };
            self.released = self.draw;
        } else if self.fired.is_some() {
            // A point-blank impact can expire before the hand has returned
            // from the bolt. Finish the stroke even after the event vanishes.
            self.age += dt;
        }

        let draw = if kit.drawing.is_some() {
            f32::from(kit.draw_percent()) * 0.01
        } else {
            0.
        };
        let reload = kit.reloading.map(|kind| {
            let ticks = f32::from(ranged(kind).unwrap().reload);
            (1. - f32::from(kit.recovery) / ticks, ticks * TICK)
        });
        self.draw = if fresh || self.hands != Some(grip.hands) {
            draw
        } else {
            follow(self.draw, draw, 0.60, dt)
        };
        if let Some((t, seconds)) = reload {
            let from = if self.reloading == kit.reloading {
                self.reload
            } else {
                0.
            };
            self.reload = if fresh {
                t
            } else {
                follow(from, t, seconds, dt)
            };
            self.reloading = kit.reloading;
        } else if self.reloading.is_some() {
            // A remote snapshot can omit the last part of raising the gun.
            self.reload = follow(self.reload, 1., 0.2, dt);
            if self.reload == 1. {
                self.reloading = None;
            }
        }
    }

    fn age(&self, kind: Supply) -> f32 {
        if self.fired.is_some_and(|(_, weapon)| weapon == kind) {
            self.age
        } else {
            f32::INFINITY
        }
    }

    fn bow_draw(&self, age: f32) -> f32 {
        self.draw.max(self.released * (1. - ease(0.085, 0.34, age)))
    }
}

// The mechanisms and the gloves use the same displacements in weapon space.
fn slide(kind: Supply, age: f32) -> f32 {
    match kind {
        Pistol => 0.074 * ease(0., 0.026, age) * (1. - ease(0.041, 0.125, age)),
        Shotgun => 0.15 * ease(0.115, 0.245, age) * (1. - ease(0.285, 0.445, age)),
        Rifle => 0.11 * ease(0.21, 0.32, age) * (1. - ease(0.365, 0.47, age)),
        _ => 0.,
    }
}

struct Pose {
    body: Quat,
    gaze: Quat,
    right: Vec3,
    left: Vec3,
    right_wrist: Quat,
    left_wrist: Quat,
    elbow: Vec3,
}

impl Pose {
    fn throw(kind: Supply, draw: f32, age: Option<f32>) -> Self {
        // Lead with the elbow, coil over the outside of the hood. On release
        // transition through the projectile origin before crossing the chest.
        let (turn, lean, right, left, pitch) = if let Some(age) = age {
            let swing = ease(0.105, 0.37, age);
            (
                0.27 + 0.48 * swing,
                0.12 + 0.24 * swing,
                grip_point(kind).lerp(vec3(0.07, -0.13, 0.36), swing)
                    + Vec3::Z * (0.43 * swing * (1. - swing)),
                vec3(0.39, -0.06, 0.2).lerp(vec3(0.41, -0.23, -0.17), swing),
                0.07 + 0.92 * swing,
            )
        } else {
            let lift = ease(0., 0.69, draw);
            let coil = ease(0.24, 1., draw);
            let pitch = match kind {
                Axe => -0.12 - 0.92 * coil,
                Spear => -0.23 - 0.20 * coil,
                _ => -0.22 - 0.49 * lift,
            };
            (
                -0.24 - 0.56 * coil,
                0.06 - 0.23 * coil,
                vec3(
                    -0.41 - 0.10 * lift + 0.12 * coil,
                    0.07 + 0.44 * lift,
                    0.25 - 0.29 * lift - 0.28 * coil,
                ),
                vec3(0.37, -0.16, 0.27).lerp(vec3(0.13, 0.11, 0.67), lift),
                pitch,
            )
        };
        Self {
            body: angles(turn, lean, -0.08),
            gaze: angles(0., lean * 0.3, 0.),
            right,
            left,
            right_wrist: angles(0., pitch - FRAC_PI_2, 0.),
            left_wrist: angles(-0.12, -1.33, 0.12),
            elbow: vec3(-1., -0.35, -0.65),
        }
    }

    fn bow(draw: f32, age: f32, reload: f32, guard: bool) -> Self {
        let loose = ease(0., 0.065, age) * (1. - ease(0.11, 0.35, age));
        let reach = ease(0., 0.81, draw);
        let pull = ease(0.09, 1., draw);
        let fetch = ease(0.29, 0.50, reload) * (1. - ease(0.52, 0.72, reload));
        let weapon = angles(
            0.18 * fetch,
            0.20 * (1. - reach) - 0.115 * loose,
            0.74 - 0.74 * reach + 0.23 * fetch,
        );
        let left = vec3(0.072, -0.05, 0.485).lerp(grip_point(Bow), reach);
        let right = left
            + weapon * archery::bow_nock(pull)
            + vec3(-0.055, 0., 0.)
            + vec3(-0.135, 0.042, -0.08) * loose
            + vec3(-0.29, -0.245, -0.06) * fetch;
        Self {
            body: angles(-0.29 - 0.71 * reach, 0.08 - 0.13 * reach, 0.045 * reach),
            gaze: angles(-0.05 * reach, 0.21 * fetch, 0.08 * reach),
            right: if guard {
                vec3(-0.115, 0.215, 0.29)
            } else {
                right
            },
            left: if guard { vec3(0.08, 0.11, 0.46) } else { left },
            right_wrist: angles(0.28, -1.55 - 0.24 * pull, 0.28),
            left_wrist: weapon * Quat::from_rotation_x(-FRAC_PI_2),
            elbow: vec3(-1., -1. + 1.27 * pull, -0.68 * pull),
        }
    }

    fn brace(kind: Supply, age: f32, reload: f32, guard: bool, travel: f32) -> Self {
        let (rise, recoil, settle) = match kind {
            Pistol => (0.48, 0.115, 0.265),
            Shotgun => (0.33, 0.125, 0.375),
            Rifle => (0.19, 0.084, 0.33),
            _ => (0.12, 0.052, 0.30),
        };
        // Start on the shot ray, drive back, then let the barrel dip once.
        let kick = ease(0., 0.052, age) * (1. - ease(0.052, settle, age))
            - 0.085 * ease(0.55 * settle, settle, age) * (1. - ease(settle, settle + 0.1, age));
        // Finish working the pump/bolt before leaving it for the magazine.
        let lift = if matches!(kind, Rifle | Shotgun) {
            ease(0.30, 0.43, reload)
        } else {
            ease(0.12, 0.36, reload)
        };
        let load = lift * (1. - ease(0.75, 1., reload));
        let insert = ease(0.36, 0.55, reload) * (1. - ease(0.59, 0.80, reload));
        let pitch = match kind {
            Crossbow => 0.37,
            Pistol => -0.41,
            _ => 0.26,
        };
        let weapon = if guard {
            angles(0.62, -0.35, 0.48)
        } else {
            angles(
                0.31 * load,
                -rise * kick + pitch * load,
                -0.065 * kick + (if kind == Crossbow { 0.17 } else { 0.71 }) * load,
            )
        };
        let right = if guard {
            vec3(-0.19, 0.025, 0.335)
        } else {
            grip_point(kind)
                + vec3(-0.021, 0.038, -recoil) * kick
                + vec3(0.015, -0.11, if kind == Pistol { -0.18 } else { -0.045 }) * load
        };
        let rest = match kind {
            Pistol => vec3(0.098, -0.022, 0.002),
            Shotgun => vec3(0.054, 0.023, 0.272 - travel),
            Rifle => {
                // The bolt handle is on the +X side of the receiver.
                let bolt = ease(0.075, 0.205, age) * (1. - ease(0.47, 0.61, age));
                vec3(0.058, 0.042, 0.248).lerp(vec3(0.122, 0.048, 0.064 - travel), bolt)
            }
            _ => vec3(0.058, 0.034, 0.198),
        };
        let feed = match kind {
            Crossbow => {
                let pull = ease(0.34, 0.66, reload);
                let seat = ease(0.67, 0.80, reload);
                archery::crossbow_nock(pull) + vec3(0.04, 0.039, 0.18 * seat)
            }
            Pistol => vec3(0.061, -0.207 + 0.093 * insert, 0.),
            _ => vec3(0.062, -0.161 + 0.12 * insert, 0.143),
        };
        let left = right + weapon * rest.lerp(feed, if guard { 0. } else { load });
        Self {
            body: angles(
                if kind == Pistol { -0.06 } else { -0.51 } + 0.24 * load,
                0.13 - 0.17 * kick,
                -0.05 * kick,
            ),
            gaze: angles(
                0.,
                0.32 * load - 0.055 * kick,
                if kind == Rifle { 0.19 } else { 0.03 },
            ),
            right,
            left,
            right_wrist: weapon * Quat::from_rotation_x(-FRAC_PI_2),
            left_wrist: if kind == Crossbow {
                angles(-0.55 - 0.33 * load, -1.84 - 0.32 * load, 0.26)
            } else {
                angles(-0.55 - 0.12 * load, -1.84 + 0.24 * load, 0.26)
            },
            elbow: vec3(-0.83, -1., -0.24),
        }
    }

    fn guard(kind: Option<Supply>) -> Self {
        let (right, right_wrist) = match kind {
            Some(Torch) => (vec3(-0.405, 0.08, 0.32), angles(0.23, -0.55, -0.41)),
            Some(Spear) => (vec3(-0.265, 0.065, 0.37), angles(0.69, -1.30, -0.42)),
            Some(_) => (vec3(-0.24, 0.034, 0.335), angles(0.79, -1.61, -0.28)),
            None => (vec3(-0.142, 0.19, 0.315), angles(0.37, -2.33, -0.26)),
        };
        Self {
            body: angles(-0.36, 0.25, -0.11),
            gaze: angles(0., 0.10, 0.035),
            right,
            left: vec3(0.09, 0.235, 0.405),
            right_wrist,
            left_wrist: angles(-0.32, -2.12, 0.13),
            elbow: vec3(-0.86, -1., -0.25),
        }
    }
}

// Preserve the gait's cadence, not the full unladen swing. The shaft stays
// outside the knee on the backswing; the flame stays clear of the hood.
fn carry(kind: Supply, swing: f32) -> (Vec3, Quat) {
    match kind {
        Torch => (
            vec3(-0.42, -0.015 + 0.045 * swing, 0.37 + 0.085 * swing),
            angles(0.23, -0.53 - 0.065 * swing, -0.44),
        ),
        Spear => (
            vec3(-0.42, -0.23 + 0.06 * swing, 0.17 + 0.15 * swing),
            angles(0.08, -0.91 - 0.17 * swing, 0.),
        ),
        _ => (
            vec3(-0.405, -0.285 + 0.065 * swing, 0.135 + 0.19 * swing),
            angles(0.035, -0.38 - 0.38 * swing, -0.08),
        ),
    }
}

// Two links in actor axes. Solve with the actual imported offsets, including
// the off-axis cuff. Round the extension limit so the elbow never locks flat.
fn arm(
    [shoulder, upper, lower]: [Vec3; 3],
    body: Quat,
    target: Vec3,
    pole: Vec3,
    wrist: Quat,
) -> [Quat; 3] {
    let delta = target - body * shoulder;
    let distance = delta.length();
    let axis = if distance > 0. {
        delta / distance
    } else {
        Vec3::Z
    };
    let a = upper.length();
    let b = lower.length();
    let reach = a + b;
    let gap = distance - reach;
    let span = (0.5 * (distance + reach - (gap * gap + 0.000064).sqrt()))
        .clamp((a - b).abs() + 0.005, reach - 0.001);
    let along = (span * span + a * a - b * b) / (2. * span);
    let bend = (pole - axis * pole.dot(axis))
        .try_normalize()
        .unwrap_or_else(|| axis.any_orthonormal_vector());
    let elbow = axis * along + bend * (a * a - along * along).max(0.).sqrt();
    let arm = Quat::from_rotation_arc(body * (upper / a), elbow.normalize()) * body;
    // Work back from the grip so the glove doesn't twist independently of
    // the cuff. Neither arm inherits the other hand's wrist orientation.
    let forearm =
        Quat::from_rotation_arc(wrist * (lower / b), (axis * span - elbow).normalize()) * wrist;
    [
        body.inverse() * arm,
        arm.inverse() * forearm,
        forearm.inverse() * wrist,
    ]
}

fn rotate_toward(last: Quat, target: Quat, blend: f32, dt: f32) -> Quat {
    if dt == 0. {
        return last;
    }
    // Limit the angular step even on a missed release or a pole crossing.
    let limit = 26. * dt;
    let dot = last.dot(target).abs();
    let step = if limit < std::f32::consts::PI && dot < (0.5 * limit).cos() {
        blend.min(limit / (2. * dot.acos()))
    } else {
        blend
    };
    if step == 1. {
        target
    } else {
        last.slerp(target, step)
    }
}

pub(super) fn apply(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    time: Res<Time>,
    mut layers: Local<[Layer; SEATS]>,
    rigs: Query<(&UpperBody, &Grip)>,
    mut bows: Query<&mut archery::Launcher>,
    slides: Query<&Slide>,
    mut visibility: Query<&mut Visibility>,
    mut bones: Query<&mut Transform>,
) {
    let dt = if desk.frozen() { 0. } else { time.delta_secs() };
    for (rig, grip) in &rigs {
        let i = grip.seat;
        let layer = &mut layers[i];
        if game.phase != Phase::Playing || frame.rooms[i] != frame.room || !game.active(i) {
            layer.rig = None;
            continue;
        }
        if layer.rig != Some(rig.right_hand()) || game.elapsed_ticks() < layer.tick {
            *layer = Layer {
                rig: Some(rig.right_hand()),
                ..default()
            };
        }
        layer.tick = game.elapsed_ticks();
        let hands = grip.hands;
        let fresh = layer.hands.is_none();
        let from_clip = layer.phase == 1.
            && matches!(
                layer.hands,
                Some(Hands::Empty | Hands::Work(_) | Hands::Carry(None))
            );
        layer.sample(&game, grip, dt);
        let blend = layer.transition(hands, dt);
        if matches!(hands, Hands::Carry(None) | Hands::Empty | Hands::Work(_)) && blend == 1. {
            continue;
        }
        let stance = match hands {
            Hands::Guard(Some(kind)) if kind.ranged() => Hands::Aim(kind),
            _ => hands,
        };
        let pose = match stance {
            Hands::Empty | Hands::Work(_) | Hands::Carry(_) => None,
            Hands::FollowThrough(kind) => Some(Pose::throw(kind, 0., Some(layer.age))),
            Hands::Aim(kind @ (Axe | Spear | Stone)) => Some(Pose::throw(kind, layer.draw, None)),
            Hands::Guard(kind) => Some(Pose::guard(kind)),
            Hands::Aim(kind) => {
                let guard = matches!(hands, Hands::Guard(_));
                let age = layer.age(kind);
                let reload = if layer.reloading == Some(kind) {
                    layer.reload
                } else {
                    0.
                };
                let draw = layer.bow_draw(age);
                let travel = slide(kind, age);
                if let Some((_, entity)) = grip.held {
                    if matches!(kind, Bow | Crossbow)
                        && let Ok(launcher) = bows.get_mut(entity)
                    {
                        let kit = &game.arsenal.kits[i];
                        let p = &game.players[i];
                        let seat = if kind == Bow { 0.66 } else { 0.78 };
                        let loaded = kit.ready(kind, p) > 0 || reload >= seat && p.has(Arrow);
                        let nock = if kind == Bow {
                            let pull = ease(0.09, 1., draw) * (1. - ease(0., 0.052, age));
                            archery::bow_nock(pull)
                        } else {
                            let pull = if loaded {
                                1.
                            } else {
                                (1. - ease(0., 0.045, age))
                                    .max(ease(0.34, 0.66, reload) * (1. - ease(0.84, 1., reload)))
                            };
                            archery::crossbow_nock(pull)
                        };
                        archery::Launcher::pose(
                            launcher,
                            kind,
                            loaded,
                            nock,
                            &mut bones,
                            &mut visibility,
                        );
                    } else if let Ok(slide) = slides.get(entity) {
                        bones
                            .get_mut(slide.0)
                            .unwrap()
                            .set_if_neq(Transform::from_xyz(0., 0., -travel));
                    }
                }
                Some(if kind == Bow {
                    Pose::bow(draw, age, reload, guard)
                } else {
                    Pose::brace(kind, age, reload, guard, travel)
                })
            }
        };

        let [spine, chest, neck, head, ru, rf, rh, lu, lf, lh] = bones.get_many_mut(rig.0).unwrap();
        let mut target = [
            chest.rotation,
            neck.rotation,
            head.rotation,
            ru.rotation,
            rf.rotation,
            rh.rotation,
            lu.rotation,
            lf.rotation,
            lh.rotation,
        ];
        // Capture the evaluated clip only when leaving it. In particular
        // don't keep touching ten bones on unarmed or working characters.
        if from_clip {
            layer.last = target;
        }
        let right = [ru.translation, rf.translation, rh.translation];
        if let Some(pose) = pose {
            // The hips and spine keep breathing beneath the sight line.
            target[0] = spine.rotation.inverse() * pose.body;
            target[1] = pose.body.inverse() * pose.gaze;
            target[2] = head.rotation.slerp(Quat::IDENTITY, 0.76);
            target[3..6].copy_from_slice(&arm(
                right,
                pose.body,
                pose.right - pose.right_wrist * RIGHT_PALM,
                pose.elbow,
                pose.right_wrist,
            ));
            target[6..].copy_from_slice(&arm(
                [lu.translation, lf.translation, lh.translation],
                pose.body,
                pose.left - pose.left_wrist * LEFT_PALM,
                vec3(0.63, -1., -0.18),
                pose.left_wrist,
            ));
        } else if let Hands::Carry(Some(kind)) = hands {
            let swing = ((ru.rotation * Vec3::NEG_Y).z * 1.42).clamp(-1., 1.);
            let (point, wrist) = carry(kind, swing);
            target[3..6].copy_from_slice(&arm(
                right,
                spine.rotation * chest.rotation,
                point - wrist * RIGHT_PALM,
                vec3(-0.67, -1., -0.57),
                wrist,
            ));
        }

        let joints = [chest, neck, head, ru, rf, rh, lu, lf, lh];
        for ((mut joint, last), rotation) in joints.into_iter().zip(&mut layer.last).zip(target) {
            *last = if fresh {
                rotation
            } else {
                rotate_toward(*last, rotation, blend, dt)
            };
            if joint.rotation != *last {
                joint.rotation = *last;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Off-axis bind translations of the shared suit armature (metres).
    const RIGHT: [Vec3; 3] = [
        vec3(-0.26, 0.11, 0.),
        vec3(-0.07, -0.26, -0.01),
        vec3(-0.02, -0.21, 0.06),
    ];

    fn forward(links: [Vec3; 3], body: Quat, local: [Quat; 3]) -> (Vec3, Quat) {
        let upper = body * local[0];
        let forearm = upper * local[1];
        (
            body * links[0] + upper * links[1] + forearm * links[2],
            forearm * local[2],
        )
    }

    #[test]
    fn folded_straight_and_collinear_arms_keep_both_lengths_and_the_grip_rotation() {
        let wrist = angles(0.2, -1.43, 0.1);
        let [root, upper, lower] = RIGHT;
        for delta in [Vec3::ZERO, Vec3::Z * 0.001, Vec3::Z * 0.374, Vec3::Z * 2.] {
            let solved = arm(RIGHT, Quat::IDENTITY, root + delta, Vec3::Z, wrist);
            let (hand, rotation) = forward(RIGHT, Quat::IDENTITY, solved);
            let elbow = root + solved[0] * upper;
            assert!((hand.distance(elbow) - lower.length()).abs() < 0.0001);
            assert!(rotation.dot(wrist).abs() > 0.99999);
            let expected = delta.length().clamp(
                upper.length() - lower.length(),
                upper.length() + lower.length(),
            );
            assert!((hand.distance(root) - expected).abs() < 0.006);
        }
    }

    #[test]
    fn arrow_and_barrels_begin_recoil_on_the_projectile_ray() {
        for kind in [Bow, Crossbow, Rifle, Shotgun, Pistol] {
            let (links, pose, palm, pole) = if kind == Bow {
                (
                    RIGHT.map(|link| link * vec3(-1., 1., 1.)),
                    Pose::bow(1., 0., 0., false),
                    LEFT_PALM,
                    Vec3::X,
                )
            } else {
                (
                    RIGHT,
                    Pose::brace(kind, 0., 0., false, 0.),
                    RIGHT_PALM,
                    Vec3::NEG_X,
                )
            };
            let (point, rotation) = if kind == Bow {
                (pose.left, pose.left_wrist)
            } else {
                (pose.right, pose.right_wrist)
            };
            let solved = arm(
                links,
                pose.body,
                point - rotation * palm,
                pole - Vec3::Y,
                rotation,
            );
            let (hand, orientation) = forward(links, pose.body, solved);
            let mount = aimed(kind);
            let muzzle = hand + orientation * mount.transform_point(tip(kind));
            assert!(
                muzzle.distance(grip_point(kind) + tip(kind)) < 0.004,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn interrupting_an_equip_and_pausing_does_not_pop_or_finish_the_guard() {
        let mut layer = Layer::default();
        let mut joint = Quat::IDENTITY;
        let dt = 1. / 120.;
        layer.transition(Hands::Carry(None), dt);
        for _ in 0..8 {
            joint = rotate_toward(
                joint,
                angles(0., -1.6, 0.),
                layer.transition(Hands::Aim(Rifle), dt),
                dt,
            );
        }
        let guard = Hands::Guard(None);
        let target = angles(2.2, 0.73, -0.9);
        let first = rotate_toward(joint, target, layer.transition(guard, dt), dt);
        assert!(first.dot(joint).abs() > 0.999);
        let held = layer.phase;
        assert_eq!(
            rotate_toward(first, target, layer.transition(guard, 0.), 0.),
            first
        );
        assert_eq!(layer.phase, held);
        joint = first;
        for _ in 0..24 {
            joint = rotate_toward(joint, target, layer.transition(guard, dt), dt);
        }
        assert!(joint.dot(target).abs() > 0.99999);
    }

    #[test]
    fn point_blank_impact_expiry_does_not_cut_off_the_bolt_return() {
        let mut game = Game::lobby();
        let mut grip = Grip::new(0, Entity::PLACEHOLDER);
        grip.hands = Hands::Aim(Rifle);
        let mut layer = Layer::default();
        layer.transition(grip.hands, TICK);
        game.arsenal.shots[0] = Some(winter_sim::arsenal::Shot {
            pos: Vec2::ZERO,
            direction: Vec2::Y,
            kind: Rifle,
            travelled: 0.,
            charged: false,
            fired: game.elapsed_ticks(),
        });
        layer.sample(&game, &grip, TICK);
        for _ in 0..14 {
            layer.sample(&game, &grip, TICK);
        }
        game.arsenal.shots[0] = None;
        let age = layer.age(Rifle);
        layer.sample(&game, &grip, 0.);
        assert_eq!(layer.age(Rifle), age);
        layer.sample(&game, &grip, TICK / 2.);
        assert!((layer.age(Rifle) - age - TICK / 2.).abs() < 1e-5);
        assert!(layer.age(Shotgun).is_infinite());
    }

    #[test]
    fn skipped_charge_samples_catch_up_between_ticks_without_overshoot() {
        let dt = TICK / 4.;
        let a = follow(0.3, 0.78, 0.6, dt);
        let b = follow(a, 0.78, 0.6, dt);
        assert!(0.3 < a && a < b && b < 0.78);
        assert_eq!(follow(b, 0.78, 0.6, 0.), b);
        let mut t = b;
        for _ in 0..36 {
            t = follow(t, 0.78, 0.6, dt);
            assert!(t <= 0.78);
        }
        assert_eq!(t, 0.78);
    }
}
