//! Which Push: its screen on USB and its controls on MIDI.

use push_tether::{MidiUnit, Model, Screen, Unit, UsbError};
use std::error::Error;

/// Never one at random: that could be the wrong Push.
pub fn choose(found: &[String], wanted: Option<&str>) -> Result<String, String> {
    let all = found.join("\n  ");
    match (wanted, found) {
        (_, []) => Err("no Push found. Connected, and in controller mode?".into()),
        (Some(w), _) if found.iter().any(|f| f == w) => Ok(w.into()),
        (Some(w), _) => Err(format!("no Push is \"{w}\". There is:\n  {all}")),
        (None, [one]) => Ok(one.clone()),
        (None, _) => Err(format!("more than one Push, choose one:\n  {all}")),
    }
}

pub fn choose_screen(wanted: Option<&str>) -> Result<Unit, Box<dyn Error + Send + Sync>> {
    let units = push_tether::list()?;
    let ids: Vec<String> = units.iter().map(|u| u.id.clone()).collect();
    let id = choose(&ids, wanted).map_err(|e| format!("USB (--device): {e}"))?;
    let unit = units.into_iter().find(|u| u.id == id);
    Ok(unit.ok_or("the Push is gone")?)
}

/// The screen says whose the lights are: it must be the one of the same Push.
pub fn same_push(screen: Model, controls: Model) -> Result<(), String> {
    match screen == controls {
        true => Ok(()),
        false => Err(format!(
            "the screen is of a {}, the controls are of a {}: choose both of one Push",
            screen.name(),
            controls.name()
        )),
    }
}

pub fn choose_midi(wanted: Option<&str>) -> Result<MidiUnit, Box<dyn Error + Send + Sync>> {
    let units = push_tether::units()?;
    let names: Vec<String> = units.iter().map(|u| u.unit.clone()).collect();
    let name = choose(&names, wanted).map_err(|e| format!("MIDI (--midi): {e}"))?;
    let unit = units.into_iter().find(|u| u.unit == name);
    Ok(unit.ok_or("the Push is gone")?)
}

/// Why a Push is there, but not its screen. Then MIDI alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoScreen {
    /// Another program has it. Mostly Live.
    Taken,
    /// On Linux: the rule for USB is missing. See [`ALLOW`].
    NotAllowed,
}

/// One line for a terminal on Linux. The `.deb` brings the same rule.
pub const ALLOW: &str = "echo 'SUBSYSTEM==\"usb\", ATTR{idVendor}==\"2982\", TAG+=\"uaccess\"' \
| sudo tee /etc/udev/rules.d/70-pushforward-tethered.rules \
&& sudo udevadm control --reload-rules \
&& sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=2982";

fn no_screen(e: UsbError, linux: bool) -> Result<NoScreen, UsbError> {
    match e {
        UsbError::Denied if linux => Ok(NoScreen::NotAllowed),
        UsbError::Busy | UsbError::Denied => Ok(NoScreen::Taken),
        e => Err(e),
    }
}

/// `say` tells why there is no screen.
pub fn open_screen(id: &str, say: impl Fn(String)) -> Result<Result<Screen, NoScreen>, UsbError> {
    let e = match push_tether::open(id) {
        Ok(screen) => return Ok(Ok(screen)),
        Err(e) => e,
    };
    let why = no_screen(e, cfg!(target_os = "linux"))?;
    say(match why {
        NoScreen::Taken => {
            "Another program has the screen (is Live open?), going on with MIDI only".into()
        }
        NoScreen::NotAllowed => format!(
            "No right to open the screen, going on with MIDI only. Enter this line in a terminal, \
             then plug the Push in again:\n{ALLOW}"
        ),
    });
    Ok(Err(why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_guesses_between_two() {
        let two = ["serial:A".to_string(), "serial:B".to_string()];
        let err = choose(&two, None).unwrap_err();
        assert!(err.contains("serial:A") && err.contains("serial:B"));
        assert_eq!(choose(&two, Some("serial:B")), Ok("serial:B".into()));
        assert!(choose(&two, Some("serial:C")).is_err());
        assert_eq!(choose(&two[..1], None), Ok("serial:A".into()));
        assert!(choose(&[], None).is_err());
    }

    #[test]
    fn only_linux_asks_for_a_rule() {
        assert_eq!(no_screen(UsbError::Denied, true), Ok(NoScreen::NotAllowed));
        assert_eq!(no_screen(UsbError::Busy, true), Ok(NoScreen::Taken));
        assert_eq!(no_screen(UsbError::Denied, false), Ok(NoScreen::Taken));
        assert_eq!(no_screen(UsbError::Gone, true), Err(UsbError::Gone));
    }

    #[test]
    fn the_package_brings_the_same_rule() {
        let file = include_str!("../../../apps/window/installer/70-pushforward-tethered.rules");
        let rule = ALLOW.split('\'').nth(1).unwrap();
        assert!(file.lines().any(|l| l == rule), "{rule}");
        assert!(!ALLOW.contains('\n'));
    }

    #[test]
    fn screen_and_controls_of_two_models_are_refused() {
        assert!(same_push(Model::Push3, Model::Push3).is_ok());
        let why = same_push(Model::Push3, Model::Push2).unwrap_err();
        assert!(why.contains("Push 3") && why.contains("Push 2"));
    }
}
