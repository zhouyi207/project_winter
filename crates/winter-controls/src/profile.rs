use std::fmt;
use std::sync::{Arc, LazyLock};

use bevy::prelude::KeyCode;
use bevy::reflect::Typed;
use serde::{Deserialize, Deserializer, de};

use crate::{Audio, Binding, Bindings, General, Key, Settings, Video};

static SHIPPED: LazyLock<Profile> = LazyLock::new(|| {
    ron::from_str(include_str!("../../../assets/config/settings.ron"))
        .expect("invalid shipped settings.ron")
});

// A user file may override any subset of the shipped preferences and actions.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Profile {
    #[serde(deserialize_with = "present")]
    suit: Option<usize>,
    #[serde(deserialize_with = "present")]
    muted: Option<bool>,
    #[serde(deserialize_with = "present")]
    video: Option<Video>,
    #[serde(deserialize_with = "present")]
    general: Option<General>,
    #[serde(deserialize_with = "present")]
    audio: Option<Audio>,
    // Accept legacy preferences without carrying them into new saves.
    #[serde(rename = "role")]
    _old_role: de::IgnoredAny,
    #[serde(rename = "close_camera", deserialize_with = "present")]
    old_camera: Option<bool>,
    #[serde(rename = "sensitivity", deserialize_with = "present")]
    old_sensitivity: Option<f32>,
    #[serde(deserialize_with = "read_bindings")]
    bindings: Bindings,
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn read_bindings<'de, D: Deserializer<'de>>(d: D) -> Result<Bindings, D::Error> {
    struct UniqueBindings;
    impl<'de> de::Visitor<'de> for UniqueBindings {
        type Value = Bindings;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a map with one binding per action")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<Bindings, M::Error> {
            let mut bindings = Bindings::new();
            while let Some((raw, binding)) = map.next_entry::<&ron::value::RawValue, Binding>()? {
                if matches!(
                    raw.get_ron().trim(),
                    "Camera"
                        | "Orbit"
                        | "Recenter"
                        | "Guide"
                        | "Ping"
                        | "Vote1"
                        | "Vote2"
                        | "Vote3"
                        | "Vote4"
                ) {
                    continue;
                }
                let key: Key = raw.into_rust().map_err(de::Error::custom)?;
                if bindings.insert(key, binding).is_some() {
                    return Err(de::Error::custom(format!("duplicate binding for {key:?}")));
                }
            }
            Ok(bindings)
        }
    }
    d.deserialize_map(UniqueBindings)
}

impl Profile {
    fn migrate(&mut self, shipped: &Bindings) {
        let bindings = &mut self.bindings;
        // Before melee existed the shipped interaction key was Space. Leave
        // deliberate rebindings alone, including another action already on F.
        if !bindings.contains_key(&Key::Attack)
            && bindings.get(&Key::Interact) == Some(&Binding::Keyboard(KeyCode::Space))
            && !bindings.values().any(|b| *b == shipped[&Key::Interact])
        {
            bindings.remove(&Key::Interact);
        }
        // Saved profiles contain the whole map. Retire only the old defaults,
        // not deliberate bindings in a profile that already has crafting.
        if !bindings.contains_key(&Key::Craft)
            && bindings
                .get(&Key::Map)
                .is_none_or(|b| *b == Binding::Keyboard(KeyCode::Tab))
        {
            bindings.remove(&Key::Map);
            if bindings.get(&Key::Mute) == Some(&Binding::Keyboard(KeyCode::KeyM)) {
                bindings.remove(&Key::Mute);
            }
        }
        if self.old_camera.is_some() || self.old_sensitivity.is_some() {
            if bindings.get(&Key::Interact) == Some(&Binding::Keyboard(KeyCode::KeyE)) {
                bindings.remove(&Key::Interact);
            }
            if bindings.get(&Key::Sabotage) == Some(&Binding::Keyboard(KeyCode::KeyQ)) {
                bindings.remove(&Key::Sabotage);
            }
        }
    }
}

fn resolve_bindings(bindings: &mut Bindings, shipped: &Bindings) -> Result<(), &'static str> {
    for (&action, &binding) in bindings.iter() {
        if action.fixed() {
            if binding != shipped[&action] {
                return Err("camera turns require Q and E");
            }
        } else if matches!(binding, Binding::Keyboard(KeyCode::KeyQ | KeyCode::KeyE)) {
            return Err("Q and E are reserved for camera turns");
        }
        if bindings.range(..action).any(|(_, &b)| binding.overlaps(b)) {
            return Err("two actions share a binding");
        }
    }
    if bindings.len() == shipped.len() {
        return Ok(());
    }
    // A new default may already be in use in an older profile. First keep
    // every free default, then give displaced actions a vacated input.
    for (&key, &binding) in shipped {
        if !bindings.contains_key(&key) && !bindings.values().any(|&b| b.overlaps(binding)) {
            bindings.insert(key, binding);
        }
    }
    for &key in shipped.keys() {
        if !bindings.contains_key(&key) {
            let available = shipped
                .values()
                .find(|&&v| !bindings.values().any(|&b| b.overlaps(v)))
                .ok_or("no free binding")?;
            bindings.insert(key, *available);
        }
    }
    Ok(())
}

impl TryFrom<Profile> for Settings {
    type Error = &'static str;

    fn try_from(mut user: Profile) -> Result<Self, Self::Error> {
        let defaults = &*SHIPPED;
        if defaults.bindings.len() != Key::type_info().as_enum().unwrap().variant_len() {
            return Err("missing shipped action binding");
        }
        if user
            .old_sensitivity
            .is_some_and(|s| !(0.5..=2.).contains(&s))
        {
            return Err("invalid legacy camera sensitivity");
        }
        user.migrate(&defaults.bindings);
        resolve_bindings(&mut user.bindings, &defaults.bindings)?;
        let settings = Self {
            suit: user.suit.or(defaults.suit).ok_or("missing suit")?,
            muted: user.muted.or(defaults.muted).ok_or("missing muted")?,
            video: user
                .video
                .or(defaults.video)
                .ok_or("missing video settings")?,
            general: user
                .general
                .or(defaults.general)
                .ok_or("missing general settings")?,
            audio: user
                .audio
                .or(defaults.audio)
                .ok_or("missing audio settings")?,
            bindings: Arc::new(user.bindings),
        };
        settings.validate()?;
        Ok(settings)
    }
}

impl Default for Settings {
    fn default() -> Self {
        static DEFAULTS: LazyLock<Settings> = LazyLock::new(|| {
            Profile::default()
                .try_into()
                .expect("invalid shipped settings.ron")
        });
        DEFAULTS.clone()
    }
}
