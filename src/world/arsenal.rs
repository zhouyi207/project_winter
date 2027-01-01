mod flight;

pub(super) use flight::Munitions;

use super::*;
use Supply::*;
use winter_sim::arsenal::{DEVICES, Device, LIGHT_RADIUS, SMOKE_RADIUS};

pub(super) fn plugin(app: &mut App) {
    flight::plugin(app);
    app.add_systems(Startup, prepare)
        .add_systems(PostUpdate, (devices, effects).in_set(Present));
}

#[derive(Component)]
enum Effect {
    Mist { slot: usize, phase: f32 },
    Armed(usize),
    Pulse(usize),
}

#[derive(Resource)]
struct Vapor(Paint);

fn prepare(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Vapor(materials.add(StandardMaterial {
        base_color: Color::srgba(0.43, 0.50, 0.56, 0.48),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 1.,
        ..default()
    })));
    let layers = shared_layers();
    for seat in 0..SEATS {
        commands.spawn((
            Effect::Pulse(seat),
            object(&shapes.sphere, &shapes.orange, Transform::IDENTITY),
            Visibility::Hidden,
            layers.clone(),
            NotShadowCaster,
        ));
    }
}

#[derive(Clone, Copy)]
struct Deployed {
    kind: Supply,
    pos: Vec2,
    root: Entity,
}

fn devices(
    mut commands: Commands,
    g: Res<Game>,
    models: Res<drops::Supplies>,
    shapes: Res<Shapes>,
    vapor: Res<Vapor>,
    kindling: Res<firelight::Kindling>,
    mut shown: Local<[Option<Deployed>; DEVICES]>,
) {
    for (slot, (old, current)) in shown.iter_mut().zip(&g.arsenal.devices).enumerate() {
        if let Some(prev) = old {
            if current.is_some_and(|d| d.kind == prev.kind && d.pos == prev.pos) {
                continue;
            }
            commands.entity(prev.root).despawn();
            *old = None;
        }
        let Some(Device { pos, kind, .. }) = *current else {
            continue;
        };
        let layers = RenderLayers::layer(Room::at(pos).layer());
        let root = commands
            .spawn((
                on_snow(pos, cabin::lift(pos) + 0.03, Vec3::ONE, 0.),
                Visibility::Inherited,
            ))
            .id();
        *old = Some(Deployed { kind, pos, root });
        commands
            .spawn((
                models.model(kind),
                Transform::IDENTITY,
                ChildOf(root),
                layers.clone(),
            ))
            .observe(drops::layers_ready);
        commands.spawn((
            shapes.contact(Transform::from_scale(vec3(0.86, 1., 0.74))),
            ChildOf(root),
            layers.clone(),
        ));
        match kind {
            Smoke => {
                for n in 0..8 {
                    let phase = n as f32 * TAU / 8.;
                    commands.spawn((
                        Effect::Mist { slot, phase },
                        ChildOf(root),
                        layers.clone(),
                        object(&shapes.sphere, &vapor.0, Transform::IDENTITY),
                        NotShadowCaster,
                    ));
                }
            }
            Flare => {
                commands.spawn((
                    ChildOf(root),
                    layers.clone(),
                    PointLight {
                        color: Color::srgb(1., 0.36, 0.15),
                        intensity: 240_000.,
                        range: LIGHT_RADIUS,
                        ..default()
                    },
                    Transform::from_xyz(0., 1.25, 0.),
                ));
                commands.spawn((ChildOf(root), layers, kindling.signal(pos)));
            }
            _ => {
                commands.spawn((
                    Effect::Armed(slot),
                    ChildOf(root),
                    layers,
                    object(&shapes.sphere, &shapes.gold, Transform::IDENTITY),
                    NotShadowCaster,
                ));
            }
        }
    }
}

fn effects(
    g: Res<Game>,
    frame: Res<Frame>,
    mut effects: Query<(&Effect, &mut Transform, &mut Visibility)>,
) {
    let time = frame.seconds;
    for (effect, mut pose, mut visibility) in &mut effects {
        let transform = match *effect {
            Effect::Mist { slot, phase } => g.arsenal.devices[slot].map(|d| {
                let angle = phase + time * 0.24;
                let puff = 0.5 + 0.5 * (phase * 3. + time * 1.7).sin();
                let r = SMOKE_RADIUS * (0.30 + 0.23 * puff);
                let scale = (1.6 + 0.5 * puff) * (d.ticks as f32 * TICK).min(1.);
                Transform::from_xyz(r * angle.cos(), 0.68 + puff, r * angle.sin())
                    .with_scale(Vec3::splat(scale))
            }),
            Effect::Armed(slot) => g.arsenal.devices[slot]
                .filter(|d| d.ticks == 0 && d.pos.distance_squared(frame.focus) < 36.)
                .map(|_| {
                    Transform::from_xyz(0., 0.32, 0.)
                        .with_scale(Vec3::splat(0.055 + 0.025 * (time * 7.).sin()))
                }),
            Effect::Pulse(n) => g.arsenal.sounds[n]
                .filter(|e| matches!(e.kind, Alarm | Mine) && Room::at(e.pos) == frame.room)
                .and_then(|e| {
                    let age = 6. - f32::from(e.ticks) * TICK;
                    let scale = if e.kind == Mine {
                        if age > 0.4 {
                            return None;
                        }
                        Vec3::splat(2.6 * (1. - age / 0.4))
                    } else {
                        vec3(0.18, 0.65 + (time * 9.).sin() * 0.45, 0.18)
                    };
                    Some(placed(e.pos, cabin::lift(e.pos) + 0.6, scale, 0.))
                }),
        };
        if let Some(t) = transform {
            pose.set_if_neq(t);
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
