//! A Push 2 or Push 3 on a cable: its screen over USB, its controls and lights over the system's MIDI.
#![forbid(unsafe_code)]

mod event;
mod names;
mod surface;
mod usb;

pub use event::{Event, Expr, decode};
pub use names::{Cable, Role, cable};
pub use surface::{MidiError, Surface, port_names, units};
pub use usb::{Screen, Unit, UsbError, list, open};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Push2,
    Push3,
}

impl Model {
    /// From the USB product number.
    pub fn from_product(id: u16) -> Option<Model> {
        match id {
            0x1967 => Some(Model::Push2),
            0x1969 => Some(Model::Push3),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::Push2 => "Push 2",
            Model::Push3 => "Push 3",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_from_product() {
        assert_eq!(Model::from_product(0x1967), Some(Model::Push2));
        assert_eq!(Model::from_product(0x1969), Some(Model::Push3));
        assert_eq!(Model::from_product(0x1234), None);
        assert_eq!(Model::Push3.name(), "Push 3");
    }
}
