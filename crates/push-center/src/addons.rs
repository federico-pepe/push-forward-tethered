//! Add-ons come and go, one at a time. One that runs stays as it is.

use crate::center::{Center, Shared};
use crate::views::NewApp;
use push_catalog::{Catalog, Entry, Shop, newer, same};
use push_host::install::{install_if, uninstall};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Id in the catalog.
    Catalog(String),
    /// A folder, or a `.tar.gz` or `.tgz`.
    Path(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Installed {
        id: String,
        name: String,
        version: String,
        /// What the user must know.
        notes: Vec<String>,
    },
    /// It is there already. Ask the user, then again with `replace`.
    There { id: String },
}

/// The catalog as the user sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub addons: Vec<ShelfAddon>,
    /// How old it is, and what is wrong in it.
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ShelfAddon {
    pub id: String,
    pub name: String,
    pub description: String,
    /// What the user must install first. Mostly empty.
    pub needs: String,
    pub author: String,
    pub homepage: String,
    pub version: Option<String>,
    /// The version that is installed.
    pub installed: Option<String>,
    pub newer: bool,
}

/// While it lives, no other change starts.
struct Change<'a>(&'a Shared);

impl<'a> Change<'a> {
    fn begin(shared: &'a Shared) -> Result<Change<'a>, String> {
        let mut inner = shared.lock();
        if inner.changing.is_some() {
            return Err("another add-on is just being changed".into());
        }
        inner.changing = Some(None);
        shared.changed(inner);
        Ok(Change(shared))
    }

    /// From here on nobody can start it.
    fn take(&self, id: &str) -> Result<(), String> {
        let mut inner = self.0.lock();
        if inner.closing {
            return Err("the app ends".into());
        }
        if let Some(push) = inner.runs_on(id) {
            return Err(format!("{id} runs on {push}. Stop it there first"));
        }
        inner.changing = Some(Some(id.into()));
        Ok(())
    }
}

impl Drop for Change<'_> {
    fn drop(&mut self) {
        self.0.read_addons();
        let mut inner = self.0.lock();
        inner.changing = None;
        self.0.changed(inner);
    }
}

fn versions(shop: &Shop, catalog: &Catalog, entries: &[Entry]) -> Vec<Option<String>> {
    let offline = catalog.old.as_ref().map(|(_, why)| why.as_str());
    let all = shop.versions(entries, offline).into_iter();
    all.map(|known| Some(known.ok()?.version)).collect()
}

/// Is `there` something else than `have`, and not older?
fn is_update(there: &str, have: &str) -> bool {
    newer(there, have).unwrap_or(!same(there, have))
}

/// Of the catalog: one line, and not a long one.
fn plain(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(300).collect()
}

/// All of these ask the internet or write files: not on the thread of a window.
impl Center {
    fn catalog(&self) -> Result<(Shop, Catalog), String> {
        let options = &self.shared.options;
        let shop = Shop::new(options.folder.path(), &options.catalog);
        let catalog = shop.catalog()?;
        Ok((shop, catalog))
    }

    pub fn shop(&self) -> Result<Shelf, String> {
        let (shop, catalog) = self.catalog()?;
        let reserved = self.shared.reserved();
        let ours = |id: &str| reserved.iter().any(|r| r.eq_ignore_ascii_case(id));
        let mut notes = catalog.left_out.clone();
        if let Some((age, why)) = &catalog.old {
            let hours = age.div_ceil(3600);
            notes.insert(0, format!("This is the list of {hours} hours ago: {why}"));
        }
        let mut addons = Vec::new();
        let all = versions(&shop, &catalog, &catalog.entries);
        let here = self.shared.lock().addons.clone();
        for (e, version) in catalog.entries.iter().zip(all) {
            if ours(&e.id) {
                continue;
            }
            let have = here.iter().find(|a| a.id == e.id);
            let have = have.map(|a| a.version.clone());
            let both = version.as_deref().zip(have.as_deref());
            addons.push(ShelfAddon {
                id: e.id.clone(),
                name: plain(&e.name),
                description: plain(&e.description),
                needs: plain(&e.needs),
                author: plain(&e.author),
                homepage: plain(&e.homepage),
                newer: both.is_some_and(|(there, have)| is_update(there, have)),
                version,
                installed: have,
            });
        }
        let updates = addons.iter().filter(|a| a.newer);
        let updates = updates.filter_map(|a| Some((a.id.clone(), a.version.clone()?)));
        let updates = updates.collect();
        let mut inner = self.shared.lock();
        inner.updates = updates;
        self.shared.changed(inner);
        Ok(Shelf { addons, notes })
    }

    pub fn install(&self, source: Source, replace: bool) -> Result<Outcome, String> {
        let change = Change::begin(&self.shared)?;
        let folder = &self.shared.options.folder;
        let reserved = self.shared.reserved();
        let there = RefCell::new(None);
        let allow = |id: &str| {
            if !replace && folder.addons().join(id).exists() {
                *there.borrow_mut() = Some(id.to_owned());
                return Err(format!("{id} is installed already"));
            }
            change.take(id)
        };
        let mut notes = Vec::new();
        let done = match &source {
            Source::Path(path) => install_if(folder, path, replace, &reserved, None, &allow),
            Source::Catalog(id) => allow(id).and_then(|()| {
                let (shop, catalog) = self.catalog()?;
                let none = || format!("the catalog has no {id:?}");
                let entry = catalog.find(id).ok_or_else(none)?;
                let got = push_catalog::get(folder, &shop, entry, replace, &reserved)?;
                notes = got.notes();
                Ok(got.done)
            }),
        };
        let done = match (done, there.into_inner()) {
            (_, Some(id)) => return Ok(Outcome::There { id }),
            (done, None) => done?,
        };
        notes.extend(done.left_out.iter().map(|l| format!("Left out: {l}")));
        if let Some(old) = &done.old {
            notes.push(format!("The version before is in {}", old.display()));
        }
        let m = done.manifest;
        let line = format!("{} {} is installed", m.name, m.version);
        for line in [&line].into_iter().chain(&notes) {
            self.shared.log.add(line.clone());
        }
        self.shared.lock().updates.remove(&m.id);
        Ok(Outcome::Installed {
            id: m.id,
            name: m.name,
            version: m.version,
            notes,
        })
    }

    /// Gives the place where it is now.
    pub fn uninstall(&self, id: &str) -> Result<PathBuf, String> {
        let change = Change::begin(&self.shared)?;
        change.take(id)?;
        let to = uninstall(&self.shared.options.folder, id)?;
        let line = format!("{id} is no longer installed. It is in {}", to.display());
        self.shared.log.add(line);
        Ok(to)
    }

    /// For the start of the app: newer add-ons and a newer app. Asks nobody if the user does not want it.
    /// Without internet it says nothing.
    pub fn check(&self) {
        let inner = self.shared.lock();
        let (wanted, some) = (inner.settings.check, !inner.addons.is_empty());
        drop(inner);
        if !wanted {
            return;
        }
        let options = &self.shared.options;
        let shop = Shop::new(options.folder.path(), &options.catalog);
        if let Ok(Some(new)) = shop.newer_app(&options.version) {
            let mut inner = self.shared.lock();
            inner.new_app = Some(NewApp {
                version: new.version,
                address: new.address,
            });
            self.shared.changed(inner);
        }
        if some {
            let _ = self.updates();
        }
    }

    /// Only of installed ones: GitHub does not answer often in an hour.
    fn updates(&self) -> Result<(), String> {
        let (shop, catalog) = self.catalog()?;
        let here = self.shared.lock().addons.clone();
        let known = here.iter().filter_map(|a| Some((a, catalog.find(&a.id)?)));
        let known: Vec<_> = known.collect();
        let entries: Vec<Entry> = known.iter().map(|(_, e)| (*e).clone()).collect();
        let all = versions(&shop, &catalog, &entries);
        let newer = known.iter().zip(all).filter_map(|((a, _), there)| {
            let there = there?;
            is_update(&there, &a.version).then(|| (a.id.clone(), there))
        });
        let mut newer: HashMap<_, _> = newer.collect();
        let mut inner = self.shared.lock();
        // the user can have updated one while we asked
        newer.retain(|id, there| {
            let mut now = inner.addons.iter();
            now.any(|a| a.id == *id && is_update(there, &a.version))
        });
        inner.updates = newer;
        self.shared.changed(inner);
        Ok(())
    }
}
