//! Local menu data uses the same optimistic file protection as key bindings.
use crate::storage;
use bevy::log::warn;
use serde::{Serialize, de::DeserializeOwned};
use std::{marker::PhantomData, path::PathBuf};

pub struct Archive<T> {
    path: Option<PathBuf>,
    original: Option<String>,
    kind: PhantomData<fn() -> T>,
}

impl<T: Default + Serialize + DeserializeOwned> Archive<T> {
    pub fn open(name: &'static str) -> (Self, T) {
        let mut archive = Self {
            path: None,
            original: None,
            kind: PhantomData,
        };
        let Some(dir) = dirs::config_dir() else {
            warn!("No config directory; {name} will not be saved");
            return (archive, T::default());
        };
        let path = dir.join("winter-survival").join(name);
        match storage::read(&path) {
            Ok((value, original)) => {
                archive.path = Some(path);
                archive.original = original;
                (archive, value)
            }
            Err(error) => {
                warn!("Cannot load {name}: {error}; leaving it untouched");
                (archive, T::default())
            }
        }
    }

    pub fn save(&mut self, value: &T) {
        if let Some(path) = &self.path {
            match storage::persist(path, self.original.as_deref(), value) {
                Ok(contents) => self.original = Some(contents),
                Err(error) => warn!("Cannot save {}: {error}", path.display()),
            }
        }
    }
}
