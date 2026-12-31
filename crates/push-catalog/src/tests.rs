use super::*;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// Status and headers, then the body.
type Page = (&'static str, Vec<u8>);

/// GitHub and the catalog, on this computer.
struct Room {
    shop: Shop,
    path: PathBuf,
    host: String,
    pages: Arc<Mutex<HashMap<String, Page>>>,
    /// Path, and its If-None-Match.
    asked: Arc<Mutex<Vec<String>>>,
}

const OK: &str = "200 OK\r\netag: \"one\"";
const CATALOG_PAGE: &str = r#"{"catalog_version":1,"entries":[
    {"id":"a","name":"A","github_repo":"x/a","asset_name":"a.tgz","new":[1]}]}"#;
/// Of "abc".
const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn room() -> Room {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("push-catalog-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", door.local_addr().unwrap());
    let pages = Arc::new(Mutex::new(HashMap::<String, Page>::new()));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (from, to) = (pages.clone(), asked.clone());
    thread::spawn(move || {
        for guest in door.incoming() {
            let mut guest = guest.unwrap();
            let mut lines = BufReader::new(guest.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            let mut said = first.split(' ').nth(1).unwrap().to_owned();
            let path = said.clone();
            for line in lines.map_while(Result::ok).take_while(|l| !l.is_empty()) {
                if let Some(etag) = line.to_lowercase().strip_prefix("if-none-match: ") {
                    said += &format!(" {etag}");
                }
            }
            to.lock().unwrap().push(said.clone());
            let page = from.lock().unwrap().get(&path).cloned();
            let (head, body) = match page {
                Some((head, _)) if said.ends_with(" \"one\"") && head == OK => {
                    ("304 Not Modified", Vec::new())
                }
                Some(page) => page,
                None => ("404 Not Found", Vec::new()),
            };
            let long = match head.contains("content-length") {
                true => String::new(),
                false => format!("content-length: {}\r\n", body.len()),
            };
            let _ = write!(guest, "HTTP/1.1 {head}\r\n{long}connection: close\r\n\r\n");
            let _ = guest.write_all(&body);
        }
    });
    let shop = Shop::new(&path, &format!("{host}/catalog.json"));
    let room = Room {
        shop,
        path,
        host,
        pages,
        asked,
    };
    room.page("/catalog.json", OK, CATALOG_PAGE);
    room.release("v1.0.0", HASH, 3);
    room.page("/a.tgz", OK, "abc");
    room
}

const LATEST: &str = "/repos/x/a/releases/latest";

impl Room {
    fn page(&self, path: &str, head: &'static str, body: &str) {
        let mut pages = self.pages.lock().unwrap();
        pages.insert(path.into(), (head, body.into()));
    }

    fn release(&self, tag: &str, hash: &str, size: u64) {
        let body = format!(
            r#"{{"tag_name":"{tag}","assets":[{{"name":"other"}},{{"name":"a.tgz","size":{size},
            "browser_download_url":"{}/a.tgz","digest":"sha256:{hash}"}}]}}"#,
            self.host
        );
        self.page(LATEST, "200 OK", &body);
    }

    fn entry(&self) -> Entry {
        self.shop.catalog().unwrap().find("a").unwrap().clone()
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    /// It must be a fresh one.
    fn latest(&self, e: &Entry) -> String {
        let known = self.shop.latest(e).unwrap();
        assert_eq!(known.old, None);
        known.version
    }

    /// Error of a download.
    fn fetch(&self) -> Result<Release, String> {
        let to = self.path.join("new.tgz");
        let _ = std::fs::remove_file(&to);
        self.shop.fetch(&self.entry(), &to)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn reads_our_catalog() {
    let ours = Catalog::read(include_str!("../../../catalog/catalog.json")).unwrap();
    assert!(ours.left_out.is_empty(), "{:?}", ours.left_out);
    assert_eq!(ours.find("bcaseq").unwrap().asset, "bcaseq.tar.gz");
    assert_eq!(ours.find("bcaseq").unwrap().needs, "");
    assert_eq!(ours.find("knobs-js").unwrap().needs, "Node.js");
}

#[test]
fn another_catalog_version_is_refused() {
    for s in [
        r#"{"catalog_version":2,"entries":[]}"#,
        "{}",
        "[]",
        "<html>",
    ] {
        assert!(Catalog::read(s).is_err(), "{s}");
    }
}

#[test]
fn one_bad_entry_does_not_hide_the_others() {
    let s = r#"{"catalog_version":1,"entries":[
        {"id":"../x","github_repo":"a/b","asset_name":"c"},
        {"id":"r","github_repo":"a/b/c","asset_name":"c"},
        {"id":"s","github_repo":"a/..","asset_name":"c"},
        {"id":"t","github_repo":"a/b"},
        {"id":5}, 7,
        {"id":"good","github_repo":"a/b","asset_name":"c","author":null},
        {"id":"good","github_repo":"z/z","asset_name":"c"}]}"#;
    let c = Catalog::read(s).unwrap();
    assert_eq!(c.left_out.len(), 7, "{:?}", c.left_out);
    let [one] = &c.entries[..] else { panic!() };
    assert_eq!((one.name.as_str(), one.repo.as_str()), ("good", "a/b"));
}

#[test]
fn asks_once_in_six_hours() {
    let mut r = room();
    let e = r.entry();
    r.asked();
    for _ in 0..3 {
        assert_eq!(r.latest(&e), "v1.0.0");
    }
    assert_eq!(r.asked(), [LATEST]);
    r.shop.latest_now(&e).unwrap();
    assert_eq!(r.asked(), [LATEST]);
    r.release("v1.1.0", HASH, 3);
    r.shop.later = FRESH - 60;
    assert_eq!(r.latest(&e), "v1.0.0");
    r.shop.later = FRESH;
    assert_eq!(r.latest(&e), "v1.1.0");
    // a clock that was set back
    r.shop.later = 0;
    r.asked();
    r.shop.latest(&e).unwrap();
    assert_eq!(r.asked().len(), 1);
}

#[test]
fn unchanged_costs_nothing() {
    let mut r = room();
    let e = r.entry();
    r.page(LATEST, OK, r#"{"tag_name":"v1.0.0"}"#);
    r.shop.latest(&e).unwrap();
    r.shop.later = FRESH;
    r.asked();
    assert_eq!(r.latest(&e), "v1.0.0");
    assert_eq!(r.asked(), [format!("{LATEST} \"one\"")]);
    assert_eq!(r.latest(&e), "v1.0.0");
    assert!(r.asked().is_empty(), "the new time was not saved");
    assert_eq!(r.shop.catalog().unwrap().entries.len(), 1);
}

#[test]
fn offline_shows_the_last() {
    let mut r = room();
    let e = r.entry();
    r.shop.latest(&e).unwrap();
    r.pages.lock().unwrap().clear();
    r.shop.later = FRESH + 5;
    let known = r.shop.latest(&e).unwrap();
    assert!(known.version == "v1.0.0" && known.old.is_some());
    r.asked();
    let missing = Entry::default();
    let got = r.shop.versions(&[e.clone(), missing], Some("no net"));
    assert!(got[0].as_ref().unwrap().old.as_deref() == Some("no net") && got[1].is_err());
    assert!(r.asked().is_empty(), "nobody is asked");
    let c = r.shop.catalog().unwrap();
    let (age, why) = c.old.unwrap();
    assert!((FRESH + 5..FRESH + 60).contains(&age) && !why.is_empty());
    assert_eq!(c.entries.len(), 1);
    assert!(r.shop.latest_now(&e).is_err());
    // and with nothing saved
    let new = Shop::new(&r.path.join("new"), &r.shop.address);
    assert!(new.catalog().is_err() && new.latest(&e).is_err());
}

#[test]
fn a_page_that_is_no_json_does_not_reach_the_cache() {
    let mut r = room();
    let e = r.entry();
    r.shop.latest(&e).unwrap();
    r.shop.later = FRESH;
    for path in ["/catalog.json", LATEST] {
        r.page(path, "200 OK", "<html>Welcome to the hotel</html>");
    }
    assert!(r.shop.catalog().unwrap().old.is_some());
    for page in ["<html>", "{}"] {
        r.page(LATEST, "200 OK", page);
        let known = r.shop.latest(&e).unwrap();
        assert!(known.version == "v1.0.0" && known.old.is_some(), "{page}");
    }
    let saved = std::fs::read_to_string(r.path.join("catalog-cache.json")).unwrap();
    assert!(!saved.contains("hotel"));
}

#[test]
fn the_age_is_that_of_the_last_answer() {
    let mut r = room();
    r.entry();
    r.shop.later = 1000;
    r.entry();
    assert!(r.asked().last().unwrap().ends_with(" \"one\""));
    r.pages.lock().unwrap().clear();
    r.shop.later = 1500;
    let (age, _) = r.shop.catalog().unwrap().old.unwrap();
    assert!((500..560).contains(&age), "{age}");
}

#[test]
fn a_saved_catalog_that_we_cannot_read_comes_again() {
    let r = room();
    r.entry();
    let file = r.path.join("catalog-cache.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    let other = saved.replace("catalog_version", "something_else");
    assert_ne!(saved, other);
    std::fs::write(&file, other).unwrap();
    assert!(r.shop.catalog().unwrap().old.is_none());
}

#[test]
fn a_damaged_cache_is_no_cache() {
    let r = room();
    std::fs::write(r.path.join("catalog-cache.json"), "{\"a\":").unwrap();
    let e = r.entry();
    assert_eq!(r.latest(&e), "v1.0.0");
}

#[test]
fn too_many_requests_is_said() {
    let r = room();
    let e = r.entry();
    let head = "403 Forbidden\r\nx-ratelimit-remaining: 0\r\nx-ratelimit-reset: 1";
    r.page(LATEST, head, "");
    let why = r.shop.latest(&e).unwrap_err();
    assert!(why.contains("Try again in 1 minutes"), "{why}");
}

#[test]
fn versions_keep_their_order() {
    let r = room();
    let missing = Entry {
        repo: "x/none".into(),
        ..r.entry()
    };
    let got = r
        .shop
        .versions(&[missing.clone(), r.entry(), missing], None);
    assert!(got[0].is_err() && got[2].is_err());
    assert_eq!(got[1].as_ref().unwrap().version, "v1.0.0");
}

#[test]
fn a_good_download_is_compared() {
    let r = room();
    let got = r.fetch().unwrap();
    assert_eq!((got.version.as_str(), got.compared), ("v1.0.0", true));
    assert_eq!(std::fs::read(r.path.join("new.tgz")).unwrap(), b"abc");
}

#[test]
fn a_bad_download_is_refused() {
    let r = room();
    r.release("v1.0.0", &HASH.replace('b', "c"), 3);
    let why = r.fetch().unwrap_err();
    assert!(why.contains("hash"), "{why}");
    // less than promised: by the server, or by GitHub
    r.release("v1.0.0", HASH, 3);
    r.page("/a.tgz", "200 OK\r\ncontent-length: 9", "abc");
    assert!(r.fetch().is_err());
    r.release("v1.0.0", HASH, 9);
    r.page("/a.tgz", OK, "abc");
    let why = r.fetch().unwrap_err();
    assert!(why.contains("cut off"), "{why}");
    r.page("/a.tgz", "500 Oh", "abc");
    assert!(r.fetch().unwrap_err().contains("500"));
    r.page(LATEST, "200 OK", r#"{"tag_name":"v1","assets":[]}"#);
    assert!(r.fetch().unwrap_err().contains("no file"));
}

#[test]
fn too_large_is_refused() {
    let r = room();
    let to = &mut Vec::new();
    let web = &r.shop.web;
    let address = format!("{}/a.tgz", r.host);
    assert_eq!(web.file(&address, to, 3).unwrap().bytes, 3);
    assert!(web.file(&address, to, 2).is_err());
    // nobody says how much comes
    let parts = "200 OK\r\ntransfer-encoding: chunked\r\nx: content-length";
    r.page("/a.tgz", parts, "3\r\nabc\r\n0\r\n\r\n");
    assert_eq!(web.file(&address, to, 3).unwrap().bytes, 3);
    assert!(web.file(&address, to, 2).is_err());
}

#[test]
fn http_is_refused() {
    for good in [
        "http://127.0.0.1",
        "http://127.0.0.1:80/a",
        "http://127.0.0.1/",
    ] {
        assert!(local(good), "{good}");
    }
    for bad in [
        "http://127.0.0.1.evil.com/",
        "http://127.0.0.1@evil.com/",
        "http://127.0.0.1:80@evil.com/",
        "http://x/",
        "https://127.0.0.1/",
    ] {
        assert!(!local(bad), "{bad}");
    }
    let r = room();
    // of a catalog on the internet: also not on this computer
    let far = Web::new(CATALOG);
    assert!(far.text(&r.shop.address, None).is_err());
    assert!(r.asked().is_empty());
    assert!(r.shop.web.text("http://example.com/", None).is_err());
    let away = "302 Found\r\nlocation: http://localhost:1/";
    r.page("/away", away, "");
    let gone = r.shop.web.text(&format!("{}/away", r.host), None);
    assert!(
        gone.is_err_and(|why| !why.contains("refused")),
        "it went there"
    );
}

#[test]
fn a_newer_app() {
    let r = room();
    let ask = |current| {
        let new = r.shop.newer_app(current).unwrap();
        new.map(|n| format!("{} {}", n.version, n.address))
    };
    assert_eq!(ask("0.1.0"), None, "no release yet");
    let list = r#"[
        {"tag_name":"v0.1.5-alpha","html_url":"a"},
        {"tag_name":"v0.2.0-beta","html_url":"b"},
        {"tag_name":"v0.3.0","html_url":"c","draft":true},
        {"tag_name":"v0.1.9","html_url":"d"},
        {"tag_name":"no-version","html_url":"e"}]"#;
    r.page(&format!("/repos/{APP}/releases?per_page=30"), OK, list);
    assert_eq!(ask("0.1.5-alpha").unwrap(), "v0.2.0-beta b");
    assert_eq!(ask("0.1.0").unwrap(), "v0.1.9 d");
    assert_eq!(ask("0.2.0-beta"), None);
    assert_eq!(ask("0.2.0"), None);
}

/// With the real GitHub: cargo test -p push-catalog -- --ignored
#[test]
#[ignore = "needs the internet"]
fn the_real_one() {
    let r = room();
    let web = Web::new(CATALOG);
    let knobs = "https://api.github.com/repos/federico-pepe/pta-module-knobs/releases/latest";
    let Answer::New { text, etag } = web.text(knobs, None).unwrap() else {
        panic!()
    };
    assert!(etag.is_some());
    let d = inside(&text, described).unwrap();
    let to = &mut Vec::new();
    let got = web.file(&d.assets[0].address, to, DOWNLOAD.0).unwrap();
    assert_eq!(Some(got.sha256), d.assets[0].sha256);
    assert!(web.text("https://expired.badssl.com/", None).is_err());
    drop(r);
}
