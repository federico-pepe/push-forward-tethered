use push_draw::{Canvas, Rgba};
use push_view::Mirror;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

fn picture(seed: u8) -> Canvas {
    let mut c = Canvas::new(960, 160);
    for (i, p) in c.pixels_mut().iter_mut().enumerate() {
        *p = Rgba {
            r: seed,
            g: i as u8,
            b: (i / 960) as u8,
            a: 255,
        };
    }
    c
}

fn send(to: SocketAddr, request: &str) -> TcpStream {
    let mut to = TcpStream::connect(to).unwrap();
    to.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    to.write_all(request.as_bytes()).unwrap();
    to
}

/// Head and body.
fn ask(to: SocketAddr, method: &str, path: &str, host: &str) -> (String, Vec<u8>) {
    let request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
    let mut all = Vec::new();
    send(to, &request).read_to_end(&mut all).unwrap();
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let body = all.split_off(end);
    (String::from_utf8(all).unwrap(), body)
}

fn get(to: SocketAddr, path: &str) -> (String, Vec<u8>) {
    ask(to, "GET", path, &to.to_string())
}

fn number(head: &str) -> u64 {
    let line = head.lines().find_map(|l| l.strip_prefix("x-picture: "));
    line.unwrap_or_else(|| panic!("{head}")).parse().unwrap()
}

/// Shows `c` again and again, as the host does, while a browser asks for `path`.
fn seen(m: &Mirror, c: &Canvas, path: &str) -> (String, Vec<u8>) {
    let to = m.address();
    let path = path.to_owned();
    let browser = std::thread::spawn(move || get(to, &path));
    while !browser.is_finished() {
        m.show(c);
        std::thread::sleep(Duration::from_millis(5));
    }
    browser.join().unwrap()
}

#[test]
fn the_picture_is_exact() {
    let m = Mirror::open(0).unwrap();
    let c = picture(7);
    let (head, body) = seen(&m, &c, "/frame?since=0");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let mut png = png::Decoder::new(std::io::Cursor::new(body))
        .read_info()
        .unwrap();
    let mut got = vec![0; png.output_buffer_size().unwrap()];
    png.next_frame(&mut got).unwrap();
    let want: Vec<u8> = c.pixels().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    assert!(got == want);
}

#[test]
fn waits_for_a_change() {
    let m = Mirror::open(0).unwrap();
    let first = number(&seen(&m, &picture(1), "/frame?since=0").0);
    let begin = Instant::now();
    let same = format!("/frame?since={first}");
    let (head, body) = seen(&m, &picture(1), &same);
    assert!(
        head.starts_with("HTTP/1.1 204") && body.is_empty(),
        "{head}"
    );
    assert!(begin.elapsed() >= Duration::from_millis(900));
    let begin = Instant::now();
    assert_eq!(number(&seen(&m, &picture(2), &same).0), first + 1);
    assert!(begin.elapsed() < Duration::from_millis(500));
    // a page that was open when the app before this one ended
    assert!(number(&seen(&m, &picture(2), "/frame?since=5").0) > first);
}

#[test]
fn no_viewer_no_work() {
    let m = Mirror::open(0).unwrap();
    m.show(&picture(1));
    // nobody looked: it kept nothing
    let (head, _) = get(m.address(), "/frame?since=0");
    assert!(head.starts_with("HTTP/1.1 204"), "{head}");
}

#[test]
fn only_this_computer_and_only_get() {
    let m = Mirror::open(0).unwrap();
    let to = m.address();
    assert!(to.ip().is_loopback());
    let port = to.port();
    for bad in [
        "evil.com",
        &format!("evil.com:{port}"),
        "127.0.0.1",
        "localhost:1",
        "",
    ] {
        let (head, _) = ask(to, "GET", "/", bad);
        assert!(head.starts_with("HTTP/1.1 403"), "{bad}: {head}");
    }
    let (head, body) = ask(to, "GET", "/", &format!("LocalHost:{port}"));
    assert!(head.starts_with("HTTP/1.1 200") && body.starts_with(b"<!doctype html>"));
    assert!(ask(to, "POST", "/", &to.to_string()).0.contains(" 405 "));
    assert!(get(to, "/x").0.contains(" 404 "));
}

#[test]
fn many_guests_that_say_nothing_hold_nobody() {
    let m = Mirror::open(0).unwrap();
    let to = m.address();
    let mut quiet: Vec<_> = (0..100).map(|_| send(to, "GET /")).collect();
    std::thread::sleep(Duration::from_millis(200));
    // no place: closed at once
    let mut late = send(to, "");
    assert_eq!(late.read(&mut [0; 9]).unwrap_or(0), 0);
    let begin = Instant::now();
    m.show(&picture(1));
    assert!(begin.elapsed() < Duration::from_millis(50));
    quiet.clear();
    std::thread::sleep(Duration::from_millis(200));
    assert!(get(to, "/").0.contains(" 200 "));
}

/// The app starts again right after its end.
#[test]
fn a_port_in_use_is_an_error_and_free_after_the_end() {
    let m = Mirror::open(0).unwrap();
    let port = m.address().port();
    assert!(Mirror::open(port).is_err());
    drop(m);
    let begin = Instant::now();
    while Mirror::open(port).is_err() {
        assert!(begin.elapsed().as_secs() < 2);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// cargo test --release -p push-view --test mirror -- --ignored --nocapture
#[test]
#[ignore = "measures"]
fn how_long() {
    let m = Mirror::open(0).unwrap();
    let all = [picture(1), picture(2)];
    let time = |m: &Mirror| {
        let begin = Instant::now();
        (0..1000).for_each(|i| m.show(&all[i % 2]));
        begin.elapsed() / 1000
    };
    println!("nobody looks: {:?}", time(&m));
    get(m.address(), "/frame?since=0");
    println!("each picture is new: {:?}", time(&m));
}

#[test]
fn pictures_without_a_server() {
    let p = push_view::Pictures::default();
    let mut c = push_draw::Canvas::new(960, 160);
    assert!(p.after(0).is_none(), "none yet");
    p.show(&c);
    let (number, png) = p.after(0).unwrap();
    assert_eq!(png[1..4], *b"PNG");
    p.show(&c);
    assert!(p.after(number).is_none(), "the same one");
    let white = push_draw::Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    c.fill(0, 0, 5, 5, white);
    p.show(&c);
    assert_ne!(p.after(number).unwrap().0, number);
}
