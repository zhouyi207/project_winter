mod mesh;

use super::*;
use crate::menu::Mode;
use winter_sim::arsenal::{Impact, Shot};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(PostUpdate, present.in_set(Present));
}

#[derive(Clone, Copy)]
enum Part {
    Dart,
    Rock,
    Hatchet,
    Lance,
    Shadow,
    Flash,
    Smoke,
    Wake,
    Beam,
    Left,
    Right,
    Hit,
    Block,
    Snow,
}

#[derive(Component)]
struct Piece(usize, Part);

const STEPS: usize = 12;
#[derive(Resource)]
pub(in crate::world) struct Munitions {
    fade: [Paint; STEPS],
    flash: Handle<Mesh>,
    dart: Handle<Mesh>,
    solid: Paint,
}

impl Munitions {
    // A child of the actual weapon, so the flare tracks the animated muzzle
    // throughout recoil. Smoke, tracers and spent arrows stay in world space.
    pub(in crate::world) fn flash(&self, seat: usize) -> impl Bundle + use<> {
        (
            Piece(seat, Part::Flash),
            Visibility::Hidden,
            shared_layers(),
            NotShadowCaster,
            object(&self.flash, &self.fade[STEPS - 1], Transform::IDENTITY),
        )
    }

    pub(in crate::world) fn loose_arrow(&self) -> impl Bundle + use<> {
        let rotation = Quat::from_rotation_y(1.42);
        let tip = rotation * Vec3::Z * 0.47 + Vec3::Y * 0.073;
        let pose = Transform::from_translation(tip)
            .with_rotation(rotation)
            .with_scale(vec3(0.66, 0.66, 0.94));
        object(&self.dart, &self.solid, pose)
    }
}

fn prepare(
    mut commands: Commands,
    models: Res<drops::Supplies>,
    shapes: Res<Shapes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let layers = shared_layers();
    let solid = materials.add(StandardMaterial {
        cull_mode: None,
        ..default()
    });
    let fade = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., (i + 1) as f32 / STEPS as f32),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        })
    });
    let dart = meshes.add(mesh::arrow());
    let tracer = meshes.add(mesh::ribbon(true));
    let particles = [
        (Part::Beam, tracer.clone()),
        (Part::Left, tracer.clone()),
        (Part::Right, tracer),
        (Part::Wake, meshes.add(mesh::ribbon(false))),
        (Part::Smoke, meshes.add(mesh::smoke())),
        (Part::Hit, meshes.add(mesh::burst(Part::Hit))),
        (Part::Block, meshes.add(mesh::burst(Part::Block))),
        (Part::Snow, meshes.add(mesh::burst(Part::Snow))),
    ];
    for seat in 0..SEATS {
        let slot = |part| {
            (
                Piece(seat, part),
                Visibility::Hidden,
                layers.clone(),
                NotShadowCaster,
            )
        };
        for (part, kind) in [
            (Part::Rock, Stone),
            (Part::Hatchet, Axe),
            (Part::Lance, Spear),
        ] {
            commands
                .spawn((slot(part), models.model(kind), Transform::IDENTITY))
                .observe(drops::layers_ready);
        }
        commands.spawn((slot(Part::Dart), object(&dart, &solid, Transform::IDENTITY)));
        commands.spawn((
            slot(Part::Shadow),
            object(&shapes.plane, &shapes.shadow, Transform::IDENTITY),
        ));
        for (part, mesh) in &particles {
            commands.spawn((
                slot(*part),
                object(mesh, &fade[STEPS - 1], Transform::IDENTITY),
            ));
        }
    }
    commands.insert_resource(Munitions {
        fade,
        flash: meshes.add(mesh::flash()),
        dart,
        solid,
    });
}

// A packet may first show a round *after* it landed. Start each short cue
// once, at observation, not on each repeat of that snapshot. Consume hidden
// cues too: stepping into a room must never replay an old muzzle flash.
#[derive(Default)]
struct Cue {
    fired: Option<u64>,
    elapsed: f32,
}

impl Cue {
    fn sample(&mut self, shot: Shot, dt: f32, visible: bool) -> f32 {
        if self.fired.replace(shot.fired) != Some(shot.fired) {
            self.elapsed = 0.;
        } else {
            self.elapsed += dt;
        }
        if !visible {
            self.elapsed = f32::INFINITY;
        }
        self.elapsed
    }
}

#[derive(Default)]
struct Track {
    release: Cue,
    impact: Cue,
    distance: f32,
}

#[derive(Default)]
struct History {
    room: Option<Room>,
    residence: f32,
    busy: bool,
    seats: [Track; SEATS],
}

// One fixed set per seat. An older impact can coexist with the next round.
#[derive(Default)]
struct Display([Option<(Transform, f32)>; Part::Snow as usize + 1]);

impl Display {
    fn draw(&mut self, part: Part, pose: Transform, opacity: f32) {
        self.0[part as usize] = Some((pose, opacity));
    }

    fn streak(&mut self, part: Part, sight: Vec3, tail: Vec3, tip: Vec3, width: f32, alpha: f32) {
        let line = tail - tip;
        let length = line.length();
        if length > 0.025 {
            let pose = Transform::from_translation(tip)
                .looking_to(line, sight)
                .with_scale(vec3(width, 1., length));
            self.draw(part, pose, alpha);
        }
    }

    fn discharge(&mut self, path: &Path, time: f32, frame: &Frame, held: Option<Supply>) {
        let muzzle = at(path.origin, cabin::lift(path.origin)) + path.yaw * path.offset;
        if Room::at(muzzle.xz()) != frame.room {
            return;
        }
        let power = match path.shot.kind {
            Pistol => 0.76,
            Shotgun => 1.22,
            _ => 1.,
        };
        let size = power * (1. - time / 0.092);
        if size > 0. && held == Some(path.shot.kind) {
            let length = if path.contact {
                size.min((path.shot.travelled - path.offset.z) / 0.79)
                    .max(0.05)
            } else {
                size
            };
            let pose = Transform::from_translation(actors::tip(path.shot.kind))
                .with_scale(vec3(size, size, length));
            self.draw(Part::Flash, pose, (1. - time / 0.092).sqrt());
        }
        let t = time / 0.23;
        let cloud = muzzle + path.yaw * vec3(-0.12 * t, 0.31 * t, 0.12 + 0.32 * t);
        let pose = Transform::from_translation(cloud)
            .looking_to(-frame.sight, Vec3::Y)
            .with_scale(Vec3::splat((0.08 + t * 0.29) * power));
        self.draw(
            Part::Smoke,
            pose,
            (1. - t) * (0.22 + 0.78 * (t * 4.).min(1.)),
        );
    }

    fn bullet(&mut self, path: &Path, sight: Vec3, distance: f32, after: f32) {
        let t = after / 0.105;
        let length = match path.shot.kind {
            Pistol => 3.4,
            Rifle => 5.1,
            _ => 2.55,
        };
        let start = (distance - length * (1. - t)).max(path.offset.z);
        if distance <= start {
            return;
        }
        let tail = path.point(start);
        let tip = path.point(distance);
        self.streak(Part::Beam, sight, tail, tip, 1. - t * 0.55, 1. - t);
        if path.shot.kind == Shotgun {
            // Glints in the same load, not independent pellets or contacts.
            for (part, side, lead) in [(Part::Left, -1., 0.86), (Part::Right, 1., 0.72)] {
                let drift = path.yaw * vec3(side * 0.067, side * 0.018, 0.);
                let a = tail + drift * (start - path.offset.z);
                let b = tip + drift * (distance - path.offset.z);
                self.streak(part, sight, a, a.lerp(b, lead), 0.66, 0.86 * (1. - t));
            }
        }
    }

    fn projectile(&mut self, path: &Path, frame: &Frame, distance: f32) {
        let shot = path.shot;
        let d = distance.max(path.offset.z);
        let tip = path.point(d);
        if Room::at(tip.xz()) != frame.room {
            return;
        }
        let back = path.point((d - 0.55).max(path.offset.z));
        let mut pose = Transform::from_translation(tip).with_rotation(path.yaw);
        if tip.distance_squared(back) > 0.0001 {
            pose.look_to(back - tip, Vec3::Y);
        }
        let forward = pose.rotation * Vec3::Z;
        let (part, length) = match shot.kind {
            Bow | Crossbow => {
                let length = if shot.kind == Bow { 1.04 } else { 0.78 };
                pose.scale.z = length;
                (Part::Dart, length)
            }
            Spear => {
                // The GLB pivots at the grip and already points along +Z.
                pose.translation -= forward * 1.197;
                (Part::Lance, 1.667)
            }
            Axe => {
                pose.rotation = path.yaw
                    * Quat::from_rotation_x(distance * 1.36)
                    * Quat::from_rotation_y(-FRAC_PI_2);
                pose.translation -= pose.rotation * vec3(0.035, 0.21, 0.);
                (Part::Hatchet, 0.)
            }
            Stone => {
                pose.scale = Vec3::splat(0.72);
                pose.rotation = path.yaw
                    * Quat::from_rotation_x(distance * 1.04)
                    * Quat::from_rotation_z(distance * 0.66);
                pose.translation -= pose.rotation * Vec3::Y * 0.072;
                (Part::Rock, 0.)
            }
            _ => unreachable!(),
        };
        self.draw(part, pose, 1.);
        let center = (tip - forward * (length * 0.5)).xz();
        let shadow = on_snow(
            center,
            cabin::lift(center) + 0.027,
            vec3(0.39, 1., 0.4 + 0.56 * length),
            path.angle,
        );
        self.draw(Part::Shadow, shadow, 1.);
        let tail = tip - forward * length;
        let wake = (distance - path.offset.z).clamp(0., 1.15);
        self.streak(
            Part::Wake,
            frame.sight,
            tail - forward * wake,
            tail,
            1.35,
            if shot.charged { 0.88 } else { 0.6 },
        );
    }

    fn burst(&mut self, impact: Impact, time: f32) {
        let path = Path::new(impact.shot, Some(impact));
        let part = if impact.hit {
            Part::Hit
        } else if impact.blocked {
            Part::Block
        } else {
            Part::Snow
        };
        let t = time / 0.24;
        let spread = 0.32 + 0.8 * (1. - (1. - t).powi(3));
        let mut center = path.point(impact.shot.travelled);
        center.y += t * (0.25 - 0.55 * t);
        let pose = Transform::from_translation(center)
            .with_rotation(path.yaw)
            .with_scale(Vec3::splat(spread));
        self.draw(part, pose, 1. - t * t);
    }
}

// Sample the authoritative line in metres, not wall-clock flight time. The
// side offset converges from the weapon to the centre of the collision lane.
struct Path {
    shot: Shot,
    origin: Vec2,
    offset: Vec3,
    angle: f32,
    yaw: Quat,
    contact: bool,
}

impl Path {
    fn new(shot: Shot, impact: Option<Impact>) -> Self {
        let angle = shot.direction.x.atan2(shot.direction.y);
        Self {
            shot,
            origin: shot.origin(),
            offset: actors::muzzle_offset(shot.kind),
            angle,
            yaw: Quat::from_rotation_y(angle),
            contact: impact.is_some_and(|i| i.hit || i.blocked),
        }
    }

    fn point(&self, distance: f32) -> Vec3 {
        let shot = self.shot;
        let d = (distance - self.offset.z).max(0.);
        let t = d / (shot.range() - self.offset.z);
        let peak = match shot.kind {
            Stone => 0.86,
            Axe => 0.62,
            Spear => 0.38,
            Bow => 0.29,
            Crossbow => 0.13,
            _ => 0.,
        };
        let mut y = self.offset.y + 4. * peak * t * (1. - t) - (self.offset.y - 0.09) * t.powi(4);
        let mut side = self.offset.x * (1. - d / 3.).max(0.).powi(2);
        if self.contact {
            let settle = (shot.travelled - distance).clamp(0., 1.);
            y = 1.12 + (y - 1.12) * settle;
            side *= settle;
        }
        let p =
            shot.pos + shot.direction * (distance - shot.travelled) - shot.direction.perp() * side;
        at(p, cabin::lift(p) + y)
    }
}

impl Track {
    fn sample(
        &mut self,
        g: &Game,
        frame: &Frame,
        seat: usize,
        dt: f32,
        residence: f32,
        out: &mut Display,
    ) {
        let Some(shot) = g.arsenal.latest(seat) else {
            return;
        };
        let landed = g.arsenal.impacts[seat];
        let mut after = 0.;
        if let Some(impact) = landed {
            let visible = Room::at(impact.shot.pos) == frame.room && impact.age(g) <= residence;
            let time = self.impact.sample(impact.shot, dt, visible);
            if time < 0.24 {
                out.burst(impact, time);
            }
            if impact.shot.fired == shot.fired {
                after = time;
            }
        }
        let new = self.release.fired != Some(shot.fired);
        let active = g.arsenal.shots[seat].is_some();
        let gun = matches!(shot.kind, Pistol | Rifle | Shotgun);
        let age = shot.age(g);
        let visible =
            age <= residence && (!new || age < 0.23) && Room::at(shot.origin()) == frame.room;
        let time = self.release.sample(shot, dt, visible);
        let flash = gun && time < 0.23;
        let moving =
            (active || after < if gun { 0.105 } else { 0.045 }) && Room::at(shot.pos) == frame.room;
        if !flash && !moving {
            return;
        }
        let path = Path::new(shot, landed.filter(|i| i.shot.fired == shot.fired));
        if flash {
            out.discharge(&path, time, frame, g.players[seat].equipped());
        }
        if !moving {
            return;
        }
        // Follow between snapshots, never predict beyond the last swept point.
        // Catch up immediately on a cut, a skipped launch or a confirmed hit.
        self.distance = if new || !active || residence == 0. {
            shot.travelled
        } else {
            let speed = shot.speed();
            (self.distance + speed * dt).clamp(shot.travelled - 2. * TICK * speed, shot.travelled)
        };
        if gun {
            out.bullet(&path, frame.sight, self.distance, after);
        } else if active || self.distance >= path.offset.z {
            out.projectile(&path, frame, self.distance);
        }
    }
}

fn present(
    g: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    time: Res<Time>,
    art: Res<Munitions>,
    mut history: Local<History>,
    mut pieces: Query<(
        &Piece,
        &mut Transform,
        &mut Visibility,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
    )>,
) {
    let playing = g.phase == Phase::Playing;
    let busy = playing
        && (g.arsenal.shots.iter().any(Option::is_some)
            || g.arsenal.impacts.iter().any(Option::is_some));
    let paused = desk.mode == Mode::Solo && desk.overlay_open() && desk.journal.is_none();
    let dt = if paused { 0. } else { time.delta_secs() };
    if !playing {
        history.room = None;
    } else if history.room.replace(frame.room) != Some(frame.room) {
        history.residence = 0.;
    } else {
        history.residence = (history.residence + dt).min(2.);
    }
    if !busy && !history.busy {
        return;
    }
    history.busy = busy;
    let mut display: [Display; SEATS] = default();
    if busy {
        let residence = history.residence;
        for (seat, out) in display.iter_mut().enumerate() {
            history.seats[seat].sample(&g, &frame, seat, dt, residence, out);
        }
    } else {
        history.seats = default();
    }
    for (piece, mut pose, mut visibility, paint) in &mut pieces {
        let Some((next, alpha)) = display[piece.0].0[piece.1 as usize] else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        pose.set_if_neq(next);
        visibility.set_if_neq(Visibility::Inherited);
        if piece.1 as usize >= Part::Flash as usize
            && let Some(mut paint) = paint
        {
            let step = (alpha * (STEPS - 1) as f32).round() as usize;
            if paint.0 != art.fade[step] {
                paint.0 = art.fade[step].clone();
            }
        }
    }
}
