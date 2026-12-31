//! A page that shows the screen of the Push, for browsers on this computer.

use crate::rgb;
use push_draw::Canvas;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A request waits so long for a new picture, then the page asks again.
const WAIT: Duration = Duration::from_secs(1);
/// So long after the last request somebody still looks. More than `WAIT`.
const LOOKS: Duration = Duration::from_secs(3);
/// For a request to arrive, and for an answer to leave.
const SLOW: Duration = Duration::from_secs(5);
const GUESTS: usize = 100;
const REQUEST: u64 = 16 << 10;

#[derive(Clone, Default)]
struct Picture {
    number: u64,
    size: (u32, u32),
    rgb: Arc<Vec<u8>>,
}

/// The newest picture, for any number of threads. Without somebody who looks, `show` does nothing.
pub struct Pictures {
    last: Mutex<(Picture, Option<Instant>)>,
    news: Condvar,
}

struct Shared {
    port: u16,
    pictures: Arc<Pictures>,
    guests: AtomicUsize,
    over: AtomicBool,
}

impl Default for Pictures {
    fn default() -> Pictures {
        // not from 0: a page that is still open knows the numbers of the app before
        let start = SystemTime::now().duration_since(UNIX_EPOCH);
        let picture = Picture {
            number: start.map_or(1, |d| d.as_millis() as u64),
            ..Picture::default()
        };
        Pictures {
            last: Mutex::new((picture, None)),
            news: Condvar::new(),
        }
    }
}

impl Pictures {
    fn last(&self) -> MutexGuard<'_, (Picture, Option<Instant>)> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another one than `since`, and its number. Waits 1 second at most. None: nothing new.
    pub fn after(&self, since: u64) -> Option<(u64, Vec<u8>)> {
        let p = self.newer(since)?;
        Some((p.number, png(&p).ok()?))
    }

    fn newer(&self, since: u64) -> Option<Picture> {
        let begin = Instant::now();
        let mut last = self.last();
        loop {
            last.1 = Some(Instant::now());
            if last.0.number != since && last.0.size.0 > 0 {
                return Some(last.0.clone());
            }
            let rest = WAIT.checked_sub(begin.elapsed())?;
            let woke = self.news.wait_timeout(last, rest);
            last = woke.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    pub fn show(&self, c: &Canvas) {
        let mut last = self.last();
        if last.1.is_none_or(|at| at.elapsed() > LOOKS) {
            return;
        }
        let same = || {
            let old = last.0.rgb.chunks_exact(3);
            old.eq(c.pixels().iter().map(|p| [p.r, p.g, p.b]))
        };
        if same() {
            return;
        }
        let mut new = Vec::with_capacity(c.pixels().len() * 3);
        rgb(c, &mut new);
        last.0 = Picture {
            number: last.0.number + 1,
            size: (c.width() as u32, c.height() as u32),
            rgb: Arc::new(new),
        };
        drop(last);
        self.news.notify_all();
    }
}

/// Dropped: the page gets no more pictures, and the port is free.
pub struct Mirror {
    shared: Arc<Shared>,
    address: SocketAddr,
}

impl Mirror {
    /// Port 0: any free one.
    pub fn open(port: u16) -> Result<Mirror, String> {
        Mirror::of(Arc::default(), port)
    }

    /// Shows what `pictures` gets.
    pub fn of(pictures: Arc<Pictures>, port: u16) -> Result<Mirror, String> {
        let say = |e: io::Error| format!("port {port}: {e}");
        // this computer only
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(say)?;
        let address = door.local_addr().map_err(say)?;
        let shared = Arc::new(Shared {
            port: address.port(),
            pictures,
            guests: AtomicUsize::new(0),
            over: AtomicBool::new(false),
        });
        let ours = shared.clone();
        let open = move || {
            for guest in door.incoming() {
                if ours.over.load(Ordering::Relaxed) {
                    return;
                }
                match guest {
                    Ok(guest) => let_in(guest, &ours),
                    Err(_) => thread::sleep(Duration::from_millis(50)), // no files left
                }
            }
        };
        let door = thread::Builder::new().name("mirror".into());
        door.spawn(open).map_err(say)?;
        Ok(Mirror { shared, address })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn show(&self, c: &Canvas) {
        self.shared.pictures.show(c);
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        self.shared.over.store(true, Ordering::Relaxed);
        // wakes the one at the door
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(200));
    }
}

struct Guest(Arc<Shared>);

impl Drop for Guest {
    fn drop(&mut self) {
        self.0.guests.fetch_sub(1, Ordering::Relaxed);
    }
}

fn let_in(guest: TcpStream, shared: &Arc<Shared>) {
    let count = shared.guests.fetch_add(1, Ordering::Relaxed);
    let place = Guest(shared.clone());
    if count >= GUESTS {
        return;
    }
    // no thread left: this guest goes, the others stay
    let _ = thread::Builder::new()
        .name("mirror guest".into())
        .stack_size(256 << 10)
        .spawn(move || _ = answer(guest, &place.0));
}

fn answer(mut guest: TcpStream, shared: &Shared) -> io::Result<()> {
    guest.set_read_timeout(Some(SLOW))?;
    guest.set_write_timeout(Some(SLOW))?;
    guest.set_nodelay(true)?;
    let mut lines = BufReader::new(guest.try_clone()?).take(REQUEST).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let mut host = String::new();
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("host")
        {
            host = value.trim().to_lowercase();
        }
    }
    // a page of the internet can give this computer a name of its own, and then read all we answer
    let ours = ["127.0.0.1", "localhost"].map(|h| format!("{h}:{}", shared.port));
    let mut words = first.split(' ');
    let (method, path) = (words.next(), words.next().unwrap_or_default());
    let mut say = |status: &str, more: &str, body: &[u8]| {
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\ncache-control: no-store\r\n\
             cross-origin-resource-policy: same-origin\r\nx-content-type-options: nosniff\r\n{more}\r\n",
            body.len()
        );
        guest.write_all(head.as_bytes())?;
        guest.write_all(body)
    };
    // a browser leaves out 80
    let short = shared.port == 80 && ["127.0.0.1", "localhost"].contains(&host.as_str());
    if !ours.contains(&host) && !short {
        return say("403 Forbidden", "", b"only as 127.0.0.1 or localhost\n");
    }
    if method != Some("GET") {
        return say("405 Method Not Allowed", "allow: GET\r\n", b"");
    }
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    match path {
        "/" => {
            let html = "content-type: text/html; charset=utf-8\r\n";
            say("200 OK", html, include_bytes!("page.html"))
        }
        "/frame" => {
            let since = query.strip_prefix("since=").and_then(|n| n.parse().ok());
            match shared.pictures.newer(since.unwrap_or(0)) {
                Some(p) => {
                    let head = format!("content-type: image/png\r\nx-picture: {}\r\n", p.number);
                    say("200 OK", &head, &png(&p)?)
                }
                None => say("204 No Content", "", b""),
            }
        }
        _ => say("404 Not Found", "", b""),
    }
}

/// Without loss: JPEG blurs colored text.
fn png(p: &Picture) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut png = png::Encoder::new(&mut out, p.size.0, p.size.1);
    png.set_color(png::ColorType::Rgb);
    png.set_compression(png::Compression::Fast);
    let mut png = png.write_header()?;
    png.write_image_data(&p.rgb)?;
    png.finish()?;
    Ok(out)
}
