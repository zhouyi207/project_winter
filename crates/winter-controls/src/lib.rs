pub mod archive;
mod profile;
mod runtime;
mod storage;

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::prelude::*;
pub use leafwing_input_manager::prelude::ActionState;
use leafwing_input_manager::prelude::{Actionlike, ModifierKey};
use serde::{Deserialize, Serialize};

#[derive(
    Actionlike,
    Reflect,
    Debug,
    Clone,
    Copy,
    Eq,
    PartialEq,
    Ord,
    PartialOrd,
    Hash,
    Serialize,
    Deserialize,
)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Sprint,
    Interact,
    Attack,
    Sabotage,
    Sit,
    #[serde(alias = "Eat")]
    UseItem,
    DropItem,
    CycleItem,
    Craft,
    Map,
    Back,
    Confirm,
    Previous,
    Next,
    MenuUp,
    MenuDown,
    TurnLeft,
    TurnRight,
    Mute,
    Journal,
    Talk,
    Transmit,
    Throw,
    Guard,
    Mark,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
enum Binding {
    Keyboard(KeyCode),
    Modifier(ModifierKey),
    Mouse(MouseButton),
}

type Bindings = BTreeMap<Key, Binding>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Video {
    pub resolution: [u32; 2],
    pub fullscreen: bool,
    pub vsync: bool,
    /// Zero keeps the original presentation rate, subject only to VSync.
    #[serde(default)]
    pub fps_limit: u16,
}

impl Video {
    pub const FPS_LIMITS: [u16; 12] = [0, 30, 45, 60, 75, 90, 120, 144, 165, 180, 240, 360];
    pub fn valid_resolution([width, height]: [u32; 2]) -> bool {
        (320..=8192).contains(&width) && (200..=8192).contains(&height)
    }
}

impl Key {
    pub fn fixed(self) -> bool {
        matches!(self, Self::TurnLeft | Self::TurnRight)
    }
}

impl Binding {
    fn keyboard(code: KeyCode) -> Self {
        use KeyCode::*;
        match code {
            ShiftLeft | ShiftRight => Self::Modifier(ModifierKey::Shift),
            ControlLeft | ControlRight => Self::Modifier(ModifierKey::Control),
            AltLeft | AltRight => Self::Modifier(ModifierKey::Alt),
            SuperLeft | SuperRight => Self::Modifier(ModifierKey::Super),
            _ => Self::Keyboard(code),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Modifier(m), Self::Keyboard(k)) | (Self::Keyboard(k), Self::Modifier(m)) => {
                m.keycodes().contains(&k)
            }
            _ => self == other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct General {
    pub brightness: u8,
    pub show_fps: bool,
    pub confine_cursor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audio {
    pub wind: u8,
    pub effects: u8,
    pub voice: bool,
    pub microphone: u8,
    pub playback: u8,
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "profile::Profile")]
pub struct Settings {
    pub suit: usize,
    pub muted: bool,
    pub video: Video,
    pub general: General,
    pub audio: Audio,
    // Menu drafts, the input map and the last save share bindings until a rebind.
    #[serde(serialize_with = "Bindings::serialize")]
    bindings: Arc<Bindings>,
}

impl Settings {
    fn validate(&self) -> Result<(), &'static str> {
        if self.suit > 3 {
            return Err("suit must be in 0..=3");
        }
        if !Video::valid_resolution(self.video.resolution) {
            return Err("invalid display resolution");
        }
        if !Video::FPS_LIMITS.contains(&self.video.fps_limit) {
            return Err("unsupported frame rate limit");
        }
        if !(50..=150).contains(&self.general.brightness) {
            return Err("brightness must be in 50..=150");
        }
        let audio = self.audio;
        if [audio.wind, audio.effects, audio.microphone, audio.playback]
            .into_iter()
            .any(|level| level > 100)
        {
            return Err("volume must be in 0..=100");
        }
        Ok(())
    }

    pub fn binding_label(&self, action: Key) -> String {
        match self.bindings[&action] {
            Binding::Modifier(ModifierKey::Control) => "Ctrl".into(),
            Binding::Modifier(m) => format!("{m:?}"),
            Binding::Mouse(button) => format!("鼠标 {button:?}"),
            Binding::Keyboard(key) => match key {
                KeyCode::Space => "空格".into(),
                KeyCode::Escape => "Esc".into(),
                KeyCode::ArrowLeft => "方向左".into(),
                KeyCode::ArrowRight => "方向右".into(),
                KeyCode::ArrowUp => "方向上".into(),
                KeyCode::ArrowDown => "方向下".into(),
                _ => {
                    let mut label = format!("{key:?}");
                    if label.starts_with("Key") && label.len() == 4 {
                        label.drain(..3);
                    } else if label.starts_with("Digit") {
                        label.drain(..5);
                    }
                    label
                }
            },
        }
    }

    /// Never take a key away from another action, including either half of a modifier.
    pub fn rebind(&mut self, action: Key, code: KeyCode) -> Result<(), Key> {
        if action.fixed() {
            return Err(action);
        }
        let next = Binding::keyboard(code);
        if self.bindings[&action] == next {
            return Ok(());
        }
        for (&key, &binding) in self.bindings.iter() {
            if key != action && binding.overlaps(next) {
                return Err(key);
            }
        }
        Arc::make_mut(&mut self.bindings).insert(action, next);
        Ok(())
    }

    pub fn reset_bindings(&mut self) {
        self.bindings = Self::default().bindings;
    }
}

pub fn plugin(app: &mut App) {
    let settings = match dirs::config_dir() {
        Some(dir) => runtime::preferences(app, dir.join("winter-survival/settings.ron")),
        None => {
            warn!("No user config directory available; settings will not be saved");
            Settings::default()
        }
    };
    runtime::install_controls(app, settings);
}

#[cfg(test)]
mod tests;
