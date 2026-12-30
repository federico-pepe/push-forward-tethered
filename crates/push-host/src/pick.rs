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

/// None: another program has it, `say` tells. Then MIDI alone.
pub fn open_screen(id: &str, say: impl Fn(String)) -> Result<Option<Screen>, UsbError> {
    match push_tether::open(id) {
        Ok(screen) => return Ok(Some(screen)),
        Err(UsbError::Denied) if cfg!(target_os = "linux") => say(
            "No right to open the screen. Put this line into /etc/udev/rules.d/99-push-display.rules:
SUBSYSTEM==\"usb\", ATTR{idVendor}==\"2982\", MODE=\"0666\"
then: sudo udevadm control --reload-rules && sudo udevadm trigger, and plug the Push in again.
Going on with MIDI only"
                .into(),
        ),
        Err(UsbError::Busy | UsbError::Denied) => {
            say("Another program has the screen (is Live open?), going on with MIDI only".into());
        }
        Err(e) => return Err(e),
    }
    Ok(None)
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
    fn screen_and_controls_of_two_models_are_refused() {
        assert!(same_push(Model::Push3, Model::Push3).is_ok());
        let why = same_push(Model::Push3, Model::Push2).unwrap_err();
        assert!(why.contains("Push 3") && why.contains("Push 2"));
    }
}
