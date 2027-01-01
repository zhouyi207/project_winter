use super::station::Station;
use super::*;
use bevy::shape::BoundingVolume;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare).add_systems(
        PostUpdate,
        (harvest, reveal)
            .chain()
            .in_set(Present)
            .after(impact::Respond),
    );
}

fn prepare(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Cutaway {
        depleted: Vec::new(),
        scenery: materials.add(StandardMaterial {
            base_color: Color::srgba(0.52, 0.74, 0.89, 0.054),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        // Keep the rock's vertex colours and silhouette readable while mining.
        rock: materials.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., 0.38),
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
    commands.insert_resource(Stump {
        rubble: WorldAssetRoot(
            server.load(GltfAssetLabel::Scene(0).from_asset("fieldkit/rubble.glb")),
        ),
        cylinder: meshes.add(Cylinder::new(1., 1.).mesh().resolution(10)),
        bark: matte(&mut materials, Color::srgb_u8(92, 62, 45)),
        cut: matte(&mut materials, Color::srgb_u8(225, 169, 98)),
    });
}

// Fade only the obstructing instance, never its shared GLB material.
#[derive(Component)]
#[require(Visibility)]
pub(super) struct Cover {
    bounds: Aabb3d,
    crown: bool,
    faded: bool,
}
impl Cover {
    pub(super) fn new(center: Vec2, width: f32, depth: f32, height: f32) -> Self {
        let size = vec3(width + 0.34, height * 0.5, depth + 0.34);
        Self {
            bounds: Aabb3d::new(at(center, size.y), size),
            crown: false,
            faded: false,
        }
    }

    // Only the tall centre can hide the player. Padding the full spread of
    // the scree would also fade a rock being struck from the side.
    pub(super) fn outcrop(center: Vec2, height: f32) -> Self {
        Self::new(center, 1., 1., height)
    }

    pub(super) fn crown(center: Vec2, radius: f32, bottom: f32, top: f32) -> Self {
        let half = vec3(radius, (top - bottom) * 0.5, radius);
        Self {
            bounds: Aabb3d::new(at(center, bottom + half.y), half),
            crown: true,
            faded: false,
        }
    }

    fn obscures(&self, sight: &RayCast3d) -> bool {
        // Solid props have padded boxes that may contain the interaction
        // point. A crown starts above us and can lean over from either side.
        if !self.crown {
            let toward = self.bounds.center().xz() - sight.origin.xz();
            if toward.dot(sight.direction.xz()) <= 0. {
                return false;
            }
        }
        sight.aabb_intersection_at(&self.bounds).is_some()
    }
}

#[test]
fn overhanging_branches_clear_the_backswing_even_with_the_trunk_behind_the_player() {
    let tree = island::map().trees[0];
    let crown = Cover::crown(tree, 1.7, 2.7, 7.);
    let raised_hand = at(tree, 1.9) + vec3(1., 0., 0.18);
    let view = |offset| RayCast3d::new(raised_hand, Dir3::new(offset).unwrap(), 26.);
    assert!(crown.obscures(&view(vec3(0., 1., 1.))));
    assert!(!crown.obscures(&view(vec3(1., 1., 0.))));
}

#[test]
fn rock_stays_solid_beside_the_player_but_fades_in_front() {
    let p = island::map().rocks[0];
    let rock = Cover::outcrop(p, 2.);
    let player = at(p - vec2(1.68, 0.05), 0.4);
    let view = |d| RayCast3d::new(player, Dir3::new(d).unwrap(), 20.);
    assert!(!rock.obscures(&view(vec3(0., 0.8, 1.))));
    assert!(rock.obscures(&view(vec3(1., 0.8, 0.))));
}

#[test]
fn relay_only_fades_when_the_camera_swings_behind_it() {
    let tower = island::map().towers[0];
    let relay = Cover::new(tower + vec2(0.25, 0.), 1.48, 1.13, 5.8);
    let player = at(tower + vec2(1.32, 1.15), 0.4);
    let eye = |side| RayCast3d::new(player, Dir3::new(vec3(side, 0.6, side)).unwrap(), 6.);
    assert!(!relay.obscures(&eye(1.)));
    assert!(relay.obscures(&eye(-1.)));
}
#[derive(Component)]
pub(super) struct Opaque(Paint);
#[derive(Resource)]
pub(super) struct Cutaway {
    depleted: Vec<Target>,
    pub(super) scenery: Paint,
    pub(super) rock: Paint,
}

// Harvest leaves a real obstacle matching the original footprint. Keep the
// root and its loaded meshes so starting another round can restore it.
#[derive(Component)]
pub(super) struct Harvest {
    pub(super) target: Target,
    remains: Option<Entity>,
}

impl Harvest {
    pub(super) fn new(target: Target) -> Self {
        Self {
            target,
            remains: None,
        }
    }
}

#[derive(Resource)]
struct Stump {
    rubble: WorldAssetRoot,
    cylinder: Handle<Mesh>,
    bark: Paint,
    cut: Paint,
}

fn harvest(
    mut commands: Commands,
    game: Res<Game>,
    stump: Res<Stump>,
    mut cutaway: ResMut<Cutaway>,
    mut props: Query<(&mut Harvest, &Transform)>,
) {
    // A snapshot can skip several hits or reset the round. Compare the
    // actual exhausted targets, not the tick, collection size or Arc identity.
    if game.depleted().eq(cutaway.depleted.iter().copied()) {
        return;
    }
    cutaway.depleted.clear();
    cutaway.depleted.extend(game.depleted());
    for (mut prop, pose) in &mut props {
        if game.health(prop.target) > 0 {
            if let Some(id) = prop.remains {
                commands.entity(id).despawn();
                prop.remains = None;
            }
            continue;
        }
        if prop.remains.is_some() {
            continue;
        }
        let root = match prop.target {
            Target::Tree(index) => {
                let pos = island::map().trees[index];
                commands
                    .spawn((placed(pos, 0., Vec3::ONE, 0.), Visibility::Inherited))
                    .with_children(|pieces| {
                        for (radius, height, y, paint) in [
                            (0.40, 0.69, 0.155, &stump.bark),
                            (0.35, 0.016, 0.503, &stump.cut),
                            (0.22, 0.01, 0.511, &stump.bark),
                            (0.20, 0.01, 0.514, &stump.cut),
                        ] {
                            pieces.spawn(object(
                                &stump.cylinder,
                                paint,
                                Transform::from_xyz(0., y, 0.)
                                    .with_scale(vec3(radius, height, radius)),
                            ));
                        }
                    })
                    .id()
            }
            Target::Rock(_) => commands.spawn((stump.rubble.clone(), *pose)).id(),
            Target::Player(_) | Target::Animal(_) => unreachable!(),
        };
        prop.remains = Some(root);
    }
}

pub(super) fn remember(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    covers: Query<&Cover>,
    mut cutaway: ResMut<Cutaway>,
    names: Query<&Name, Without<Mesh3d>>,
    parts: Query<&MeshMaterial3d<StandardMaterial>>,
) {
    // Keep bark and roots opaque, including when the player faces the camera
    // across the tree. Only the separate upper branches can obscure the swing.
    let root = if covers.get(event.entity).unwrap().crown {
        children
            .iter_descendants(event.entity)
            .find(|&e| names.get(e).is_ok_and(|name| name.as_str() == "Crown"))
            .expect("Tree canopy node")
    } else {
        event.entity
    };
    for e in children.iter_descendants(root) {
        if let Ok(material) = parts.get(e) {
            commands.entity(e).insert(Opaque(material.0.clone()));
        }
    }
    commands.entity(event.entity).insert(NewCover);
    // Even a stationary camera must classify a newly loaded GLB.
    cutaway.set_changed();
}
#[derive(Component)]
pub(super) struct NewCover;

// Lobby distance culling depends on the moving eye. Outdoors only the
// player's sight ray matters. Inside, all non-station props are hidden.
#[derive(Clone, Copy, PartialEq)]
enum Sight {
    Lobby {
        eye: Vec2,
        limit: f32,
    },
    Outside {
        pos: Vec2,
        direction: Vec3,
        stairs: bool,
    },
    Inside,
}

fn reveal(
    frame: Res<Frame>,
    desk: Res<Desk>,
    ghost: Res<Cutaway>,
    falling: Res<impact::Falling>,
    children: Query<&Children>,
    camera: Single<(&Transform, &DistanceFog), With<camera::Lens>>,
    mut previous: Local<Option<Sight>>,
    mut covers: Query<(
        Entity,
        &mut Cover,
        Ref<NewCover>,
        Has<Station>,
        Option<&Harvest>,
        &mut Visibility,
    )>,
    mut parts: Query<(&Opaque, &mut MeshMaterial3d<StandardMaterial>)>,
    mut responsive: Query<(&impact::Coats, &mut MeshMaterial3d<impact::Bough>)>,
) {
    let pos = frame.pos[desk.me];
    let view = if frame.lobby == Some(true) {
        let (eye, fog) = camera.into_inner();
        let limit = match fog.falloff {
            FogFalloff::Linear { end, .. } => (end + 8.).powi(2),
            _ => f32::INFINITY,
        };
        Sight::Lobby {
            eye: eye.translation.xz(),
            limit,
        }
    } else if frame.room == Room::Outside {
        Sight::Outside {
            pos,
            direction: frame.sight,
            stairs: frame.stairs,
        }
    } else {
        Sight::Inside
    };
    if !ghost.is_changed() && !falling.is_changed() && *previous == Some(view) {
        return;
    }
    *previous = Some(view);
    let rays = if let Sight::Outside { pos, direction, .. } = view {
        let origin = at(pos, cabin::lift(pos));
        let length = direction.length();
        let direction = Dir3::new(direction).unwrap();
        Some((
            RayCast3d::new(origin + Vec3::Y * 0.4, direction, length),
            RayCast3d::new(origin + Vec3::Y * 1.9, direction, length),
        ))
    } else {
        None
    };
    for (e, mut cover, ready, station, prop, mut visible) in &mut covers {
        if frame.room != Room::Outside && !station
            || prop.is_some_and(|p| p.remains.is_some() && !falling.0.contains(&Some(p.target)))
        {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        if let Sight::Lobby { eye, limit } = view
            && cover.bounds.center().xz().distance_squared(eye) > limit
        {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let fade = rays.as_ref().is_some_and(|(sight, overhead)| {
            !(station && frame.stairs) && cover.obscures(if cover.crown { overhead } else { sight })
        });
        // Newly loaded meshes already have their opaque material.
        if fade == cover.faded && !(fade && ready.is_added()) {
            continue;
        }
        cover.faded = fade;
        for part in children.iter_descendants(e) {
            if prop.is_some() {
                if let Ok((coats, mut material)) = responsive.get_mut(part) {
                    material.0 = coats.0[usize::from(fade)].clone();
                }
            } else if let Ok((opaque, mut material)) = parts.get_mut(part) {
                material.0 = if fade {
                    ghost.scenery.clone()
                } else {
                    opaque.0.clone()
                };
            }
        }
    }
}
