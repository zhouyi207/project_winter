use super::*;
use bevy::{
    camera::primitives::Aabb, render::render_resource::AsBindGroup, shader::ShaderRef,
    transform::helper::TransformHelper,
};
use winter_sim::{
    arsenal, evac, explore, fronts, quest, scout,
    workshop::{self as shop, Kind},
};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Fieldwork>::default())
        .add_systems(Startup, prepare)
        .add_systems(
            PostUpdate,
            present.after(actors::follow_hands).in_set(Present),
        );
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Fieldwork {
    #[uniform(0)]
    pulse: Vec4,
    #[uniform(0)]
    feet: Vec2,
}

impl Material for Fieldwork {
    fn vertex_shader() -> ShaderRef {
        "shaders/fieldwork.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Clone, Copy)]
enum Stroke {
    Ratchet,
    Electric,
    Breath,
    Settle,
}

#[derive(Component)]
enum Source {
    Hand(usize),
    Footing {
        slot: usize,
        id: u16,
        impact: Option<(u64, usize)>,
    },
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Fieldwork>>,
) {
    // Three flecks per foot of a structure. The same cards fan out from
    // a single point on the mittens for a stroke or a compression.
    const N: usize = 12;
    let mut rng = Scatter(2411);
    let mut corners = Vec::<[f32; 2]>::with_capacity(N * 4);
    let mut seeds = Vec::with_capacity(N * 4);
    let mut indices = Vec::with_capacity(N * 6);
    for n in 0..N {
        let seed = [
            n as f32 / (N - 1) as f32,
            rng.range(0., 1.),
            rng.range(0., 1.),
            rng.range(0., 1.),
        ];
        let i = n as u32 * 4;
        seeds.extend([seed; 4]);
        corners.extend([[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]);
        indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    let mesh = meshes.add(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0_f32; 3]; N * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, seeds)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
        .with_inserted_indices(Indices::U32(indices)),
    );
    let mut spawn = |source, bounds| {
        commands.spawn((
            source,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(Fieldwork {
                pulse: Vec4::ZERO,
                feet: Vec2::ZERO,
            })),
            bounds,
            Visibility::Hidden,
            NotShadowCaster,
            Pickable::IGNORE,
            shared_layers(),
        ));
    };
    for i in 0..SEATS {
        spawn(
            Source::Hand(i),
            Aabb::from_min_max(vec3(-0.8, -0.7, -0.8), vec3(0.8, 1.2, 0.8)),
        );
    }
    for slot in 0..shop::LIMIT {
        spawn(
            Source::Footing {
                slot,
                id: 0,
                impact: None,
            },
            Aabb::from_min_max(vec3(-2., -0.4, -2.7), vec3(2., 0.9, 2.7)),
        );
    }
}

// Match the two downward ratchet strokes, the lever's detent, and the
// kneeling interval in art/motion.py. Nothing runs on a looping wall clock.
fn stroke(action: Action, progress: f32) -> Option<(Stroke, f32)> {
    use Stroke::*;
    let (kind, cycles, start, span) = match action {
        Action::Install(_) | Action::Cut(_) => (Electric, 2., 0.61, 0.37),
        Action::Deliver(_, Supply::Fuel) => return None,
        Action::Deliver(site, _) | Action::Tamper(site) | Action::Patch(site) => {
            let kind = if matches!(site, Site::Radio | Site::Generator | Site::Plane) {
                Electric
            } else {
                Ratchet
            };
            (kind, 2., 0.61, 0.37)
        }
        Action::Quest(quest::Task::Panel(_)) => (Electric, 4., 0.61, 0.37),
        Action::Quest(quest::Task::Fit) => (Ratchet, 1., 0.71, 0.24),
        Action::Quest(quest::Task::Light) => (Ratchet, 1., 0.48, 0.25),
        Action::Explore(explore::Task::Lever(_)) | Action::Fronts(fronts::Task::Seal) => {
            (Ratchet, 1., 0.5, 0.24)
        }
        Action::Explore(explore::Task::Override(_)) => (Ratchet, 3., 0.5, 0.24),
        Action::Rescue(_) | Action::Fronts(fronts::Task::Rewarm) => (Breath, 1., 0.23, 0.68),
        _ => return None,
    };
    let age = ((progress * cycles).fract() - start) / span;
    (0.0..1.).contains(&age).then_some((kind, age))
}

// The actor visibility test covers occlusion. Additionally keep the point of
// contact itself inside short visual range, including the far end of a reach.
fn in_reach(g: &Game, viewer: usize, pos: Vec2, day: f32) -> bool {
    let eye = g.players[viewer].pos;
    let d = eye.distance_squared(pos);
    d <= scout::DARK_SIGHT.powi(2)
        || d <= 4.75 * 4.75
            && !arsenal::smoke(g, eye)
            && !arsenal::smoke(g, pos)
            && (d <= (scout::DARK_SIGHT + 8. * day).powi(2) || scout::illuminated(g, pos))
}

fn contact(
    g: &Game,
    frame: &Frame,
    viewer: usize,
    i: usize,
    hand: Entity,
    world: &TransformHelper,
) -> Option<(Stroke, f32, Transform)> {
    let p = &g.players[i];
    let action = p.action?;
    let progress = (p.progress - frame.lag / action.seconds()).max(0.);
    let (kind, age) = stroke(action, progress)?;
    if !g.active(i) || frame.rooms[i] != frame.room || !g.visible_to(viewer, i) {
        return None;
    }
    let point = match action {
        Action::Rescue(j) => {
            if g.players[j].rescue <= 0. || frame.rooms[j] != frame.room || !g.visible_to(viewer, j)
            {
                return None;
            }
            let patient = frame.pos[j];
            at(patient, cabin::lift(patient) + 0.41)
        }
        Action::Fronts(fronts::Task::Rewarm) => {
            if fronts::current(g) != Some(fronts::Event::Rescue(fronts::RescueStage::Cold)) {
                return None;
            }
            // The guide's small heater sits between the gloves, forward of the sled.
            on_snow(g.fronts.origin + Vec2::Y * 0.31, 0., Vec3::ONE, 0.)
                .transform_point(vec3(-0.06, 0.47, 0.43))
        }
        _ => {
            let palm = world
                .compute_global_transform(hand)
                .ok()?
                .transform_point(actors::RIGHT_PALM);
            let toward = (action.position(g) - frame.pos[i]).normalize_or_zero();
            palm + vec3(toward.x, 0., toward.y) * 0.09
        }
    };
    (Room::at(point.xz()) == frame.room).then_some((kind, age, Transform::from_translation(point)))
}

fn feet(kind: Kind) -> Vec2 {
    match kind {
        Kind::Tent => vec2(1.23, 1.18),
        Kind::Windbreak | Kind::Barricade => vec2(1.15, 0.08),
        Kind::Bridge => vec2(0.71, 1.92),
        Kind::Chest => vec2(0.54, 0.36),
        Kind::TorchStand => Vec2::splat(0.21),
        Kind::Sign => Vec2::splat(0.06),
    }
}

// Buildings carry no owner. Recover the stance used by workshop::placement
// at the instant the new id arrives, allowing two guest ticks of movement.
fn operator(g: &Game, site: shop::SitePlan) -> Option<usize> {
    let reach = if site.kind == Kind::Bridge { 2.1 } else { 1.65 };
    let stance = site.pos - Vec2::from_angle(-site.yaw()).perp() * reach;
    let distance = |i: usize| g.players[i].pos.distance_squared(stance);
    (0..SEATS)
        .filter(|&i| g.active(i) && distance(i) < 0.75 * 0.75)
        .min_by_key(|&i| distance(i).to_bits())
}

fn present(
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    grips: Query<(Entity, &drops::Grip)>,
    mut sets: ParamSet<(
        TransformHelper,
        Query<(
            &mut Source,
            &MeshMaterial3d<Fieldwork>,
            &mut Transform,
            &mut Visibility,
        )>,
    )>,
    mut materials: ResMut<Assets<Fieldwork>>,
) {
    let tick = game.elapsed_ticks();
    let playing = game.phase == Phase::Playing;
    if desk.frozen() && frame.since == Some(tick) {
        return;
    }
    let viewer = evac::watch(&game, desk.me);
    let outside = frame.room == Room::Outside;
    let watching = playing
        && !game.aboard(viewer)
        && (frame.room != Room::Hut(island::BUNKER) || game.explore.open);
    let day = if outside { fronts::light(&game) } else { 1. };
    let wind = if outside { frame.storm } else { 0. };
    let mut hands = [None; SEATS];
    if watching {
        let world = sets.p0();
        for (hand, grip) in &grips {
            hands[grip.seat] = contact(&game, &frame, viewer, grip.seat, hand, &world);
        }
    }
    for (mut source, material, mut pose, mut visibility) in &mut sets.p1() {
        let mut spread = Vec2::ZERO;
        let pulse = match &mut *source {
            Source::Hand(i) => hands[*i].filter(|(_, _, hand)| {
                !outside || in_reach(&game, viewer, hand.translation.xz(), day)
            }),
            Source::Footing { slot, id, impact } => {
                let building = game.workshop.buildings[*slot].as_ref();
                let next = building.map_or(0, |b| b.id);
                if frame.since.is_none() || !watching || !outside {
                    *impact = None;
                } else if *id != next {
                    *impact = building
                        .and_then(|b| operator(&game, b.site))
                        .map(|i| (tick, i));
                }
                *id = next;
                (*impact).and_then(|(start, i)| {
                    let site = building?.site;
                    let age = ((tick - start) as f32 * TICK - frame.lag).max(0.) / 0.52;
                    if age >= 1.
                        || !game.visible_to(viewer, i)
                        || !in_reach(&game, viewer, site.pos, day)
                    {
                        *impact = None;
                        return None;
                    }
                    spread = feet(site.kind);
                    Some((
                        Stroke::Settle,
                        age,
                        on_snow(site.pos, 0.1, Vec3::ONE, site.yaw()),
                    ))
                })
            }
        };
        if let Some((kind, age, transform)) = pulse {
            let mut paint = materials.get_mut(&material.0).unwrap();
            paint.pulse = vec4(age, kind as u8 as f32, day, wind);
            paint.feet = spread;
            pose.set_if_neq(transform);
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
