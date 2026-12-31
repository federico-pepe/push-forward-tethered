//! The commands for the catalog: the real program, with a catalog and a GitHub on this computer.

use flate2::{Compression, write::GzEncoder};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

type Pages = Arc<Mutex<HashMap<String, Vec<u8>>>>;

struct Room {
    path: PathBuf,
    host: String,
    pages: Pages,
}

fn archive(id: &str, version: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let text = format!(r#"{{"id":"{id}","name":"N","version":"{version}","exec":"x"}}"#);
    let mut head = tar::Header::new_gnu();
    head.set_size(text.len() as u64);
    head.set_mode(0o644);
    tar.append_data(&mut head, "manifest.json", text.as_bytes())
        .unwrap();
    tar.into_inner().unwrap().finish().unwrap()
}

fn room() -> Room {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("push-cli-shop-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("http://{}", door.local_addr().unwrap());
    let pages = Pages::default();
    let from = pages.clone();
    std::thread::spawn(move || {
        for guest in door.incoming() {
            let mut guest = guest.unwrap();
            let mut lines = BufReader::new(guest.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            lines
                .map_while(Result::ok)
                .take_while(|l| !l.is_empty())
                .for_each(drop);
            let path = first.split(' ').nth(1).unwrap();
            let page = from.lock().unwrap().get(path).cloned();
            let status = page.as_ref().map_or("404 Not Found", |_| "200 OK");
            let body = page.unwrap_or_default();
            let _ = write!(
                guest,
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = guest.write_all(&body);
        }
    });
    let r = Room { path, host, pages };
    let entry = |id: &str| {
        format!(
            r#"{{"id":"{id}","name":"N","needs":"Python 3","github_repo":"x/{id}","asset_name":"{id}.tgz"}}"#
        )
    };
    let entries = [entry("a"), entry("b"), entry("seq")].join(",");
    let list = format!(r#"{{"catalog_version":1,"entries":[{entries}]}}"#);
    r.page("/c.json", list.as_bytes());
    r.release("a", "v1.0.0", &archive("a", "1.0.0"));
    r
}

impl Room {
    fn page(&self, path: &str, body: &[u8]) {
        self.pages.lock().unwrap().insert(path.into(), body.into());
    }

    fn release(&self, id: &str, tag: &str, file: &[u8]) {
        let body = format!(
            r#"{{"tag_name":"{tag}","assets":[{{"name":"{id}.tgz","size":{},
            "browser_download_url":"{}/{id}.tgz"}}]}}"#,
            file.len(),
            self.host
        );
        self.page(&format!("/repos/x/{id}/releases/latest"), body.as_bytes());
        self.page(&format!("/{id}.tgz"), file);
    }

    /// Did it work, and all that it said.
    fn run(&self, words: &str) -> (bool, String) {
        let done = Command::new(env!("CARGO_BIN_EXE_push-forward-tethered"))
            .args(words.split(' '))
            .arg("--folder")
            .arg(self.path.join("f"))
            .args(["--catalog", &format!("{}/c.json", self.host)])
            .current_dir(&self.path)
            .output()
            .unwrap();
        let all = [done.stdout, done.stderr].concat();
        (done.status.success(), String::from_utf8(all).unwrap())
    }

    fn good(&self, words: &str) -> String {
        let (good, said) = self.run(words);
        assert!(good, "{words}: {said}");
        said
    }

    fn bad(&self, words: &str) -> String {
        let (good, said) = self.run(words);
        assert!(!good, "{words}: {said}");
        said
    }

    fn addon(&self, file: &str) -> PathBuf {
        self.path.join("f/installed-modules/a").join(file)
    }

    fn manifest(&self) -> String {
        std::fs::read_to_string(self.addon("manifest.json")).unwrap()
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn installs_and_updates() {
    let r = room();
    let said = r.good("catalog");
    assert!(said.contains("a    N v1.0.0\n"), "{said}");
    assert!(said.contains("not usable"), "seq is ours: {said}");
    assert!(said.contains(" Needs Python 3\n"), "{said}");
    assert!(r.good("update").contains("No add-on from the catalog"));
    let said = r.good("install a");
    assert!(said.contains("run a") && !said.contains("Tell its author"));
    assert!(r.good("catalog").contains("v1.0.0  (installed)"));
    assert!(r.bad("install a").contains("update a"));
    assert!(r.good("update a").contains("is the newest"));
    assert!(r.good("update").contains("up to date"));

    std::fs::write(r.addon("work.json"), "mine").unwrap();
    r.release("a", "v1.1.0", &archive("a", "1.1.0"));
    r.good("update a");
    assert!(r.manifest().contains("1.1.0"));
    let work = std::fs::read_to_string(r.addon("work.json")).unwrap();
    assert_eq!(work, "mine");
    assert!(r.path.join("f/old-add-ons/a-1/manifest.json").is_file());
}

#[test]
fn update_without_a_name_changes_nothing() {
    let r = room();
    r.good("install a");
    r.release("a", "v2.0.0", &archive("a", "2.0.0"));
    // the version is known for 6 hours
    std::fs::remove_file(r.path.join("f/catalog-cache.json")).unwrap();
    let said = r.good("update");
    assert!(said.contains("v2.0.0 is there, you have 1.0.0"), "{said}");
    assert!(r.manifest().contains("1.0.0"));
}

#[test]
fn an_update_that_fails_leaves_the_old_one() {
    let r = room();
    r.good("install a");
    let whole = archive("a", "2.0.0");
    for wrong in [&whole[..60], b"<html>", &archive("b", "2.0.0")] {
        r.release("a", "v2.0.0", wrong);
        r.bad("update a");
        assert!(r.manifest().contains("1.0.0"));
    }
    r.pages.lock().unwrap().clear();
    r.bad("update a");
    assert!(r.manifest().contains("1.0.0"));
    assert!(!r.path.join("f/old-add-ons").exists());
}

#[test]
fn a_newer_one_that_is_installed_stays() {
    let r = room();
    r.release("a", "v3.0.0", &archive("a", "3.0.0"));
    r.good("install a");
    r.release("a", "v2.0.0", &archive("a", "2.0.0"));
    assert!(r.good("update a").contains("is the newest"));
    assert!(r.good("update").contains("up to date"));
    assert!(r.manifest().contains("3.0.0"));
}

#[test]
fn a_folder_comes_before_the_catalog() {
    let r = room();
    std::fs::create_dir(r.path.join("a")).unwrap();
    let text = r#"{"id":"a","name":"N","version":"0.0.1","exec":"x"}"#;
    std::fs::write(r.path.join("a/manifest.json"), text).unwrap();
    r.good("install a");
    assert!(r.manifest().contains("0.0.1"));
}

#[test]
fn what_is_not_there_is_said() {
    let r = room();
    assert!(r.bad("install nothing").contains("the catalog has no"));
    assert!(r.bad("install b").contains("no release"));
    assert!(r.bad("install seq").contains("a part of the app"));
    assert!(r.bad("update b").contains("no installed add-on"));
    assert!(r.good("version --check").contains("no newer release"));
}

#[test]
fn a_version_of_two_parts_is_installed_once() {
    let r = room();
    r.release("a", "v1.0", &archive("a", "1.0"));
    assert!(!r.good("install a").contains("Tell its author"));
    assert!(r.good("catalog").contains("v1.0  (installed)"));
    assert!(r.good("update").contains("up to date"));
    assert!(r.good("update a").contains("is the newest"));
    assert!(!r.path.join("f/old-add-ons").exists());
}

#[test]
fn update_does_not_say_up_to_date_if_it_could_not_ask() {
    let r = room();
    r.good("install a");
    let file = r.path.join("f/catalog-cache.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    let at = saved.rfind("\"at\":").unwrap();
    assert!(saved[..at].contains("releases/latest"), "{saved}");
    std::fs::write(&file, format!("{}\"at\":1}}}}", &saved[..at])).unwrap();
    r.pages.lock().unwrap().remove("/repos/x/a/releases/latest");
    let said = r.good("update");
    assert!(said.contains("could not ask"), "{said}");
    assert_eq!(said.matches("no release").count(), 1, "{said}");
    assert!(r.good("catalog").contains("x/b has no release"));
}
