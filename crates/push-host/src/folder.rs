//! Where add-ons and their settings live, and the first copy from the folder of the Go app.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Error, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const OURS: &str = "push-forward-tethered";
/// Of the Go app. Only read, never changed.
const OLD: &str = "push-tethered-app";
const ADDONS: &str = "installed-modules";
const DOCUMENTS: &str = "modules";

#[derive(Clone, Debug)]
pub struct Folder(PathBuf);

/// As Go's `os.UserConfigDir`: the old folder must be where the Go app made it.
fn settings_of_the_user(var: impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    let get = |name| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let found = if cfg!(windows) {
        get("AppData")
    } else if cfg!(target_os = "macos") {
        get("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        get("XDG_CONFIG_HOME").or_else(|| get("HOME").map(|h| h.join(".config")))
    };
    found.filter(|p| p.is_absolute()).ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            "the system does not say where settings go. Use --folder PATH",
        )
    })
}

impl Folder {
    /// The one of the user. The first time, add-ons and settings of the Go app are copied into it.
    pub fn usual() -> io::Result<(Folder, Brought)> {
        let all = settings_of_the_user(|name| std::env::var_os(name))?;
        let ours = all.join(OURS);
        let brought = bring_over(&all.join(OLD), &ours)?;
        Ok((Folder(ours), brought))
    }

    pub fn at(path: impl Into<PathBuf>) -> Folder {
        Folder(path.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// One folder for each add-on, named by its id.
    pub fn addons(&self) -> PathBuf {
        self.0.join(ADDONS)
    }

    /// What was replaced or uninstalled. Nothing here is ever deleted by us.
    pub fn old_addons(&self) -> PathBuf {
        self.0.join("old-add-ons")
    }

    pub fn documents(&self) -> PathBuf {
        self.0.join(DOCUMENTS)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Brought {
    /// Not the first start.
    NotNeeded,
    Copied {
        addons: usize,
        documents: usize,
        /// Links, and what could not be read.
        left_out: Vec<String>,
    },
}

/// All or nothing: a copy that was cut off is made again. `old` is only read.
pub fn bring_over(old: &Path, new: &Path) -> io::Result<Brought> {
    if new.exists() {
        return Ok(Brought::NotNeeded);
    }
    let name = new.file_name().unwrap_or_default().to_string_lossy();
    let start = format!("{name}.part-");
    let part = new.with_file_name(format!("{start}{}", std::process::id()));
    sweep(new.parent().unwrap_or(new), &start);
    let done = copy_all(old, &part).and_then(|done| match fs::rename(&part, new) {
        // another start was faster
        Err(_) if new.exists() => {
            fs::remove_dir_all(&part)?;
            Ok(Brought::NotNeeded)
        }
        renamed => renamed.map(|()| done),
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    done
}

/// Removes what a run of us left behind when it was cut off. The number of the process is in the name,
/// and a new one can still be at work.
pub(crate) fn sweep(folder: &Path, start: &str) {
    let old = |item: &fs::DirEntry| {
        let changed = item.metadata().and_then(|m| m.modified()).ok()?;
        Some(changed.elapsed().ok()?.as_secs() > 600)
    };
    for item in fs::read_dir(folder).into_iter().flatten().flatten() {
        let ours = item.file_name().to_string_lossy().starts_with(start);
        if ours && old(&item) == Some(true) {
            let _ = fs::remove_dir_all(item.path());
        }
    }
}

fn copy_all(old: &Path, part: &Path) -> io::Result<Brought> {
    let mut left_out = Vec::new();
    let mut counts = [0, 0];
    for (count, name) in counts.iter_mut().zip([ADDONS, DOCUMENTS]) {
        let to = part.join(name);
        fs::create_dir_all(&to)?;
        let items = match fs::read_dir(old.join(name)) {
            Ok(items) => items,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                left_out.push(format!("{}: {e}", old.join(name).display()));
                continue;
            }
        };
        for item in items.flatten() {
            let path = item.path();
            let wanted = match name {
                ADDONS => path.is_dir(),
                _ => path.extension().is_some_and(|e| e == "json"),
            };
            if !wanted {
                continue;
            }
            let to = to.join(item.file_name());
            match copy_tree(&path, &to, &mut left_out) {
                Ok(()) => *count += usize::from(to.exists()),
                Err(Trouble::Read(why)) => {
                    left_out.push(why);
                    // half an add-on is none
                    if to.is_dir() {
                        fs::remove_dir_all(&to)?;
                    }
                }
                Err(Trouble::Write(e)) => return Err(e),
            }
        }
    }
    let [addons, documents] = counts;
    Ok(Brought::Copied {
        addons,
        documents,
        left_out,
    })
}

#[derive(Debug)]
pub(crate) enum Trouble {
    /// The source is damaged or closed to us.
    Read(String),
    /// Mostly a full disk.
    Write(Error),
}

impl From<Error> for Trouble {
    fn from(e: Error) -> Trouble {
        Trouble::Write(e)
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Trouble::Read(why) => write!(f, "{why}"),
            Trouble::Write(e) => write!(f, "{e}"),
        }
    }
}

/// A file or a folder with all in it. Links are left out: one can point to any file of the computer.
pub(crate) fn copy_tree(from: &Path, to: &Path, left_out: &mut Vec<String>) -> Result<(), Trouble> {
    let read = |e: Error| Trouble::Read(format!("{}: {e}", from.display()));
    let kind = fs::symlink_metadata(from).map_err(read)?.file_type();
    if kind.is_dir() {
        fs::create_dir_all(to)?;
        for item in fs::read_dir(from).map_err(read)? {
            let name = item.map_err(read)?.file_name();
            copy_tree(&from.join(&name), &to.join(&name), left_out)?;
        }
    } else if kind.is_file() {
        // not fs::copy: it does not say on which side it failed, and on macOS it copies the mark of a
        // download too, as the Go app did not. Then a program does not start
        let mut input = File::open(from).map_err(read)?;
        let mode = input.metadata().map_err(read)?.permissions();
        let mut output = File::create(to)?;
        let mut block = vec![0; 1 << 16];
        loop {
            match input.read(&mut block) {
                Ok(0) => break,
                Ok(n) => output.write_all(&block[..n])?,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(read(e)),
            }
        }
        drop(output);
        fs::set_permissions(to, mode)?;
    } else {
        left_out.push(format!("{}: a link, not copied", from.display()));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// An empty folder, gone with it.
    pub struct Temp(pub PathBuf);

    impl Temp {
        pub fn new() -> Temp {
            static N: AtomicU32 = AtomicU32::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("push-host-{}-{n}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Temp(path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn write(path: impl AsRef<Path>, text: &str) {
        fs::create_dir_all(path.as_ref().parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Each file with its bytes and time.
    fn all(path: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut found = Vec::new();
        for item in fs::read_dir(path).unwrap().flatten() {
            match item.path() {
                p if p.is_dir() => found.extend(all(&p)),
                p => {
                    let time = fs::metadata(&p).unwrap().modified().unwrap();
                    found.push((p.clone(), fs::read(&p).unwrap(), time));
                }
            }
        }
        found.sort();
        found
    }

    fn old_folder(t: &Temp) -> PathBuf {
        let old = t.0.join("old");
        write(old.join("installed-modules/gridseq/manifest.json"), "{}");
        write(
            old.join("installed-modules/gridseq/sequences/a.json"),
            "[1]",
        );
        write(old.join("installed-modules/.DS_Store"), "x");
        write(old.join("modules/gridseq-serial_1.json"), "{\"a\":1}");
        write(old.join("settings.json"), "{}");
        write(old.join("logs/today.log"), "x");
        old
    }

    #[test]
    fn copies_addons_and_documents_once() {
        let t = Temp::new();
        let (old, new) = (old_folder(&t), t.0.join("new"));
        let before = all(&old);
        let want = Brought::Copied {
            addons: 1,
            documents: 1,
            left_out: vec![],
        };
        assert_eq!(bring_over(&old, &new).unwrap(), want);
        assert_eq!(all(&old), before, "the old folder changed");
        let sequence = new.join("installed-modules/gridseq/sequences/a.json");
        assert_eq!(fs::read_to_string(&sequence).unwrap(), "[1]");
        assert!(new.join("modules/gridseq-serial_1.json").is_file());
        assert!(!new.join("settings.json").exists() && !new.join("logs").exists());

        fs::write(&sequence, "mine").unwrap();
        assert_eq!(bring_over(&old, &new).unwrap(), Brought::NotNeeded);
        assert_eq!(fs::read_to_string(&sequence).unwrap(), "mine");
    }

    #[test]
    fn half_a_copy_is_made_again() {
        let t = Temp::new();
        let (old, new) = (old_folder(&t), t.0.join("new"));
        let part = t.0.join("new.part-1");
        write(part.join("installed-modules/half/x"), "x");
        #[cfg(unix)] // Windows opens no folder
        {
            let hour = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
            File::open(&part).unwrap().set_modified(hour).unwrap();
        }
        bring_over(&old, &new).unwrap();
        assert!(!new.join("installed-modules/half").exists());
        assert!(new.join("installed-modules/gridseq/manifest.json").exists());
        #[cfg(unix)]
        assert!(!part.exists());
    }

    #[test]
    fn without_an_old_folder_it_is_empty() {
        let t = Temp::new();
        let brought = bring_over(&t.0.join("old"), &t.0.join("deep/new")).unwrap();
        assert!(matches!(brought, Brought::Copied { addons: 0, .. }));
        assert!(t.0.join("deep/new/installed-modules").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn modes_stay_and_links_are_left_out() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let t = Temp::new();
        let (old, new) = (old_folder(&t), t.0.join("new"));
        let program = old.join("installed-modules/gridseq/run");
        write(&program, "x");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        #[cfg(target_os = "macos")]
        let mark = |args: &[&str], file: &Path| {
            let run = std::process::Command::new("xattr")
                .args(args)
                .arg(file)
                .output();
            String::from_utf8(run.unwrap().stdout).unwrap()
        };
        #[cfg(target_os = "macos")]
        mark(&["-w", "com.apple.quarantine", "0081;0;Safari;"], &program);
        symlink("/etc/hosts", old.join("installed-modules/gridseq/link")).unwrap();
        let Brought::Copied { left_out, .. } = bring_over(&old, &new).unwrap() else {
            panic!("not copied");
        };
        assert!(left_out.len() == 1 && left_out[0].contains("link"));
        let copy = new.join("installed-modules/gridseq");
        assert!(!copy.join("link").exists());
        let mode = fs::metadata(copy.join("run")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        #[cfg(target_os = "macos")]
        {
            assert!(mark(&[], &program).contains("quarantine"));
            assert!(!mark(&[], &copy.join("run")).contains("quarantine"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_addon_we_cannot_read_does_not_stop_the_others() {
        use std::os::unix::fs::PermissionsExt;
        let t = Temp::new();
        let (old, new) = (old_folder(&t), t.0.join("new"));
        let closed = old.join("installed-modules/closed/manifest.json");
        write(&closed, "{}");
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&closed).is_ok() {
            return; // root reads all
        }
        let Brought::Copied {
            addons, left_out, ..
        } = bring_over(&old, &new).unwrap()
        else {
            panic!("not copied");
        };
        assert_eq!((addons, left_out.len()), (1, 1));
        assert!(!new.join("installed-modules/closed").exists());
    }

    #[test]
    fn a_folder_from_the_system_or_a_clear_error() {
        let none = settings_of_the_user(|_| None).unwrap_err();
        assert!(none.to_string().contains("--folder"));
        assert!(settings_of_the_user(|_| Some("relative".into())).is_err());
    }
}
