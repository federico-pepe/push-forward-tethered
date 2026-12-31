//! What an add-on saves: one JSON document for each add-on and Push.

use crate::folder::Folder;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Store(PathBuf);

impl Store {
    /// `device`: id of the Push. File names as in the Go app, so its settings are found.
    pub fn new(folder: &Folder, addon: &str, device: &str) -> Store {
        let plain = |c: char| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c,
            _ => '_',
        };
        let device: String = device.chars().map(plain).collect();
        Store(folder.documents().join(format!("{addon}-{device}.json")))
    }

    /// None: nothing saved yet.
    pub fn get(&self) -> io::Result<Option<String>> {
        match fs::read(&self.0) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The old document or the new one, never half of one.
    pub fn set(&self, doc: &str) -> io::Result<()> {
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = self.0.with_extension("part");
        let mut file = File::create(&part)?;
        file.write_all(doc.as_bytes())?;
        file.sync_all()?;
        drop(file); // Windows does not rename an open one
        fs::rename(&part, &self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::Temp;

    #[test]
    fn file_names_as_in_go() {
        let t = Temp::new();
        let folder = Folder::at(&t.0);
        let store = Store::new(&folder, "gridseq", "serial:12345678");
        assert_eq!(store.get().unwrap(), None);
        for doc in ["{\n \"a\": 1\n}", "{}"] {
            store.set(doc).unwrap();
            assert_eq!(store.get().unwrap().as_deref(), Some(doc));
        }
        let files: Vec<_> = fs::read_dir(folder.documents()).unwrap().collect();
        assert_eq!(files.len(), 1);
        let name = files[0].as_ref().unwrap().file_name();
        assert_eq!(name, "gridseq-serial_12345678.json");
        let other = Store::new(&folder, "gridseq", "port:1-1.4");
        assert_eq!(other.get().unwrap(), None);
    }
}
