//! `app.json`: the settings of the app itself, not those of add-ons.

use push_host::folder::Folder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;

const FILE: &str = "app.json";
/// Folder of the Go app, beside ours. Only read.
const OLD: &str = "push-tethered-app";

/// MIDI goes through the sockets of Push 3 and not through ports of ours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sockets {
    pub midi_in: bool,
    pub midi_out: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfPush {
    /// The last one that ran.
    pub addon: Option<String>,
    pub sockets: Sockets,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Ask at the start for a newer app and newer add-ons.
    pub check: bool,
    /// By the id of the screen.
    pub pushes: BTreeMap<String, OfPush>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            check: true,
            pushes: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// A damaged file is as none.
    pub fn read(folder: &Folder) -> Settings {
        match std::fs::read_to_string(folder.path().join(FILE)) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings {
                check: !switched_off(folder),
                ..Settings::default()
            },
            Err(_) => Settings::default(),
        }
    }

    /// Whole or not at all.
    pub fn save(&self, folder: &Folder) -> io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::create_dir_all(folder.path())?;
        let part = folder.path().join("app.json.part");
        std::fs::write(&part, text + "\n")?;
        std::fs::rename(&part, folder.path().join(FILE))
    }
}

/// In the Go app.
fn switched_off(folder: &Folder) -> bool {
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Old {
        no_update_check: bool,
    }
    let file = folder.path().with_file_name(OLD).join("settings.json");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    serde_json::from_str::<Old>(&text)
        .unwrap_or_default()
        .no_update_check
}
