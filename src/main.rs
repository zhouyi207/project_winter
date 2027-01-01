mod audio;
mod career;
mod display;
mod hud;
mod link;
mod menu;
mod radio;
mod session;
mod view;
mod voice;
mod world;

use bevy::prelude::*;
use session::Session;
use winter_sim::{
    game::{Game, TICK},
    physics,
    trails::Trails,
};

fn main() -> AppExit {
    let (session, desk) = match Session::open() {
        Ok(Some(room)) => room,
        Ok(None) => return AppExit::Success,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    let authority = matches!(desk.mode, menu::Mode::Solo | menu::Mode::Host);
    let mut app = App::new();
    let next = session::NextRoom::default();
    app.insert_resource(next.clone())
        .init_resource::<menu::plans::Plans>()
        .insert_resource(session)
        .insert_resource(desk)
        .insert_resource(Game::lobby())
        .insert_resource(Time::<Fixed>::from_seconds(TICK as f64))
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    #[cfg(debug_assertions)]
                    file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "冬日求生".into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((winter_controls::plugin, display::plugin));
    // Guests present authoritative snapshots; they never drive bodies or bots.
    if authority {
        app.init_resource::<Trails>()
            .add_plugins(physics::plugin)
            .add_systems(FixedUpdate, session::simulate);
    }
    app.add_plugins((
        world::plugin,
        hud::plugin,
        audio::plugin,
        voice::plugin,
        menu::options::plugin,
        career::plugin,
        radio::plugin,
    ))
    .add_systems(Startup, session::announce)
    .add_systems(Update, session::update)
    .add_systems(FixedLast, session::send);
    next.finish(app.run())
}
