pub mod arsenal;
mod bots;
pub mod cabin;
mod clock;
pub mod combat;
pub mod crafting;
pub mod departure;
pub mod evac;
pub mod explore;
pub mod field;
pub mod fishing;
pub mod fronts;
pub mod game;
pub mod island;
mod items;
mod missions;
mod obstacles;
pub mod physics;
pub mod quest;
mod rescue;
pub mod scout;
pub mod sim;
pub mod social;
mod survival;
pub mod terrain;
pub mod trails;
pub mod wildlife;
pub mod workshop;

fn config<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let root = if cfg!(debug_assertions) {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    } else {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned()
    };
    let path = root.join("assets/config").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    ron::de::from_bytes(&bytes).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

#[cfg(test)]
mod tests;
