//! Check a collection at game distance with actual metre scales and shared lighting.

use super::{Catalog, Exhibit, ready};
use bevy::{light::NotShadowCaster, prelude::*};

// Asset ID, x, z, yaw in degrees, scale. The backdrop uses the distant meshes.
const LAYOUT: &[(&str, f32, f32, f32, f32)] = &[
    ("station", -4.5, -3.7, 19., 1.),
    ("crawler", 5.45, 0.25, -33., 1.),
    ("relay", 1.3, -5.6, -36., 1.),
    ("ranger", -1.65, 3.35, 42., 1.),
    ("guide", 1.23, 4.1, -60., 1.),
    ("cache", -4.05, 3.5, 24., 1.),
    ("radio", -3.76, 3.42, 30., 1.),
    ("cache", 7.2, 3.95, -25., 1.),
    ("cache", 8.2, 2.75, -19., 1.),
    ("granite", -7.1, 4.15, 35., 1.14),
    ("sandstone", 2.5, 8.5, -60., 1.2),
    ("basalt", -0.4, -7., 70., 0.79),
    ("slate", 5.85, -4.6, -18., 1.12),
    ("quartz", 8.87, 5.2, 14., 0.92),
    ("spruce", -9.4, -2.55, -47., 1.1),
    ("birch", -8.9, 0.85, 13., 0.88),
    ("pine", -9.85, 6.2, 6., 1.07),
    ("snag", -6.05, 9.45, 31., 0.94),
    ("birch", -3.98, 9.43, 72., 0.82),
    ("pine", 9.65, 0.58, 84., 1.05),
    ("spruce", 8.08, -3.7, 72., 0.91),
    ("birch", 4.7, -6.03, 33., 0.88),
    ("spruce", 9.22, 8.62, 30., 1.08),
    ("snag", 6.35, 9.2, 89., 0.92),
];

pub(super) fn available(catalog: &Catalog) -> bool {
    LAYOUT
        .iter()
        .all(|(id, ..)| catalog.0.iter().any(|item| item.id == *id))
}

pub(super) fn populate(
    commands: &mut Commands,
    root: Entity,
    catalog: &Catalog,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let index = |id: &str| catalog.0.iter().position(|item| item.id == id).unwrap();
    let cache_top = catalog.0[index("cache")].lods[0].bounds[1][1];
    let mut place =
        |id, lod: usize, x, z, angle: f32, scale| {
            let i = index(id);
            let model = &catalog.0[i].lods[lod];
            let y = if id == "radio" { cache_top } else { 0. };
            let transform = Transform::from_xyz(x, y - model.bounds[0][1] * scale, z)
                .with_rotation(Quat::from_rotation_y(angle.to_radians()))
                .with_scale(Vec3::splat(scale));
            commands
                .spawn((
                    ChildOf(root),
                    Exhibit {
                        key: (i, lod),
                        ready: false,
                    },
                    WorldAssetRoot(assets.load(
                        GltfAssetLabel::Scene(0).from_asset(format!("fieldkit/{}", model.file)),
                    )),
                    transform,
                ))
                .observe(ready);
        };
    for &(id, x, z, angle, scale) in LAYOUT {
        place(id, 0, x, z, angle, scale);
    }
    for i in 0..22 {
        let t = i as f32;
        place(
            ["spruce", "birch", "pine", "spruce", "snag"][i % 5],
            1,
            -13. + 2.56 * (t % 11.) + (t * 4.5).sin(),
            -9.6 - 3.2 * (t / 11.).floor() + t.cos(),
            t * 83.,
            1.02 + 0.26 * (t * 4.).sin(),
        );
    }

    // Wind drifts and compressed snow distinguish the two sets of tracks at this scale.
    let drift = meshes.add(Sphere::new(1.).mesh().ico(2).unwrap());
    let snow = materials.add(Color::srgb_u8(221, 235, 249));
    let print = meshes.add(Cuboid::new(1., 1., 1.));
    let trail = materials.add(Color::srgb_u8(143, 168, 193));
    for i in 0..44 {
        let a = i as f32 * 2.4;
        commands.spawn((
            ChildOf(root),
            Mesh3d(drift.clone()),
            MeshMaterial3d(snow.clone()),
            Transform::from_xyz(10. * a.cos(), -0.15, 8.5 * a.sin()).with_scale(Vec3::new(
                1.55 + a.sin() * 0.7,
                0.52 + a.cos() * 0.19,
                1.65,
            )),
        ));
    }
    for i in 0..25 {
        let t = i as f32;
        let turn = Quat::from_rotation_y(-33_f32.to_radians());
        for x in [-1.13, 1.13] {
            let p = Vec3::new(5.45, 0., 0.25) + turn * Vec3::new(x, 0., 2.25 + t * 0.32);
            commands.spawn((
                ChildOf(root),
                Mesh3d(print.clone()),
                MeshMaterial3d(trail.clone()),
                Transform::from_translation(p)
                    .with_rotation(turn)
                    .with_scale(Vec3::new(0.52, 0.01, 0.105)),
                NotShadowCaster,
            ));
        }
        let (x, z) = if i < 9 {
            (-3.32 + t * 0.18, t * 0.35)
        } else {
            (-1.53 - (t - 9.) * 0.1, 3.87 + (t - 9.) * 0.37)
        };
        commands.spawn((
            ChildOf(root),
            Mesh3d(drift.clone()),
            MeshMaterial3d(trail.clone()),
            Transform::from_xyz(x + if i % 2 == 0 { 0.12 } else { -0.12 }, 0., z)
                .with_rotation(Quat::from_rotation_y(if i < 9 { 0.48 } else { -0.25 }))
                .with_scale(Vec3::new(0.084, 0.014, 0.137)),
            NotShadowCaster,
        ));
    }
}
