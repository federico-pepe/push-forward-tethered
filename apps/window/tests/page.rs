//! The page and the app must fit together: nothing else compares them.

use std::collections::BTreeSet;
use std::path::Path;

fn read(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    std::fs::read_to_string(path).unwrap()
}

/// All words that stand between `before` and `after`.
fn between(text: &str, before: &str, after: &str) -> BTreeSet<String> {
    let parts = text.split(before).skip(1);
    parts
        .map(|p| p.split(after).next().unwrap().trim().to_owned())
        .collect()
}

#[test]
fn each_call_of_the_page_is_a_command() {
    let called = between(&read("page/calls.js"), "invoke(\"", "\"");
    let commands = read("src/commands.rs");
    let list = between(&commands, "generate_handler![", "]").pop_first();
    let list = list.unwrap();
    let list: BTreeSet<String> = list.split(',').map(|w| w.trim().to_owned()).collect();
    let written = between(&commands, "#[tauri::command]\nasync fn ", "(");
    assert_eq!(called, list);
    assert_eq!(called, written);
    assert!(called.len() > 15);
}

#[test]
fn the_page_uses_only_calls_that_are_there() {
    let made = between(&read("page/calls.js"), "export const ", " =");
    let used = read("page/app.js");
    let mut names = BTreeSet::new();
    let mut before = ' ';
    for part in used.split("app.") {
        // not new_app
        let ours = !before.is_alphanumeric() && before != '_';
        before = part.chars().last().unwrap_or(' ');
        if !ours || std::ptr::eq(part.as_ptr(), used.as_ptr()) {
            continue;
        }
        let name: String = part.chars().take_while(|c| c.is_alphanumeric()).collect();
        names.insert(name);
    }
    names.remove("picture"); // a function
    let missing: Vec<_> = names.difference(&made).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn who_we_are_is_in_the_window_and_in_the_settings() {
    let page = read("page/index.html");
    assert_eq!(page.matches("class=\"about\"").count(), 2);
    let settings = page.split("id=\"settings\"").nth(1).unwrap();
    let settings = settings.split("</dialog>").next().unwrap();
    assert!(settings.contains("class=\"about\""));
    let not_ableton = "This project is not approved, endorsed or supported by Ableton.";
    let script = read("page/app.js");
    let readme = read("../../README.md");
    for text in [
        not_ableton,
        "https://github.com/federico-pepe/push-forward-tethered",
        "https://discord.gg/8y6aYxy9nU",
    ] {
        assert!(script.contains(text), "app.js: {text}");
        assert!(readme.contains(text), "README.md: {text}");
    }
}

#[test]
fn nothing_from_outside_gets_in() {
    for file in [
        "page/index.html",
        "page/app.js",
        "page/calls.js",
        "page/style.css",
    ] {
        let text = read(file);
        for bad in [
            "innerHTML",
            "outerHTML",
            "insertAdjacent",
            "eval(",
            "style=\"",
            "onclick=\"",
        ] {
            assert!(!text.contains(bad), "{file}: {bad}");
        }
        let addresses = between(&text, "http", "\"");
        let good =
            |a: &String| a.starts_with("s://github.com/") || a == "s://discord.gg/8y6aYxy9nU";
        assert!(addresses.iter().all(good), "{file}: {addresses:?}");
        assert!(
            file.ends_with("calls.js") || !text.contains("__TAURI__"),
            "{file}"
        );
    }
    let settings = read("tauri.conf.json");
    assert!(settings.contains("default-src 'self'"));
}
