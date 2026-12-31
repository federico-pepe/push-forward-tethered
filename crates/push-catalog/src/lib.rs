//! The catalog of add-ons: what there is, which version is the newest, and the download. Also: is there
//! a newer app? Only this crate uses the internet, and only when the user asks.
//!
//! The catalog holds no files. It names a repo on GitHub and a file of its newest release. We compare
//! the download with the hash that GitHub has for it: that finds a damaged file, not a bad author.
#![forbid(unsafe_code)]

mod cache;
mod get;
mod version;
mod web;

pub use get::{Got, get};
pub use version::{newer, same};

use cache::{Cache, Record};
use push_frame::json::{Bad, Reader, object};
use push_host::manifest::good_id;
use std::fs::File;
use std::path::Path;
use std::thread;
use web::{Answer, DOWNLOAD, Web, local, now};

/// The usual catalog.
pub const CATALOG: &str = "https://raw.githubusercontent.com/federico-pepe/push-forward-tethered/main/catalog/catalog.json";
const GITHUB: &str = "https://api.github.com";
const APP: &str = "federico-pepe/push-forward-tethered";
/// So long we do not ask GitHub again: it allows 60 requests an hour.
const FRESH: u64 = 6 * 60 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
    /// What the user must install first, for example `Node.js`. Text only.
    pub needs: String,
    pub author: String,
    pub homepage: String,
    /// On GitHub: `owner/name`.
    pub repo: String,
    /// File of the release.
    pub asset: String,
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    /// Entries that cannot be used, and why.
    pub left_out: Vec<String>,
    /// We could not ask: this is from so many seconds ago, for this reason.
    pub old: Option<(u64, String)>,
}

/// The newest version of an add-on, as far as we know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub version: String,
    /// We could not ask, for this reason: there can be a newer one.
    pub old: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// False: GitHub has no hash for it, so nothing was compared.
    pub compared: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewApp {
    pub version: String,
    /// Its page.
    pub address: String,
}

/// `null` is no text.
fn text(r: &mut Reader) -> Result<String, Bad> {
    if r.null() {
        return Ok(String::new());
    }
    r.string()
}

fn good_repo(repo: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let good = |s: &str| !s.is_empty() && s.chars().all(plain) && !s.chars().all(|c| c == '.');
    let parts: Vec<&str> = repo.split('/').collect();
    parts.len() == 2 && parts.into_iter().all(good)
}

impl Entry {
    fn read(raw: &str) -> Result<Entry, String> {
        let mut e = Entry::default();
        let done = object(raw, |r, name| {
            let to = match name {
                "id" => &mut e.id,
                "name" => &mut e.name,
                "description" => &mut e.description,
                "needs" => &mut e.needs,
                "author" => &mut e.author,
                "homepage" => &mut e.homepage,
                "github_repo" => &mut e.repo,
                "asset_name" => &mut e.asset,
                _ => return r.skip().map(drop),
            };
            *to = text(r)?;
            Ok(())
        });
        done.map_err(|bad| bad.to_string())?;
        if !good_id(&e.id) {
            return Err(format!("{:?} is no good id", e.id));
        }
        if !good_repo(&e.repo) {
            return Err(format!("{}: {:?} is no repo", e.id, e.repo));
        }
        if e.asset.is_empty() {
            return Err(format!("{}: no asset_name", e.id));
        }
        if e.name.is_empty() {
            e.name.clone_from(&e.id);
        }
        Ok(e)
    }
}

impl Catalog {
    /// One bad entry does not hide the others.
    pub fn read(s: &str) -> Result<Catalog, String> {
        let (mut all, mut version) = (Catalog::default(), String::new());
        let done = object(s, |r, name| match name {
            "catalog_version" => {
                version = r.skip()?.to_owned();
                Ok(())
            }
            "entries" => r.array(|r| {
                match Entry::read(r.skip()?) {
                    Ok(e) if all.find(&e.id).is_some() => {
                        all.left_out.push(format!("{}: it is there twice", e.id));
                    }
                    Ok(e) => all.entries.push(e),
                    Err(why) => all.left_out.push(why),
                }
                Ok(())
            }),
            _ => r.skip().map(drop),
        });
        done.map_err(|bad| format!("this is no catalog: {bad}"))?;
        if version != "1" {
            return Err(format!(
                "this catalog has version {version:?}. A newer app can read it"
            ));
        }
        Ok(all)
    }

    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

#[derive(Default, Debug)]
struct Asset {
    name: String,
    address: String,
    size: Option<u64>,
    sha256: Option<String>,
}

/// As GitHub describes it.
#[derive(Default, Debug)]
struct Described {
    tag: String,
    page: String,
    draft: bool,
    assets: Vec<Asset>,
}

fn described(r: &mut Reader) -> Result<Described, Bad> {
    let mut d = Described::default();
    r.object(|r, name| {
        match name {
            "tag_name" => d.tag = text(r)?,
            "html_url" => d.page = text(r)?,
            "draft" => d.draft = r.yes()?,
            "assets" => r.array(|r| {
                let mut a = Asset::default();
                r.object(|r, name| {
                    match name {
                        "name" => a.name = text(r)?,
                        "browser_download_url" => a.address = text(r)?,
                        "size" => a.size = r.skip()?.parse().ok(),
                        "digest" => {
                            a.sha256 = text(r)?.strip_prefix("sha256:").map(str::to_lowercase);
                        }
                        _ => drop(r.skip()?),
                    }
                    Ok(())
                })?;
                d.assets.push(a);
                Ok(())
            })?,
            _ => drop(r.skip()?),
        }
        Ok(())
    })?;
    Ok(d)
}

/// `s` has no name around it, and the reader wants one.
fn inside<T>(s: &str, mut read: impl FnMut(&mut Reader) -> Result<T, Bad>) -> Result<T, String> {
    let (mut all, mut whole) = (String::from("{\"a\":"), None);
    all += s;
    all.push('}');
    let done = object(&all, |r, _| {
        whole = Some(read(r)?);
        Ok(())
    });
    let whole = done.ok().and(whole);
    whole.ok_or_else(|| "this is no answer of GitHub".into())
}

fn one_release(text: &str) -> Result<Described, String> {
    let d = inside(text, described)?;
    match d.tag.is_empty() {
        true => Err("this is no answer of GitHub".into()),
        false => Ok(d),
    }
}

pub struct Shop {
    web: Web,
    cache: Cache,
    address: String,
    api: String,
    /// So much later than now, for tests.
    later: u64,
}

impl Shop {
    /// `folder`: for the cache. `address`: of the catalog. A catalog on this computer has its GitHub
    /// there too.
    pub fn new(folder: &Path, address: &str) -> Shop {
        let host = address.split('/').take(3).collect::<Vec<_>>().join("/");
        Shop {
            web: Web::new(address),
            cache: Cache::new(folder),
            address: address.into(),
            api: if local(address) { host } else { GITHUB.into() },
            later: 0,
        }
    }

    fn now(&self) -> u64 {
        now() + self.later
    }

    /// Asks each time. If that fails, the last one, and `old` says so.
    pub fn catalog(&self) -> Result<Catalog, String> {
        let known = self.cache.get(&self.address);
        // one that we cannot read (another version of the app saved it): get it again
        let good = known.as_ref().filter(|k| Catalog::read(&k.value).is_ok());
        let etag = good.and_then(|k| k.etag.as_deref());
        let why = match self.web.text(&self.address, etag) {
            Ok(Answer::New { text, etag }) => match Catalog::read(&text) {
                Ok(catalog) => {
                    let (value, at) = (text, self.now());
                    self.cache.put(&self.address, Record { value, etag, at });
                    return Ok(catalog);
                }
                Err(why) => why,
            },
            Ok(Answer::Same) => match known.clone().map(|k| (Catalog::read(&k.value), k)) {
                Some((Ok(catalog), known)) => {
                    let at = self.now();
                    self.cache.put(&self.address, Record { at, ..known });
                    return Ok(catalog);
                }
                _ => "the saved catalog is damaged".into(),
            },
            Ok(Answer::Missing) => "there is no catalog at this address".into(),
            Err(why) => why,
        };
        let old = known.and_then(|k| Some((k.at, Catalog::read(&k.value).ok()?)));
        let Some((at, mut catalog)) = old else {
            return Err(format!("the catalog: {why}"));
        };
        catalog.old = Some((self.now().saturating_sub(at), why));
        Ok(catalog)
    }

    /// Its newest version. Not older than 6 hours, but without internet the last one we know.
    pub fn latest(&self, entry: &Entry) -> Result<Known, String> {
        self.look(entry, FRESH)
    }

    /// Asks in each case. An error if that fails.
    pub fn latest_now(&self, entry: &Entry) -> Result<String, String> {
        let known = self.look(entry, 0)?;
        known.old.map_or(Ok(known.version), Err)
    }

    fn place(&self, entry: &Entry) -> String {
        format!("{}/repos/{}/releases/latest", self.api, entry.repo)
    }

    fn look(&self, entry: &Entry, fresh: u64) -> Result<Known, String> {
        let address = self.place(entry);
        let known = self.cache.get(&address);
        let now = self.now();
        // a clock that was set back: ask
        let usable = |k: &&Record| now.checked_sub(k.at).is_some_and(|age| age < fresh);
        if let Some(k) = known.as_ref().filter(usable) {
            return Ok(Known {
                version: k.value.clone(),
                old: None,
            });
        }
        let etag = known.as_ref().and_then(|k| k.etag.as_deref());
        let record = match self.web.text(&address, etag) {
            Ok(Answer::New { text, etag }) => one_release(&text).map(|d| Record {
                value: d.tag,
                etag,
                at: now,
            }),
            Ok(Answer::Same) => Ok(Record {
                at: now,
                ..known.clone().unwrap_or_default()
            }),
            Ok(Answer::Missing) => Err(format!("{} has no release", entry.repo)),
            Err(why) => Err(why),
        };
        match (record, known) {
            (Ok(record), _) => {
                let version = record.value.clone();
                self.cache.put(&address, record);
                Ok(Known { version, old: None })
            }
            (Err(why), Some(known)) => Ok(Known {
                version: known.value,
                old: Some(why),
            }),
            (Err(why), None) => Err(why),
        }
    }

    /// [`Shop::latest`] of all, at the same time and in their order. `offline`: ask nobody, for this
    /// reason. Else the user waits for each 8 of them.
    pub fn versions(&self, entries: &[Entry], offline: Option<&str>) -> Vec<Result<Known, String>> {
        if let Some(why) = offline {
            let saved = |e| {
                let record = self.cache.get(&self.place(e)).ok_or(why)?;
                Ok(Known {
                    version: record.value,
                    old: Some(why.into()),
                })
            };
            return entries.iter().map(saved).collect();
        }
        let mut all = Vec::new();
        // not 100 connections for 100 entries
        for some in entries.chunks(8) {
            thread::scope(|s| {
                let asked: Vec<_> = some.iter().map(|e| s.spawn(|| self.latest(e))).collect();
                let failed = || Err("we could not ask".into());
                all.extend(
                    asked
                        .into_iter()
                        .map(|a| a.join().unwrap_or_else(|_| failed())),
                );
            });
        }
        all
    }

    /// Downloads its newest release into a new file. If this fails, delete the file.
    pub fn fetch(&self, entry: &Entry, to: &Path) -> Result<Release, String> {
        let address = self.place(entry);
        let (text, etag) = match self.web.text(&address, None)? {
            Answer::New { text, etag } => (text, etag),
            _ => return Err(format!("{} has no release", entry.repo)),
        };
        let release = one_release(&text)?;
        let version = release.tag;
        let asset = release.assets.into_iter().find(|a| a.name == entry.asset);
        let Some(asset) = asset else {
            return Err(format!(
                "{} {version} has no file {:?}",
                entry.repo, entry.asset
            ));
        };
        let mut file = File::create_new(to).map_err(|e| format!("{}: {e}", to.display()))?;
        let got = self.web.file(&asset.address, &mut file, DOWNLOAD.0)?;
        if asset.size.is_some_and(|size| size != got.bytes) {
            return Err(format!("{}: cut off after {} bytes", asset.name, got.bytes));
        }
        if asset
            .sha256
            .as_ref()
            .is_some_and(|hash| *hash != got.sha256)
        {
            return Err(format!(
                "{} is not the file that GitHub has: its hash differs",
                asset.name
            ));
        }
        let (value, at) = (version.clone(), self.now());
        self.cache.put(&address, Record { value, etag, at });
        Ok(Release {
            version,
            compared: asset.sha256.is_some(),
        })
    }

    /// None: there is no newer one. A final version hears only of final ones.
    pub fn newer_app(&self, current: &str) -> Result<Option<NewApp>, String> {
        let address = format!("{}/repos/{APP}/releases?per_page=30", self.api);
        let text = match self.web.text(&address, None)? {
            Answer::New { text, .. } => text,
            _ => return Ok(None),
        };
        let all = inside(&text, |r| {
            let mut all = Vec::new();
            r.array(|r| {
                all.push(described(r)?);
                Ok(())
            })?;
            Ok(all)
        })?;
        let mut best: Option<Described> = None;
        for d in all {
            // GitHub sorts by date, not by version
            let than = best.as_ref().map_or(current, |b| &b.tag);
            let for_us = version::is_final(&d.tag) || !version::is_final(current);
            if !d.draft && for_us && newer(&d.tag, than) == Some(true) {
                best = Some(d);
            }
        }
        Ok(best.map(|d| NewApp {
            version: d.tag,
            address: d.page,
        }))
    }
}

#[cfg(test)]
mod tests;
