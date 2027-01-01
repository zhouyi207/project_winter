use super::*;
use bevy::{camera::primitives::Aabb, render::render_resource::AsBindGroup, shader::ShaderRef};
use winter_sim::{arsenal, evac, explore::Task, fronts, scout};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Latches>::default())
        .add_systems(PostStartup, fit)
        .add_systems(PostUpdate, rummage.in_set(Present));
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Latches {
    #[uniform(0)]
    pull: Vec4,
}

impl Material for Latches {
    fn vertex_shader() -> ShaderRef {
        "shaders/latches.wesl".into()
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

// Four strips just outside the compression gasket. The actual metal clasps,
// hinge pins and corner shoes occlude the light. Frost rides the lid instead.
fn gasket() -> Mesh {
    const UV: [[f32; 2]; 4] = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]];
    const FLAKES: usize = 16;
    let mut positions = Vec::with_capacity(4 * (4 + FLAKES));
    let mut seeds = Vec::with_capacity(positions.capacity());
    let mut corners = Vec::with_capacity(positions.capacity());
    let mut indices = Vec::with_capacity(6 * (4 + FLAKES));
    let mut quad = |points: [Vec3; 4], seed: [f32; 4]| {
        let n = positions.len() as u16;
        positions.extend(points.map(|p| p.to_array()));
        seeds.extend([seed; 4]);
        corners.extend(UV);
        indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    };
    for side in [-1., 1.] {
        for (normal, depth, width) in [(Vec3::Z, 0.387, 0.511), (Vec3::X, 0.633, 0.255)] {
            let face = normal * side;
            let center = face * depth + Vec3::Y * 0.512;
            let along = Vec3::Y.cross(face) * width;
            quad(
                UV.map(|[x, y]| center + along * x + Vec3::Y * (0.123 * y)),
                [0.; 4],
            );
        }
    }
    let mut rng = Scatter(4237);
    for n in 0..FLAKES {
        let x = rng.range(0.16, 0.56) * if n % 2 == 0 { -1. } else { 1. };
        let z = rng.range(-0.33, 0.37);
        quad(
            [vec3(x, 0.704, z); 4],
            [rng.range(0., 1.), rng.range(0., 1.), rng.range(0., 1.), 1.],
        );
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, seeds)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U16(indices))
}

#[derive(Component)]
struct Hinge(Transform);

// Left/right bias, compression, age of the catch releasing, impulse.
const REST: Vec4 = vec4(0., 0., 1., 0.);

fn fit(
    mut commands: Commands,
    caches: Query<(Entity, &Transform), With<Cache>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Latches>>,
) {
    let mesh = meshes.add(gasket());
    for (entity, &pose) in &caches {
        commands.spawn((
            ChildOf(entity),
            Hinge(pose),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(materials.add(Latches { pull: REST })),
            Aabb::from_min_max(vec3(-1.3, -0.3, -1.), vec3(1.3, 1.4, 1.)),
            Visibility::Hidden,
            NotShadowCaster,
            Pickable::IGNORE,
        ));
    }
}

#[derive(Clone, Copy)]
struct Visit {
    index: usize,
    searching: bool,
    stock: Option<usize>,
    carried: u32,
}

#[derive(Default)]
struct Watch {
    viewer: Option<usize>,
    tick: u64,
    visits: [Option<Visit>; SEATS],
}

#[derive(Default, Clone, Copy)]
struct Tug {
    progress: f32,
    opening: bool,
    release: f32,
}

// Stay within discovery range even in daylight. Seeing the worker alone
// isn't permission to light up an unseen box on the far side of the fog.
fn close(game: &Game, viewer: usize, index: usize) -> bool {
    let pos = island::map().boxes[index];
    let eye = game.players[viewer].pos;
    let d = eye.distance_squared(pos);
    d <= scout::DARK_SIGHT.powi(2)
        || (d <= 4.5 * 4.5
            && game.scout.found_box(viewer, index)
            && !arsenal::smoke(game, eye)
            && !arsenal::smoke(game, pos)
            && (d <= (scout::DARK_SIGHT + 2. * fronts::light(game)).powi(2)
                || scout::illuminated(game, pos)))
}

impl Watch {
    fn sample(
        &mut self,
        game: &Game,
        frame: &Frame,
        viewer: usize,
        tugs: &mut [Tug; BOX_COUNT],
    ) -> bool {
        let tick = game.elapsed_ticks();
        let cut = self.viewer != Some(viewer) || tick.checked_sub(self.tick).is_none_or(|n| n > 8);
        if cut {
            self.visits.fill(None);
        }
        for (i, previous) in self.visits.iter_mut().enumerate() {
            let p = &game.players[i];
            if cut || self.tick != tick {
                let old = previous.take();
                let Some(index) = game.near_box(i) else {
                    continue;
                };
                if !game.active(i)
                    || frame.rooms[i] != Room::Outside
                    || !close(game, viewer, index)
                    || !game.visible_to(viewer, i)
                {
                    continue;
                }
                // Only an open supply box has a stock view. Commands from the
                // container panel also withdraw items without a held action.
                let stock = game
                    .contents(i, None)
                    .filter(|c| c.pos == island::map().boxes[index])
                    .map(|c| c.items.iter().flatten().count());
                let carried = p.pack.iter().flatten().map(|s| u32::from(s.count)).sum();
                if let Some(old) = old.filter(|v| v.index == index) {
                    let tug = &mut tugs[index];
                    if old.searching && old.stock.is_none() && stock.is_some() {
                        tug.release = 1.;
                    } else if let (Some(before), Some(after)) = (old.stock, stock)
                        && after < before
                        && carried > old.carried
                    {
                        tug.release = tug.release.max(0.54);
                    }
                }
                *previous = Some(Visit {
                    index,
                    searching: p.action == Some(Action::Loot(index)),
                    stock,
                    carried,
                });
            }
            let Some(visit) = previous else { continue };
            let Some(action) = p.action else { continue };
            // Task::Take references indoor furniture, never these indices.
            let opening = match action {
                Action::Loot(b) if b == visit.index && visit.stock.is_none() => true,
                Action::Explore(Task::Supply(b, _)) if b as usize == visit.index => false,
                _ => continue,
            };
            let tug = &mut tugs[visit.index];
            let progress = p.progress - frame.lag / action.seconds();
            if progress > tug.progress {
                tug.progress = progress;
                tug.opening = opening;
            }
        }
        self.viewer = Some(viewer);
        self.tick = tick;
        cut
    }
}

fn rummage(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    time: Res<Time>,
    mut watch: Local<Watch>,
    mut caches: Query<(&Cache, &mut Transform)>,
    mut hinges: Query<(&ChildOf, &Hinge, &MeshMaterial3d<Latches>, &mut Visibility)>,
    mut materials: ResMut<Assets<Latches>>,
) {
    let viewer = evac::watch(&game, desk.me);
    let mut tugs = [Tug::default(); BOX_COUNT];
    let cut = if game.phase == Phase::Playing && frame.room == Room::Outside && game.active(viewer)
    {
        if desk.frozen() {
            return;
        }
        watch.sample(&game, &frame, viewer, &mut tugs)
    } else {
        watch.viewer = None;
        true
    };
    let dt = time.delta_secs();
    for (parent, hinge, material, mut visibility) in &mut hinges {
        let (cache, mut pose) = caches.get_mut(parent.parent()).unwrap();
        let b = cache.index;
        // A buried lid is still a landmark while the cache replenishes.
        let refill = game.loot[b].refill(&game);
        let mut target = hinge.0;
        target.translation.y = cache.ground - 0.60 * (refill * 2.).min(1.);
        let tug = tugs[b];
        let moving = *visibility != Visibility::Hidden && !cut;
        if (!moving && tug.progress == 0. && tug.release == 0.)
            || refill > 0.
            || !close(&game, viewer, b)
        {
            visibility.set_if_neq(Visibility::Hidden);
            pose.set_if_neq(target);
            continue;
        }
        let mut pull = if moving {
            materials.get(&material.0).unwrap().pull
        } else {
            REST
        };
        if tug.progress > 0. {
            let t = tug.progress;
            let phase = TAU * t * if tug.opening { 1. } else { 0.5 };
            pull.x = -phase.sin();
            pull.y = (0.35 + 0.65 * pull.x * pull.x)
                * (7. * t).min(1.)
                * if tug.opening { 1. } else { 0.68 };
        } else {
            pull.y = (pull.y - dt * 6.).max(0.);
        }
        if tug.release > 0. {
            pull.z = 0.;
            pull.w = tug.release;
        } else {
            pull.z = (pull.z + dt / 0.42).min(1.);
        }
        if pull.y > 0. || pull.z < 1. {
            // Rock about the back skid, never the scene origin or last pose.
            let kick = pull.w * (1. - pull.z).powi(2) * (TAU * pull.z).sin();
            let twist = pull.x * pull.y;
            let rotation = Quat::from_rotation_x(-0.092 * pull.y - 0.18 * kick)
                * Quat::from_rotation_z(0.046 * twist);
            let pivot = Vec3::NEG_Z * 0.38;
            target.translation +=
                target.rotation * (pivot - rotation * pivot + Vec3::X * (0.022 * twist));
            target.rotation *= rotation;
            materials.get_mut(&material.0).unwrap().pull = pull;
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
        pose.set_if_neq(target);
    }
}
