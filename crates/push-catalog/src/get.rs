//! From the catalog into the folder of add-ons.

use crate::{Entry, Release, Shop, newer, same};
use push_host::folder::Folder;
use push_host::install::{Installed, install_wanted};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Got {
    pub done: Installed,
    pub release: Release,
}

impl Got {
    /// What the user must know about it.
    pub fn notes(&self) -> Vec<String> {
        let (there, have) = (&self.release.version, &self.done.manifest.version);
        let mut notes = Vec::new();
        if newer(there, have) != Some(false) && !same(there, have) {
            notes.push(format!(
                "The release is called {there}, but the add-on says {have}. Tell its author: update \
                 will show it again"
            ));
        }
        let trust = match self.release.compared {
            true => {
                "The file is the one on GitHub. We do not check what an add-on does: you trust its author"
            }
            false => {
                "GitHub has no hash for this file, so we could not compare it. You trust its author"
            }
        };
        notes.push(trust.into());
        notes
    }
}

/// The download. It goes away in each case.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `replace` and `reserved`: as for [`push_host::install::install`].
pub fn get(
    folder: &Folder,
    shop: &Shop,
    entry: &Entry,
    replace: bool,
    reserved: &[&str],
) -> Result<Got, String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let name = format!("push-forward-tethered-{}-{n}.tar.gz", std::process::id());
    let part = Part(std::env::temp_dir().join(name));
    let _ = std::fs::remove_file(&part.0);
    let release = shop.fetch(entry, &part.0)?;
    let done = install_wanted(folder, &part.0, replace, reserved, &entry.id)?;
    Ok(Got { done, release })
}
