//! `catalog`, `install ID`, `update` and `version --check`.

use crate::{Done, VERSION, left_out, reserved, show};
use push_catalog::{CATALOG, Catalog, Entry, Known, Shop, newer, same};
use push_host::folder::Folder;
use push_host::install::{Addon, install_wanted, installed};
use std::path::{Path, PathBuf};

fn shop(folder: &Folder, address: Option<&str>) -> Shop {
    Shop::new(folder.path(), address.unwrap_or(CATALOG))
}

/// With what is wrong in it, and how old it is.
fn open(shop: &Shop) -> Result<Catalog, String> {
    let catalog = shop.catalog()?;
    if let Some((age, why)) = &catalog.old {
        show(&format!("The catalog of {} ago: {why}", time(*age)));
    }
    for why in &catalog.left_out {
        show(&format!("Not usable: {why}"));
    }
    Ok(catalog)
}

/// With each reason why we could not ask, once.
fn versions(
    shop: &Shop,
    catalog: &Catalog,
    entries: &[Entry],
) -> (Vec<Result<Known, String>>, bool) {
    let offline = catalog.old.as_ref().map(|(_, why)| why.as_str());
    let all = shop.versions(entries, offline);
    let mut said: Vec<&str> = offline.into_iter().collect();
    for known in &all {
        let why = match known {
            Ok(known) => known.old.as_deref(),
            Err(why) => Some(why.as_str()),
        };
        if let Some(why) = why.filter(|w| !said.contains(w)) {
            show(&format!("Not up to date: {why}"));
            said.push(why);
        }
    }
    let unsure = !said.is_empty();
    (all, unsure)
}

/// Text of the catalog: more lines would look like ours.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn time(seconds: u64) -> String {
    match seconds / 60 {
        0 => "a moment".into(),
        m @ 1..120 => format!("{m} minutes"),
        m if m < 48 * 60 => format!("{} hours", m / 60),
        m => format!("{} days", m / 60 / 24),
    }
}

fn is_reserved(id: &str) -> bool {
    reserved().iter().any(|r| r.eq_ignore_ascii_case(id))
}

fn ours(folder: &Folder) -> Vec<Addon> {
    installed(folder, &reserved()).0
}

pub fn list(folder: &Folder, address: Option<&str>) -> Done {
    let shop = shop(folder, address);
    let catalog = open(&shop)?;
    let here = ours(folder);
    let wide = catalog.entries.iter().map(|e| e.id.len()).max();
    let wide = wide.unwrap_or(0);
    let (versions, _) = versions(&shop, &catalog, &catalog.entries);
    for (e, version) in catalog.entries.iter().zip(versions) {
        let version = version.map_or_else(|_| "no version".into(), |k| k.version);
        let note = match here.iter().find(|a| a.manifest.id == e.id) {
            _ if is_reserved(&e.id) => "  (not usable: the app has a module with this id)".into(),
            Some(a) => state(&a.manifest.version, &version),
            None => String::new(),
        };
        let name = one_line(&e.name);
        show(&format!("{:wide$}  {name} {version}{note}", e.id));
        for line in [one_line(&e.description), one_line(&e.homepage)] {
            if !line.is_empty() {
                show(&format!("{:wide$}  {line}", ""));
            }
        }
    }
    show("To get one: push-forward-tethered install ADD-ON");
    Ok(())
}

/// Of an installed one.
fn state(here: &str, there: &str) -> String {
    match newer(there, here) {
        Some(true) => format!("  (installed: {here}, there is an update)"),
        Some(false) => "  (installed)".into(),
        None if same(there, here) => "  (installed)".into(),
        None => format!("  (installed: {here})"),
    }
}

pub fn install(folder: &Folder, address: Option<&str>, id: &str, replace: bool) -> Done {
    if !replace && ours(folder).iter().any(|a| a.manifest.id == id) {
        return Err(format!("{id} is installed already. For a newer one: update {id}").into());
    }
    let shop = shop(folder, address);
    let catalog = open(&shop)?;
    let entry = find(&catalog, id)?;
    get(folder, &shop, entry, replace)
}

fn find<'a>(catalog: &'a Catalog, id: &str) -> Result<&'a Entry, String> {
    if is_reserved(id) {
        return Err(format!("{id} is a part of the app: run {id}"));
    }
    let none = || format!("the catalog has no {id:?}, and there is no folder of this name");
    catalog.find(id).ok_or_else(none)
}

/// The download. It goes away in each case.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn get(folder: &Folder, shop: &Shop, entry: &Entry, replace: bool) -> Done {
    let name = format!("push-forward-tethered-{}.tar.gz", std::process::id());
    let part = Part(std::env::temp_dir().join(name));
    let _ = std::fs::remove_file(&part.0);
    let release = shop.fetch(entry, Path::new(&part.0))?;
    let done = install_wanted(folder, &part.0, replace, &reserved(), &entry.id)?;
    left_out(&done.left_out);
    let m = done.manifest;
    show(&format!(
        "{} {} is installed: run {}",
        m.name, m.version, m.id
    ));
    if newer(&release.version, &m.version) != Some(false) && !same(&release.version, &m.version) {
        show(&format!(
            "The release is called {}, but the add-on says {}. Tell its author: update will show it again",
            release.version, m.version
        ));
    }
    if let Some(old) = done.old {
        show(&format!("The version before is in {}", old.display()));
    }
    show(match release.compared {
        true => {
            "The file is the one on GitHub. We do not check what an add-on does: you trust its author"
        }
        false => {
            "GitHub has no hash for this file, so we could not compare it. You trust its author"
        }
    });
    Ok(())
}

pub fn update(folder: &Folder, address: Option<&str>, id: Option<&str>) -> Done {
    let here = ours(folder);
    let shop = shop(folder, address);
    let Some(id) = id else {
        return updates(&open(&shop)?, &shop, &here);
    };
    let Some(addon) = here.iter().find(|a| a.manifest.id == id) else {
        return Err(format!("no installed add-on is called {id:?}").into());
    };
    let catalog = open(&shop)?;
    let entry = find(&catalog, id)?;
    let (have, there) = (&addon.manifest.version, shop.latest_now(entry)?);
    if newer(&there, have) == Some(false) || same(&there, have) {
        show(&format!(
            "{id} {have} is the newest: the catalog has {there}"
        ));
        return Ok(());
    }
    get(folder, &shop, entry, true)
}

/// Changes nothing.
fn updates(catalog: &Catalog, shop: &Shop, here: &[Addon]) -> Done {
    let of = |a: &Addon| catalog.find(&a.manifest.id).cloned();
    let known: Vec<(&Addon, Entry)> = here.iter().filter_map(|a| Some((a, of(a)?))).collect();
    let entries: Vec<Entry> = known.iter().map(|k| k.1.clone()).collect();
    let mut some = false;
    let (versions, unsure) = versions(shop, catalog, &entries);
    for ((addon, e), there) in known.iter().zip(versions) {
        let have = &addon.manifest.version;
        let line = match there {
            // `versions` said why
            Err(_) => continue,
            Ok(Known { version: there, .. }) => match newer(&there, have) {
                Some(false) => continue,
                Some(true) => format!("{}: {there} is there, you have {have}", e.id),
                None if same(&there, have) => continue,
                None => format!("{}: the catalog has {there}, you have {have}", e.id),
            },
        };
        some = true;
        show(&line);
    }
    show(match (some, known.is_empty()) {
        (true, _) => "To get one: push-forward-tethered update ADD-ON",
        (_, true) => "No add-on from the catalog is installed",
        _ if unsure => "We know of no newer version, but we could not ask for all",
        _ => "All add-ons from the catalog are up to date",
    });
    Ok(())
}

pub fn newer_app(folder: &Folder, address: Option<&str>) -> Done {
    match shop(folder, address).newer_app(VERSION)? {
        Some(new) => show(&format!("There is {}: {}", new.version, new.address)),
        None => show("There is no newer release"),
    }
    Ok(())
}
