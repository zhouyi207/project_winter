mod sampling;
mod sight;

use super::*;
use crate::view::View;
use bevy::{
    camera::{CameraUpdateSystems, ScalingMode},
    color::Mix,
    light::CascadeShadowConfigBuilder,
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Frame>()
        .init_resource::<super::evac::Fleet>()
        .init_resource::<View>()
        .add_plugins(sight::plugin)
        .add_systems(Startup, lighting)
        .add_systems(
            PostUpdate,
            (
                photograph.before(CameraUpdateSystems),
                illuminate.after(photograph).before(Present),
            ),
        )
        .configure_sets(
            PostUpdate,
            Present
                .after(photograph)
                .before(TransformSystems::Propagate),
        );
}

fn lighting(mut commands: Commands) {
    commands.insert_resource(ClearColor(Color::srgb_u8(166, 200, 221)));
    commands.spawn((
        Lens,
        Camera3d::default(),
        RenderLayers::default(),
        Projection::Orthographic(OrthographicProjection::default_3d()),
        DistanceFog::default(),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb_u8(177, 210, 254),
        brightness: 1150.,
        ..default()
    });
    commands.spawn((
        Sun,
        shared_layers(),
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 51.,
            ..default()
        }
        .build(),
        Transform::from_xyz(-6.1, 7., 4.4).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Fill,
        shared_layers(),
        DirectionalLight {
            color: Color::srgb_u8(160, 206, 255),
            illuminance: 2600.,
            ..default()
        },
        Transform::from_xyz(4., 2.65, -5.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Pools of amber from the lamp, the window and the hearth spilling onto the snow.
    for (position, intensity, range) in [
        (at(BASE, 2.82) + vec3(0.33, 0., 3.48), 23_000., 3.6),
        (at(BASE, 2.06) + vec3(-2.27, 0., 3.42), 11_000., 3.3),
        (at(cabin::STOVE + vec2(0.83, 0.79), 1.69), 36_000., 4.1),
        (at(BASE + vec2(-1.44, -2.63), 2.12), 13_000., 3.6),
        (at(BASE + vec2(1.4, 0.2), 3.32), 21_000., 5.8),
    ] {
        commands.spawn((
            Room::at(position.xz()).building_layers(),
            PointLight {
                color: Color::srgb_u8(255, 152, 54),
                intensity,
                range,
                radius: 0.38,
                ..default()
            },
            Transform::from_translation(position),
        ));
    }
}

#[derive(Component)]
struct Sun;
#[derive(Component)]
struct Fill;
#[derive(Component)]
pub(super) struct Lens;

const STAGE: Vec2 = vec2(26.88, 16.8);

pub(crate) fn outdoor_projection() -> OrthographicProjection {
    OrthographicProjection {
        scaling_mode: ScalingMode::Fixed {
            width: STAGE.x,
            height: STAGE.y,
        },
        ..OrthographicProjection::default_3d()
    }
}

fn photograph(
    game: Res<Game>,
    desk: Res<Desk>,
    view: Res<View>,
    time: Res<Time>,
    mut frame: ResMut<Frame>,
    mut fleet: ResMut<super::evac::Fleet>,
    mut previous_viewer: Local<Option<usize>>,
    fixed: Res<Time<Fixed>>,
    mut sampling: Local<sampling::Positions>,
    camera: Single<
        (
            &mut Transform,
            &mut Projection,
            &mut Camera,
            &mut RenderLayers,
        ),
        With<Lens>,
    >,
) {
    let (mut camera, mut projection, mut lens, mut layers) = camera.into_inner();
    let lobby = game.phase == Phase::Lobby;
    let cut = frame.lobby != Some(lobby);
    let dt = time.delta_secs();
    frame.seconds += dt;
    let t = frame.seconds;
    let overcast = if lobby {
        0.
    } else {
        match game.weather() {
            Weather::Clear => 0.,
            Weather::Snow => weather::SNOW,
            Weather::Blizzard => 1.,
        }
    };
    let previous = frame.storm;
    let storm = if cut || (previous - overcast).abs() < 0.002 {
        overcast
    } else {
        previous + (overcast - previous) * (1. - (-1.6 * dt).exp())
    };
    frame.storm = storm;
    frame.breeze += dt * (1.1 + 10. * storm + (0.3 + storm) * (t * 1.8).sin());
    let blend = 1. - (-21. * dt).exp();
    sampling.update(&mut frame, &game, &desk, cut, dt, fixed.overstep_fraction());
    if lobby {
        frame.pos[0] = vec2(-0.62, 1.6);
    }
    let viewer = winter_sim::evac::watch(&game, desk.me);
    let changed_viewer = previous_viewer.replace(viewer) != Some(viewer);
    fleet.sample(&game, t, blend);
    let ride = game
        .evac
        .passenger(viewer)
        .and_then(|route| fleet.position(route))
        .map(|p| p + Vec3::Y * 1.55);
    let target = ride.map_or(frame.pos[viewer], |p| p.xz());
    let room = if ride.is_some() {
        Room::Outside
    } else {
        frame.rooms[viewer]
    };
    let close = room != Room::Outside;
    let switched = cut || frame.room != room;
    if switched || changed_viewer {
        frame.since = None;
    }
    frame.room = room;
    frame.stairs = !lobby && cabin::on_steps(target);
    frame.focus = if lobby {
        frame.pos[0]
    } else if switched
        || changed_viewer
        || ride.is_some()
        || frame.focus.distance_squared(target) > 9.
    {
        target
    } else {
        frame.focus.lerp(target, 1. - (-9. * dt).exp())
    };

    frame.lobby = Some(lobby);
    let pose = if lobby {
        let yaw = -0.38 + 0.045 * (0.24 * t).sin();
        let rotation = Quat::from_euler(EulerRot::YXZ, yaw, -0.12, 0.);
        let offset = vec3(-0.86, 0., 5.27);
        Transform::from_translation(at(frame.focus, 0.98) + rotation * offset)
            .with_rotation(rotation)
    } else if let Some(position) = ride {
        view.follow(position, room)
    } else {
        view.follow(
            at(
                frame.focus,
                (cabin::lift(frame.focus) + if close { 1.1 } else { 0.63 })
                    .lerp(cabin::MATTRESS + 0.35, frame.bunk[viewer]),
            ),
            room,
        )
    };
    camera.set_if_neq(pose);
    frame.sight = if lobby {
        camera.translation - at(frame.focus, 0.4)
    } else if close {
        camera.translation - at(target, cabin::lift(target) + 0.4)
    } else {
        camera.rotation * Vec3::Z * 26.
    };
    if switched {
        *layers = RenderLayers::layer(room.layer());
        lens.clear_color = if close {
            ClearColorConfig::Custom(Color::srgb_u8(12, 22, 31))
        } else {
            ClearColorConfig::Default
        };
        *projection = if lobby || close {
            Projection::Perspective(PerspectiveProjection {
                fov: if lobby { 0.575 } else { 0.91 },
                near: 0.1,
                far: 82.,
                ..default()
            })
        } else {
            Projection::Orthographic(outdoor_projection())
        };
    }
}

// Only the local lens sees these lights. Keep the portrait lighting independent
// of the clock and lift the indirect light inside the cutaway rooms.
#[derive(Clone, Copy, PartialEq)]
struct Sky {
    lobby: bool,
    inside: bool,
    minute: f32,
    day: f32,
    cloud: f32,
}

fn illuminate(
    frame: Res<Frame>,
    game: Res<Game>,
    time: Res<Time>,
    mut last: Local<Option<Sky>>,
    mut fog: Single<&mut DistanceFog, With<Lens>>,
    sun: Single<(&mut DirectionalLight, &mut Transform), (With<Sun>, Without<Fill>)>,
    mut fill: Single<&mut DirectionalLight, With<Fill>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
) {
    let lobby = frame.lobby == Some(true);
    let inside = frame.room != Room::Outside;
    let mut minute = if lobby { 0. } else { f32::from(game.minute()) };
    // Interpolate the azimuth between minute ticks and network snapshots,
    // crossing midnight in the same direction as the rest of the day.
    if !lobby
        && let Some(prev) = *last
        && !prev.lobby
    {
        let delta = (minute - prev.minute + 720.).rem_euclid(1440.) - 720.;
        if (0.002..8.).contains(&delta.abs()) {
            minute = (minute - delta * (-7. * time.delta_secs()).exp()).rem_euclid(1440.);
        }
    }
    let day = if lobby {
        1.
    } else {
        winter_sim::fronts::light(&game)
    };
    let cloud = if lobby || inside {
        frame.storm
    } else {
        frame.storm.max(winter_sim::fronts::fog(&game))
    };
    let sky = Sky {
        lobby,
        inside,
        minute,
        day,
        cloud,
    };
    if *last == Some(sky) {
        return;
    }
    let previous = last.replace(sky);

    let (mut sun, mut pose) = sun.into_inner();
    let rgb = Color::srgb_u8;
    let blue = rgb(166, 200, 221);
    if lobby {
        pose.set_if_neq(Transform::from_xyz(-6.1, 7., 4.4).looking_at(Vec3::ZERO, Vec3::Y));
        sun.illuminance = 8100.;
        sun.color = rgb(255, 216, 168);
        fill.illuminance = 2600.;
        fill.color = rgb(160, 206, 255);
        ambient.brightness = 1010.;
        ambient.color = rgb(177, 210, 254);
        clear.0 = blue;
        fog.color = rgb(139, 173, 205);
        fog.falloff = FogFalloff::Linear {
            start: 5.6,
            end: 20.,
        };
        return;
    }

    // East at dawn, high over the south at noon. The same shadow map
    // follows the cooler northern moon through the other half of the arc.
    let (east, north) = (minute * (TAU / 1440.)).sin_cos();
    let height = 0.34 + north * north * (0.43 + 0.67 * day);
    pose.set_if_neq(Transform::from_xyz(east, height, -north).looking_at(Vec3::ZERO, Vec3::Y));
    if let Some(prev) = previous
        && (Sky { minute, ..prev }) == sky
    {
        return;
    }
    let dusk = 4. * day * (1. - day);
    let tint = |night: Color, sunset: Color, noon: Color| night.mix(&noon, day).mix(&sunset, dusk);
    let key = tint(rgb(138, 176, 255), rgb(255, 157, 91), rgb(255, 239, 218));
    let rim = tint(rgb(95, 139, 226), rgb(167, 156, 218), rgb(160, 206, 255));
    let bounce = tint(rgb(113, 154, 230), rgb(204, 177, 205), rgb(177, 210, 254));
    let haze = tint(rgb(17, 33, 62), rgb(223, 154, 132), blue);
    let sky_color = haze.mix(&rgb(55, 78, 110).mix(&rgb(184, 202, 213), day), cloud);
    // Moonlight gives the snow a silhouette, not a second pool of daylight.
    let moon = if inside { 960_f32 } else { 210. };
    let direct = moon.lerp(8400., day) * (1. - 0.85 * cloud);
    let reflected = 112_f32.lerp(2600., day);
    let diffuse = 124_f32.lerp(1150., day) * (1. + 0.3 * cloud);
    let key = key.mix(&rgb(171, 202, 239), cloud * 0.65);
    let bounce = if inside {
        bounce.mix(&rgb(255, 214, 169), 0.36)
    } else {
        bounce
    };
    let reflected = if inside {
        reflected.max(1450.)
    } else {
        reflected
    };
    let diffuse = if inside { diffuse.max(1000.) } else { diffuse };
    if sun.illuminance != direct || sun.color != key {
        sun.illuminance = direct;
        sun.color = key;
    }
    if fill.illuminance != reflected || fill.color != rim {
        fill.illuminance = reflected;
        fill.color = rim;
    }
    if ambient.brightness != diffuse || ambient.color != bounce {
        ambient.brightness = diffuse;
        ambient.color = bounce;
    }
    if clear.0 != sky_color {
        clear.0 = sky_color;
    }
    fog.color = sky_color;
    fog.falloff = if inside {
        FogFalloff::Linear {
            start: 12.,
            end: 37.,
        }
    } else {
        FogFalloff::Linear {
            start: 27.8 + day - 5.6 * cloud,
            end: 44. + 3. * day - 12.5 * cloud,
        }
    };
}
