use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis { Vertical, Horizontal, Both }

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Toggle, Hold }

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection { Auto, Dongle, Bluetooth }

pub const AXES: [(Axis, &str); 3] =
    [(Axis::Vertical, "Vertical"), (Axis::Horizontal, "Horizontal"), (Axis::Both, "Both")];
pub const MODES: [(Mode, &str); 2] = [(Mode::Toggle, "Press to toggle"), (Mode::Hold, "Hold to scroll")];
pub const CONNECTIONS: [(Connection, &str); 3] = [
    (Connection::Auto, "Automatic"),
    (Connection::Dongle, "2.4 GHz dongle"),
    (Connection::Bluetooth, "Bluetooth"),
];
/// Linux key codes the mouse button can be remapped to in the Perixx configurator.
pub const BUTTONS: [(u16, &str); 8] = [
    (164, "Play/Pause"),
    (163, "Next track"),
    (165, "Previous track"),
    (113, "Mute"),
    (183, "F13"),
    (0x112, "Middle button"),
    (0x113, "Back button"),
    (0x114, "Forward button"),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Hi-res wheel units per trackball count (120 = one wheel notch).
    pub speed: f64,
    /// 0 = constant speed; higher = fast flicks scroll further.
    pub accel: f64,
    pub axis: Axis,
    /// Natural (touchpad-style) direction: ball up moves the content up.
    pub reverse: bool,
    pub button: u16,
    pub mode: Mode,
    pub connection: Connection,
}

impl Default for Config {
    fn default() -> Self {
        Config { speed: 4.0, accel: 0.3, axis: Axis::Both, reverse: false, button: 164, mode: Mode::Hold, connection: Connection::Auto }
    }
}

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("perimice-ball-scroll/config.toml")
}

pub fn load() -> Config {
    fs::read_to_string(path()).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(c: &Config) {
    let p = path();
    let _ = fs::create_dir_all(p.parent().unwrap());
    if let Err(e) = fs::write(&p, toml::to_string(c).unwrap()) {
        eprintln!("perimice-ball-scroll: can't save {}: {e}", p.display());
    }
}
