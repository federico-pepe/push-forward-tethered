//! The screen. Claims its one interface and nothing else: sound and MIDI stay with the system.
//! Never here: detach a driver, reset, set a configuration, touch xPort.

use crate::Model;
use nusb::transfer::{Buffer, Bulk, Out, TransferError};
use nusb::{Device, DeviceInfo, Endpoint, ErrorKind, MaybeFuture};
use push_draw::{Canvas, Frame, encode, new_frame, to_wire};
use std::fmt;
use std::time::Duration;

const ABLETON: u16 = 0x2982;
const VENDOR_CLASS: u8 = 0xFF;
const SCREEN_OUT: u8 = 0x01;
const HEADER: [u8; 16] = [0xFF, 0xCC, 0xAA, 0x88, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsbError {
    NotFound,
    /// Another program has the screen. Mostly Live.
    Busy,
    /// No right to open it. On Linux: the udev rule is missing.
    Denied,
    /// Cable out, or switched off.
    Gone,
    /// Cannot tell which interface is the screen.
    NoScreen(String),
    Other(String),
}

impl UsbError {
    fn from_kind(kind: ErrorKind) -> UsbError {
        match kind {
            ErrorKind::Disconnected => UsbError::Gone,
            ErrorKind::Busy => UsbError::Busy,
            ErrorKind::PermissionDenied => UsbError::Denied,
            ErrorKind::NotFound => UsbError::NotFound,
            other => UsbError::Other(format!("{other:?}")),
        }
    }

    fn from_transfer(e: TransferError) -> UsbError {
        match e {
            TransferError::Disconnected => UsbError::Gone,
            other => UsbError::Other(other.to_string()),
        }
    }
}

impl From<nusb::Error> for UsbError {
    fn from(e: nusb::Error) -> UsbError {
        match UsbError::from_kind(e.kind()) {
            UsbError::Other(_) => UsbError::Other(e.to_string()),
            known => known,
        }
    }
}

impl fmt::Display for UsbError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            UsbError::NotFound => write!(f, "no Push found on USB"),
            UsbError::Busy => write!(f, "another program has the screen"),
            UsbError::Denied => write!(f, "no right to open the Push"),
            UsbError::Gone => write!(f, "the Push is gone"),
            UsbError::NoScreen(why) | UsbError::Other(why) => write!(f, "USB: {why}"),
        }
    }
}

impl std::error::Error for UsbError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub model: Model,
    pub serial: Option<String>,
    /// "serial:..." or, without one, "usb:BUS.ADDRESS": that changes when plugged in again.
    pub id: String,
}

fn found() -> Result<Vec<(Unit, DeviceInfo)>, UsbError> {
    let mut all: Vec<_> = nusb::list_devices()
        .wait()?
        .filter(|d| d.vendor_id() == ABLETON)
        .filter_map(|d| Some((unit(&d, Model::from_product(d.product_id())?), d)))
        .collect();
    all.sort_by_key(|(_, d)| (d.bus_id().to_string(), d.device_address()));
    Ok(all)
}

fn unit(d: &DeviceInfo, model: Model) -> Unit {
    let serial = d.serial_number().map(str::trim).filter(|s| !s.is_empty());
    Unit {
        model,
        serial: serial.map(String::from),
        id: match serial {
            Some(s) => format!("serial:{s}"),
            None => format!("usb:{}.{}", d.bus_id(), d.device_address()),
        },
    }
}

/// Opens nothing: fine while Live has the Push.
pub fn list() -> Result<Vec<Unit>, UsbError> {
    Ok(found()?.into_iter().map(|(unit, _)| unit).collect())
}

struct Iface {
    number: u8,
    class: u8,
    name: Option<String>,
}

/// Push 3 has two that differ only in the name: Display and xPort. Never guess between them.
fn pick_screen(all: &[Iface]) -> Result<u8, UsbError> {
    let has = |i: &Iface, word: &str| {
        let name = i.name.as_deref().unwrap_or_default();
        name.to_ascii_lowercase().contains(word)
    };
    let vendor = || all.iter().filter(|i| i.class == VENDOR_CLASS);
    if let Some(screen) = vendor().find(|i| has(i, "display")) {
        return Ok(screen.number);
    }
    let rest: Vec<u8> = vendor()
        .filter(|i| !has(i, "xport"))
        .map(|i| i.number)
        .collect();
    match rest[..] {
        [one] => Ok(one),
        [] => Err(UsbError::NoScreen("the Push has no screen".into())),
        _ => Err(UsbError::NoScreen(format!(
            "interfaces {rest:?} could be the screen, none says so"
        ))),
    }
}

fn interfaces(info: &DeviceInfo, device: &Device) -> Vec<Iface> {
    let name = |number: u8, class: u8, known: Option<&str>| match known {
        Some(name) => Some(name.to_string()),
        None if class == VENDOR_CLASS => ask_name(device, number),
        None => None,
    };
    info.interfaces()
        .map(|i| Iface {
            number: i.interface_number(),
            class: i.class(),
            name: name(i.interface_number(), i.class(), i.interface_string()),
        })
        .collect()
}

/// The system did not say. A standard request, no vendor one.
fn ask_name(device: &Device, number: u8) -> Option<String> {
    const ENGLISH: u16 = 0x0409;
    let config = device.active_configuration().ok()?;
    let mut settings = config.interface_alt_settings();
    let index = settings
        .find(|i| i.interface_number() == number)?
        .string_index()?;
    device
        .get_string_descriptor(index, ENGLISH, WAIT)
        .wait()
        .ok()
}

/// The screen of one Push. Dropped: the Push shows its own picture again.
pub struct Screen {
    out: Endpoint<Bulk, Out>,
    // kept: 320 KB each
    frame: Box<Frame>,
    wire: Box<Frame>,
    pixels: Buffer,
}

/// `id` as in [`Unit`]. Tries once: if Live has the screen, it is [`UsbError::Busy`].
pub fn open(id: &str) -> Result<Screen, UsbError> {
    let mut all = found()?.into_iter();
    let (_, info) = all
        .find(|(unit, _)| unit.id == id)
        .ok_or(UsbError::NotFound)?;
    let device = info.open().wait()?;
    let number = pick_screen(&interfaces(&info, &device))?;
    let interface = device.claim_interface(number).wait()?;
    let out = interface.endpoint::<Bulk, Out>(SCREEN_OUT)?;
    let frame = new_frame();
    let pixels = Buffer::new(frame.len());
    Ok(Screen {
        out,
        frame,
        wire: new_frame(),
        pixels,
    })
}

impl Screen {
    /// Again and again, 30 times a second: else the Push draws its own picture.
    pub fn show(&mut self, picture: &Canvas) -> Result<(), UsbError> {
        encode(picture, &mut self.frame);
        to_wire(&self.frame, &mut self.wire);
        let header = Buffer::from(HEADER.to_vec());
        let sent = self.out.transfer_blocking(header, WAIT);
        sent.status.map_err(UsbError::from_transfer)?;

        let mut pixels = std::mem::replace(&mut self.pixels, Buffer::new(0));
        pixels.clear();
        if pixels.capacity() < self.wire.len() {
            pixels = Buffer::new(self.wire.len());
        }
        pixels.extend_from_slice(&self.wire[..]);
        let sent = self.out.transfer_blocking(pixels, WAIT);
        self.pixels = sent.buffer;
        sent.status.map_err(UsbError::from_transfer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(number: u8, class: u8, name: Option<&str>) -> Iface {
        let name = name.map(String::from);
        Iface {
            number,
            class,
            name,
        }
    }

    #[test]
    fn takes_display_by_name_and_never_xport() {
        let push3 = [
            i(0, 255, Some("Ableton Push 3 Display")),
            i(1, 1, Some("Ableton Push 3 Audio")),
            i(6, 255, Some("Ableton Push 3 xPort")),
        ];
        assert_eq!(pick_screen(&push3), Ok(0));
        let swapped = [i(0, 255, Some("xPort")), i(6, 255, Some("Display"))];
        assert_eq!(pick_screen(&swapped), Ok(6));
        assert!(pick_screen(&[i(6, 255, Some("xPort"))]).is_err());
    }

    #[test]
    fn one_nameless_vendor_interface_is_the_screen_two_are_refused() {
        assert_eq!(pick_screen(&[i(0, 255, None), i(1, 1, None)]), Ok(0));
        assert!(pick_screen(&[i(0, 255, None), i(6, 255, None)]).is_err());
        assert!(pick_screen(&[i(1, 1, None)]).is_err());
    }

    #[test]
    fn black_frame_on_the_wire() {
        let (mut frame, mut wire) = (new_frame(), new_frame());
        encode(&Canvas::new(960, 160), &mut frame);
        to_wire(&frame, &mut wire);
        assert_eq!(wire.len(), 327_680);
        assert_eq!(wire[..4], [0xE7, 0xF3, 0xE7, 0xFF]);
    }

    #[test]
    fn errors_say_what_happened() {
        assert_eq!(UsbError::from_kind(ErrorKind::Busy), UsbError::Busy);
        assert_eq!(
            UsbError::from_kind(ErrorKind::PermissionDenied),
            UsbError::Denied
        );
        assert_eq!(UsbError::from_kind(ErrorKind::Disconnected), UsbError::Gone);
        assert_eq!(
            UsbError::from_transfer(TransferError::Disconnected),
            UsbError::Gone
        );
    }
}
