//! What a window shows. Only words and numbers: it goes to the page as it is.

use crate::pairs::Pair;
use crate::settings::Sockets;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Overview {
    /// Connected ones, by number.
    pub pushes: Vec<PushView>,
    /// Can be connected with one click.
    pub free: Vec<FreeView>,
    /// Not clear which of these belong together.
    pub screens: Vec<Part>,
    pub controls: Vec<Part>,
    /// Built-in ones first.
    pub addons: Vec<AddonView>,
    /// Folders that are no add-ons, and why.
    pub unusable: Vec<String>,
    /// We cannot look for Pushes, for this reason.
    pub trouble: Option<String>,
    /// Ask at the start for newer versions.
    pub check: bool,
    pub new_app: Option<NewApp>,
    /// Else a recording can only be a `.gif`.
    pub has_ffmpeg: bool,
    /// An add-on is on its way in or out.
    pub changing: bool,
    pub flashing: bool,
    /// Number of the last line in the log.
    pub lines: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NewApp {
    pub version: String,
    pub address: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Starting,
    Running,
    Ending,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PushView {
    pub number: u32,
    pub name: String,
    pub phase: Phase,
    /// Id of the one that runs.
    pub addon: Option<String>,
    pub failed: Option<Failed>,
    pub keep_user_mode: bool,
    pub in_user_mode: bool,
    pub has_screen: bool,
    /// We may not open the screen. This line for a terminal changes that.
    pub allow: Option<String>,
    pub has_live: bool,
    /// None: this model has none.
    pub sockets: Option<Sockets>,
    /// Name of our MIDI ports, if the sockets are not used.
    pub midi_out: String,
    pub midi_in: String,
    /// Address of the screen for a browser.
    pub mirror: Option<String>,
    pub recording: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Failed {
    pub name: String,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FreeView {
    pub name: String,
    pub pair: Pair,
    pub sockets: Option<Sockets>,
    /// Why the last try did not work.
    pub why: Option<String>,
}

/// A screen or controls alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    /// More than one Push has this name: none of them can be connected.
    pub unclear: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct AddonView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub built_in: bool,
    /// A newer version in the catalog.
    pub update: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Screen(String),
    Controls(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct How {
    pub user_mode: bool,
    pub sockets: Sockets,
}
