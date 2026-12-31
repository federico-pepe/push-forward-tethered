//! The last answers of GitHub, in one file. It only saves requests: a fault in it is no error.

use push_frame::json::{object, quoted};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Record {
    /// The text of the catalog, or a version.
    pub value: String,
    pub etag: Option<String>,
    /// Seconds since 1970.
    pub at: u64,
}

/// By address.
type Records = BTreeMap<String, Record>;

pub(crate) struct Cache {
    path: PathBuf,
    /// Several versions are looked up at the same time.
    one: Mutex<()>,
}

fn read(text: &str) -> Option<Records> {
    let mut all = Records::new();
    let done = object(text, |r, address| {
        let mut record = Record::default();
        r.object(|r, name| {
            match name {
                "value" => record.value = r.string()?,
                "etag" => record.etag = Some(r.string()?),
                "at" => record.at = r.number()?.parse().unwrap_or(0),
                _ => drop(r.skip()?),
            }
            Ok(())
        })?;
        all.insert(address.into(), record);
        Ok(())
    });
    done.ok().map(|()| all)
}

fn write(all: &Records) -> String {
    let one = |(address, r): (&String, &Record)| {
        let mut line = format!("{}:{{\"value\":{}", quoted(address), quoted(&r.value));
        if let Some(etag) = &r.etag {
            let _ = write!(line, ",\"etag\":{}", quoted(etag));
        }
        let _ = write!(line, ",\"at\":{}}}", r.at);
        line
    };
    let lines: Vec<String> = all.iter().map(one).collect();
    format!("{{{}}}\n", lines.join(",\n"))
}

impl Cache {
    pub fn new(folder: &Path) -> Cache {
        Cache {
            path: folder.join("catalog-cache.json"),
            one: Mutex::new(()),
        }
    }

    fn all(&self) -> Records {
        let text = fs::read_to_string(&self.path).ok();
        text.and_then(|t| read(&t)).unwrap_or_default()
    }

    pub fn get(&self, address: &str) -> Option<Record> {
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        self.all().remove(address)
    }

    pub fn put(&self, address: &str, record: Record) {
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.all();
        all.insert(address.into(), record);
        let name = format!("catalog-cache.{}.part", std::process::id());
        let part = self.path.with_file_name(name);
        let folder = self.path.parent().unwrap_or(&self.path);
        let done = fs::create_dir_all(folder)
            .and_then(|()| fs::write(&part, write(&all)))
            .and_then(|()| fs::rename(&part, &self.path));
        if done.is_err() {
            let _ = fs::remove_file(&part);
        }
    }
}
