//! The screen. Claims its one interface and nothing else: sound and MIDI stay with the system.
//! Never here: detach a driver, reset, set a configuration, touch xPort.

use crate::Model;
use nusb::transfer::{Buffer, Bulk, Out, TransferError};
use nusb::{Device, DeviceInfo, Endpoint, ErrorKind, MaybeFuture};
use push_draw::{Canvas, Frame, encode, new_frame, to_wire};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Mutex;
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
    /// We have it already: a mistake of ours, not Live.
    Ours,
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

/// Windows lets one program open the screen. nusb gives the next one only the number of Windows.
fn held_on_windows(kind: ErrorKind, code: Option<u32>) -> bool {
    const ACCESS_DENIED: u32 = 5;
    const SHARING_VIOLATION: u32 = 32;
    kind == ErrorKind::Other && matches!(code, Some(ACCESS_DENIED | SHARING_VIOLATION))
}

impl From<nusb::Error> for UsbError {
    fn from(e: nusb::Error) -> UsbError {
        if cfg!(windows) && held_on_windows(e.kind(), e.os_error()) {
            return UsbError::Busy;
        }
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
            UsbError::Ours => write!(f, "this program has the screen already"),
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
    /// "serial:..." or, without a clear one, "port:BUS-1.4": the socket it is plugged into.
    pub id: String,
    /// "usb:BUS.ADDRESS". Changes when plugged in again: for people, never to save.
    pub at: String,
}

/// Where a Push is and what it says about itself.
struct Place {
    serial: Option<String>,
    bus: String,
    /// Ports of the hubs on the way. Stays the same in the same socket.
    chain: Vec<u8>,
}

impl Place {
    fn socket(&self) -> String {
        let chain: Vec<String> = self.chain.iter().map(u8::to_string).collect();
        format!("port:{}-{}", self.bus, chain.join("."))
    }
}

/// One serial number on two Pushes names neither.
fn ids(all: &[Place]) -> Vec<String> {
    let same = |s: &String| all.iter().filter(|p| p.serial.as_ref() == Some(s)).count();
    let id = |p: &Place| match &p.serial {
        Some(s) if same(s) == 1 => format!("serial:{s}"),
        _ => p.socket(),
    };
    all.iter().map(id).collect()
}

/// It goes on the Push's screen too, and that has ASCII only.
fn clean(serial: &str) -> Option<String> {
    let ascii: String = serial.chars().filter(|c| (' '..='~').contains(c)).collect();
    let ascii = ascii.trim();
    (!ascii.is_empty()).then(|| ascii.into())
}

/// Sockets of the screens that we have.
static OURS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

struct Claim(String);

impl Claim {
    fn take(socket: String) -> Result<Claim, UsbError> {
        let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
        match ours.insert(socket.clone()) {
            true => Ok(Claim(socket)),
            false => Err(UsbError::Ours),
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
        ours.remove(&self.0);
    }
}

struct Found {
    unit: Unit,
    socket: String,
    info: DeviceInfo,
}

fn found() -> Result<Vec<Found>, UsbError> {
    let mut all: Vec<_> = nusb::list_devices()
        .wait()?
        .filter(|d| d.vendor_id() == ABLETON)
        .filter_map(|d| Some((Model::from_product(d.product_id())?, d)))
        .collect();
    all.sort_by_key(|(_, d)| (d.bus_id().to_string(), d.device_address()));
    let place = |(_, d): &(Model, DeviceInfo)| Place {
        serial: d.serial_number().and_then(clean),
        bus: d.bus_id().into(),
        chain: d.port_chain().to_vec(),
    };
    let places: Vec<Place> = all.iter().map(place).collect();
    let ids = ids(&places);
    let one = |(((model, info), place), id): (((Model, DeviceInfo), Place), String)| Found {
        socket: place.socket(),
        unit: Unit {
            model,
            serial: place.serial,
            id,
            at: format!("usb:{}.{}", info.bus_id(), info.device_address()),
        },
        info,
    };
    Ok(all.into_iter().zip(places).zip(ids).map(one).collect())
}

/// Opens nothing: fine while Live has the Push.
pub fn list() -> Result<Vec<Unit>, UsbError> {
    Ok(found()?.into_iter().map(|f| f.unit).collect())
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
    at: String,
    _claim: Claim, // last: free only when the interface is
}

/// `id` or `at` of [`Unit`]. Tries once: if Live has the screen, it is [`UsbError::Busy`].
pub fn open(id: &str) -> Result<Screen, UsbError> {
    let mut all = found()?.into_iter();
    let Found { socket, info, unit } = all
        .find(|f| f.unit.id == id || f.unit.at == id)
        .ok_or(UsbError::NotFound)?;
    let claim = Claim::take(socket)?;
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
        at: unit.at,
        _claim: claim,
    })
}

/// Is it missing in one of the looks?
fn left(at: &str, looks: impl IntoIterator<Item = Result<Vec<Unit>, UsbError>>) -> bool {
    let there = |units: Vec<Unit>| units.iter().any(|u| u.at == at);
    looks.into_iter().flatten().any(|units| !there(units))
}

impl Screen {
    /// Ask this when `show` fails again and again. Cable out is not always [`UsbError::Gone`]: macOS said
    /// "error 0xe00002ed", then "endpoint stalled" (2026-12-29). Waits up to a second, because the
    /// list of the system can be late too.
    pub fn is_gone(&self) -> bool {
        let look = |n| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(100));
            }
            list()
        };
        left(&self.at, (0..=10).map(look))
    }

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

    fn found(serial: Option<&str>, bus: &str, chain: &[u8]) -> Place {
        Place {
            serial: serial.map(String::from),
            bus: bus.into(),
            chain: chain.to_vec(),
        }
    }

    /// Seen with Live open on 2026-12-29: "failed to open device (error 5)".
    #[test]
    fn windows_says_with_a_number_that_live_has_the_screen() {
        assert!(held_on_windows(ErrorKind::Other, Some(5)));
        assert!(held_on_windows(ErrorKind::Other, Some(32)));
        assert!(!held_on_windows(ErrorKind::Other, Some(31)));
        assert!(!held_on_windows(ErrorKind::Other, None));
        assert!(!held_on_windows(ErrorKind::Disconnected, Some(5)));
    }

    #[test]
    fn a_push_that_leaves_the_list_is_gone_and_an_error_says_nothing() {
        let unit = |at: &str| Unit {
            model: Model::Push2,
            serial: None,
            id: "port:01-1.4".into(),
            at: at.into(),
        };
        let both = || Ok(vec![unit("usb:01.6"), unit("usb:01.7")]);
        let other = || Ok(vec![unit("usb:01.6")]);
        assert!(!left("usb:01.7", [both(), both()]));
        assert!(left("usb:01.7", [both(), other()]), "the list was late");
        assert!(!left("usb:01.7", [Err(UsbError::NotFound), both()]));
    }

    #[test]
    fn serial_first_else_the_socket() {
        assert_eq!(ids(&[found(Some("AB12"), "01", &[1])]), ["serial:AB12"]);
        assert_eq!(ids(&[found(None, "01", &[1, 4])]), ["port:01-1.4"]);
    }

    #[test]
    fn two_with_one_serial_are_named_by_socket() {
        let all = [
            found(Some("X"), "01", &[1]),
            found(Some("X"), "01", &[2]),
            found(Some("Y"), "01", &[3]),
        ];
        assert_eq!(ids(&all), ["port:01-1", "port:01-2", "serial:Y"]);
    }

    #[test]
    fn serial_is_ascii_or_nothing() {
        assert_eq!(clean(" AB\u{0}\u{fc}12\n "), Some("AB12".into()));
        assert_eq!(clean(" \u{fc} "), None);
    }

    #[test]
    fn opened_twice_by_us_is_not_live() {
        let first = Claim::take("claim-test".into()).unwrap();
        assert_eq!(Claim::take("claim-test".into()).err(), Some(UsbError::Ours));
        assert!(Claim::take("claim-test-2".into()).is_ok());
        drop(first);
        assert!(Claim::take("claim-test".into()).is_ok());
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
