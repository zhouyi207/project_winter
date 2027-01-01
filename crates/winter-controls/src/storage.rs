use std::fs;
use std::io::{self, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use crate::Settings;

pub(super) fn load(path: &Path) -> io::Result<(Settings, Option<String>)> {
    read(path)
}

pub(super) fn read<T: serde::de::DeserializeOwned + Default>(
    path: &Path,
) -> io::Result<(T, Option<String>)> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let settings = ron::from_str(&text).map_err(io::Error::other)?;
            Ok((settings, Some(text)))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok((T::default(), None)),
        Err(error) => Err(error),
    }
}

pub(super) fn save(path: &Path, original: Option<&str>, settings: &Settings) -> io::Result<String> {
    settings.validate().map_err(io::Error::other)?;
    persist(path, original, settings)
}

pub(super) fn persist(
    path: &Path,
    original: Option<&str>,
    value: &impl serde::Serialize,
) -> io::Result<String> {
    let contents =
        ron::ser::to_string_pretty(value, Default::default()).map_err(io::Error::other)?;
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(contents.as_bytes())?;
    if let Some(original) = original {
        // Preserve edits made by another client or text editor during play.
        if fs::read_to_string(path)? != original {
            return Err(io::Error::other(
                "file changed on disk; refusing to overwrite",
            ));
        }
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    Ok(contents)
}
