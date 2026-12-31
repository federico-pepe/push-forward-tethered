//! Installs add-ons from a folder or an archive. What was there before is moved, never deleted: an
//! add-on can keep the work of the user in its own folder (GridSeq does).

use crate::folder::{Folder, Trouble, copy_tree, sweep};
use crate::manifest::{Manifest, good_id};
use flate2::read::MultiGzDecoder;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Addon {
    pub manifest: Manifest,
    pub dir: PathBuf,
}

#[derive(Debug)]
pub struct Installed {
    pub manifest: Manifest,
    /// Where the version before is now.
    pub old: Option<PathBuf>,
    /// Links.
    pub left_out: Vec<String>,
}

/// An archive can be small and fill the disk.
#[derive(Clone, Copy)]
struct Limits {
    bytes: u64,
    files: u64,
}

const LIMITS: Limits = Limits {
    bytes: 500 << 20,
    files: 20_000,
};

/// By name, and why the others are no add-ons.
/// `reserved`: ids of the built-in ones. An installed one with such an id would never start.
pub fn installed(folder: &Folder, reserved: &[&str]) -> (Vec<Addon>, Vec<String>) {
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    let items = match fs::read_dir(folder.addons()) {
        Ok(items) => items,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (good, bad),
        Err(e) => return (good, vec![format!("{}: {e}", folder.addons().display())]),
    };
    for item in items.flatten() {
        let (name, dir) = (item.file_name(), item.path());
        if name.to_string_lossy().starts_with('.') || !dir.is_dir() {
            continue;
        }
        match Manifest::read(&dir) {
            Ok(m) if is_reserved(&m.id, reserved) => {
                bad.push(format!("{}: {}", dir.display(), taken(&m.id)));
            }
            Ok(manifest) if name == *manifest.id => good.push(Addon { manifest, dir }),
            Ok(m) => bad.push(format!("{}: its id is {:?}", dir.display(), m.id)),
            Err(why) => bad.push(why),
        }
    }
    good.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    bad.sort();
    (good, bad)
}

/// Without capitals: "Seq" and "seq" have the same settings file on macOS and Windows.
fn is_reserved(id: &str, reserved: &[&str]) -> bool {
    reserved.iter().any(|r| r.eq_ignore_ascii_case(id))
}

fn taken(id: &str) -> String {
    format!("the app has a module {id:?} of its own. The add-on needs another id")
}

/// `from`: a folder, or a `.tar.gz` or `.tgz`. `reserved`: as for [`installed`].
pub fn install(
    folder: &Folder,
    from: &Path,
    replace: bool,
    reserved: &[&str],
) -> Result<Installed, String> {
    install_if(folder, from, replace, reserved, None, &|_| Ok(()))
}

/// From the catalog: it must be the add-on `wanted`, not another one.
pub fn install_wanted(
    folder: &Folder,
    from: &Path,
    replace: bool,
    reserved: &[&str],
    wanted: &str,
) -> Result<Installed, String> {
    install_if(folder, from, replace, reserved, Some(wanted), &|_| Ok(()))
}

/// `allow` gets the id as soon as we know it, and can still say no. Until then nothing has changed.
pub fn install_if(
    folder: &Folder,
    from: &Path,
    replace: bool,
    reserved: &[&str],
    wanted: Option<&str>,
    allow: &dyn Fn(&str) -> Result<(), String>,
) -> Result<Installed, String> {
    install_within(folder, from, replace, reserved, wanted, allow, LIMITS)
}

fn install_within(
    folder: &Folder,
    from: &Path,
    replace: bool,
    reserved: &[&str],
    wanted: Option<&str>,
    allow: &dyn Fn(&str) -> Result<(), String>,
    limits: Limits,
) -> Result<Installed, String> {
    let addons = folder.addons();
    let part = addons.join(format!(".new-{}", std::process::id()));
    let say = |e: io::Error| format!("{}: {e}", addons.display());
    fs::create_dir_all(&addons).map_err(say)?;
    let _gone = Gone(&part);
    sweep(&addons, ".new-");
    let mut left_out = Vec::new();
    let new = if from.is_dir() {
        let whole = |p: &Path| {
            p.canonicalize()
                .map_err(|e| format!("{}: {e}", p.display()))
        };
        if whole(&addons)?.starts_with(whole(from)?) {
            return Err("this folder has all installed add-ons in it".into());
        }
        copy_tree(from, &part, &mut left_out).map_err(|e| e.to_string())?;
        part.clone()
    } else {
        unpack(from, &part, limits, &mut left_out)
            .map_err(|e| format!("{}: {e}", from.display()))?;
        unwrapped(&part)
    };
    if !new.join("manifest.json").exists() {
        return Err(format!("{}: no manifest.json in it", from.display()));
    }
    let manifest = Manifest::read(&new)?;
    if is_reserved(&manifest.id, reserved) {
        return Err(taken(&manifest.id));
    }
    if let Some(wanted) = wanted.filter(|w| *w != manifest.id) {
        return Err(format!(
            "the file for {wanted:?} has the add-on {:?} in it",
            manifest.id
        ));
    }
    allow(&manifest.id)?;
    let to = addons.join(&manifest.id);
    let mut old = None;
    if to.exists() {
        if !replace {
            return Err(format!(
                "{} is installed already. Use --replace",
                manifest.id
            ));
        }
        take_over(&to, &new, &mut left_out).map_err(|e| e.to_string())?;
        old = Some(put_away(folder, &manifest.id)?);
    }
    if let Err(e) = fs::rename(&new, &to) {
        let back = old.map(|old| fs::rename(old, &to));
        let and = match back {
            Some(Err(_)) => format!(". The old version is in {}", folder.old_addons().display()),
            _ => String::new(),
        };
        return Err(format!("{}: {e}{and}", to.display()));
    }
    Ok(Installed {
        manifest,
        old,
        left_out,
    })
}

/// Gives the place where it is now. Its saved settings stay.
pub fn uninstall(folder: &Folder, id: &str) -> Result<PathBuf, String> {
    // not only good ones: a broken add-on must go away too
    if !good_id(id) || !folder.addons().join(id).is_dir() {
        return Err(format!("no add-on is called {id:?}"));
    }
    put_away(folder, id)
}

fn put_away(folder: &Folder, id: &str) -> Result<PathBuf, String> {
    let all = folder.old_addons();
    fs::create_dir_all(&all).map_err(|e| format!("{}: {e}", all.display()))?;
    let free = (1..)
        .map(|n| all.join(format!("{id}-{n}")))
        .find(|p| !p.exists());
    let to = free.unwrap_or_default();
    fs::rename(folder.addons().join(id), &to)
        .map_err(|e| format!("{id} cannot be moved: {e}. Is it running?"))?;
    Ok(to)
}

/// Files that only the old version has: mostly the work of the user.
fn take_over(old: &Path, new: &Path, left_out: &mut Vec<String>) -> Result<(), Trouble> {
    for item in fs::read_dir(old)? {
        let name = item?.file_name();
        if name == ".git" || name == "__pycache__" {
            continue;
        }
        let (from, to) = (old.join(&name), new.join(&name));
        if !to.exists() {
            copy_tree(&from, &to, left_out)?;
        } else if from.is_dir() && to.is_dir() {
            take_over(&from, &to, left_out)?;
        }
    }
    Ok(())
}

/// Archives from GitHub have one folder around all.
fn unwrapped(dir: &Path) -> PathBuf {
    if !dir.join("manifest.json").exists()
        && let Ok(items) = fs::read_dir(dir)
    {
        let items: Vec<PathBuf> = items.flatten().map(|i| i.path()).collect();
        if let [one] = &items[..]
            && one.is_dir()
        {
            return one.clone();
        }
    }
    dir.to_owned()
}

fn unpack(from: &Path, to: &Path, limits: Limits, left_out: &mut Vec<String>) -> io::Result<()> {
    let name = from.to_string_lossy().to_lowercase();
    let bad = |why: String| Err(io::Error::new(io::ErrorKind::InvalidData, why));
    let file = File::open(from)?;
    if !name.ends_with(".tar.gz") && !name.ends_with(".tgz") {
        return bad("not a folder, a .tar.gz or a .tgz".into());
    }
    // counts all, also what is no file: +1 to see that it is too much
    let mut archive = tar::Archive::new(MultiGzDecoder::new(file).take(limits.bytes + 1));
    fs::create_dir_all(to)?;
    let (mut bytes, mut files) = (0, 0);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let raw = entry.path_bytes().into_owned();
        let name = String::from_utf8_lossy(&raw).into_owned();
        bytes += entry.size();
        files += 1;
        if bytes > limits.bytes || files > limits.files {
            return bad(format!(
                "too large: more than {} MB or {} files",
                limits.bytes >> 20,
                limits.files
            ));
        }
        let Some(path) = inside(&name) else {
            return bad(format!("{name:?} leads out of the archive"));
        };
        // macOS packs these beside each file
        let last = path.file_name().unwrap_or_default().to_string_lossy();
        if last.starts_with("._") {
            continue;
        }
        let path = to.join(&path);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(&path)?;
        } else if kind.is_file() {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            // never through a file that is there: a name can come twice
            let mut out = File::create(&path)?;
            io::copy(&mut entry, &mut out)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = entry.header().mode()? & 0o777 | 0o600;
                out.set_permissions(fs::Permissions::from_mode(mode))?;
            }
        } else if kind.is_symlink() || kind.is_hard_link() {
            left_out.push(format!("{name}: a link, not unpacked"));
        }
    }
    Ok(())
}

/// None: it leads out of our folder, on this system or on Windows.
fn inside(name: &str) -> Option<PathBuf> {
    if name.contains(['\\', ':', '\0']) {
        return None;
    }
    let mut path = PathBuf::new();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(path)
}

struct Gone<'a>(&'a Path);

impl Drop for Gone<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::{Temp, write};
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tar::{EntryType, Header};

    fn manifest(id: &str, version: &str) -> String {
        format!(r#"{{"id":"{id}","name":"N","version":"{version}","exec":"python3 run.py"}}"#)
    }

    fn addon(dir: &Path, id: &str, version: &str) {
        write(dir.join("manifest.json"), &manifest(id, version));
        write(dir.join("run.py"), version);
    }

    /// `(name, kind, text)`. Names go in as they are, also bad ones.
    fn archive(path: &Path, entries: &[(&str, EntryType, &str)]) {
        let file = File::create(path).unwrap();
        let mut tar = tar::Builder::new(GzEncoder::new(file, Compression::fast()));
        for (name, kind, text) in entries {
            let mut h = Header::new_gnu();
            h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            h.set_entry_type(*kind);
            h.set_mode(0o755);
            if *kind == EntryType::Regular {
                h.set_size(text.len() as u64);
            } else {
                h.set_size(0);
                if *kind == EntryType::Symlink {
                    h.set_link_name(text).unwrap();
                }
            }
            h.set_cksum();
            let text = if h.size().unwrap() == 0 { "" } else { text };
            tar.append(&h, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    fn ids(folder: &Folder) -> Vec<String> {
        let (good, _) = installed(folder, &[]);
        good.into_iter().map(|a| a.manifest.id).collect()
    }

    /// Nothing half done is left.
    fn clean(folder: &Folder) -> bool {
        let items = fs::read_dir(folder.addons()).unwrap().flatten();
        !items
            .into_iter()
            .any(|i| i.file_name().to_string_lossy().starts_with('.'))
    }

    #[test]
    fn from_a_folder_and_twice_needs_replace() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("src"), "gridseq", "1");
        let done = install(&folder, &t.0.join("src"), false, &[]).unwrap();
        assert_eq!((&*done.manifest.id, done.old), ("gridseq", None));
        assert_eq!(ids(&folder), ["gridseq"]);
        let why = install(&folder, &t.0.join("src"), false, &[]).unwrap_err();
        assert!(why.contains("--replace"), "{why}");
        assert!(clean(&folder));
        assert!(t.0.join("src/run.py").exists());
    }

    #[test]
    fn replace_keeps_saved_sequences() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("one"), "gridseq", "1");
        addon(&t.0.join("two"), "gridseq", "2");
        write(t.0.join("two/sequences/new.json"), "new");
        install(&folder, &t.0.join("one"), false, &[]).unwrap();
        let dir = folder.addons().join("gridseq");
        write(dir.join("sequences/mine.json"), "mine");
        write(dir.join("__pycache__/run.pyc"), "old");
        let old = install(&folder, &t.0.join("two"), true, &[])
            .unwrap()
            .old
            .unwrap();
        assert_eq!(old, folder.old_addons().join("gridseq-1"));
        let read = |p: PathBuf| fs::read_to_string(p).unwrap();
        assert_eq!(read(dir.join("run.py")), "2");
        assert_eq!(read(dir.join("sequences/mine.json")), "mine");
        assert_eq!(read(dir.join("sequences/new.json")), "new");
        assert!(!dir.join("__pycache__").exists());
        assert_eq!(read(old.join("run.py")), "1");
        assert_eq!(read(old.join("sequences/mine.json")), "mine");
    }

    #[test]
    fn a_bad_new_version_leaves_the_old_one() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("one"), "gridseq", "1");
        install(&folder, &t.0.join("one"), false, &[]).unwrap();
        write(t.0.join("two/manifest.json"), "{\"id\":\"gridseq\"");
        assert!(install(&folder, &t.0.join("two"), true, &[]).is_err());
        assert!(folder.addons().join("gridseq/run.py").exists());
        assert!(clean(&folder) && !folder.old_addons().exists());
    }

    #[test]
    fn uninstall_moves_it() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("one"), "gridseq", "1");
        for n in 1..=2 {
            install(&folder, &t.0.join("one"), false, &[]).unwrap();
            let to = uninstall(&folder, "gridseq").unwrap();
            assert_eq!(to, folder.old_addons().join(format!("gridseq-{n}")));
            assert!(to.join("run.py").exists());
        }
        assert!(uninstall(&folder, "gridseq").is_err());
        assert!(uninstall(&folder, "..").is_err());
        write(folder.addons().join("broken/x"), "");
        assert!(uninstall(&folder, "broken").unwrap().join("x").exists());
    }

    #[test]
    fn bad_ones_do_not_hide_good_ones() {
        let t = Temp::new();
        let folder = Folder::at(&t.0);
        assert!(installed(&folder, &[]).0.is_empty());
        addon(&folder.addons().join("good"), "good", "1");
        addon(&folder.addons().join("other-name"), "good", "1");
        addon(&folder.addons().join(".new-7"), "seven", "1");
        write(folder.addons().join("empty/x"), "");
        write(folder.addons().join(".DS_Store"), "");
        let (good, bad) = installed(&folder, &[]);
        assert_eq!((good.len(), bad.len()), (1, 2), "{bad:?}");
        assert!(good[0].dir.ends_with("good"));
    }

    #[test]
    fn an_addon_cannot_take_a_reserved_name() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("src"), "Seq", "1");
        let why = install(&folder, &t.0.join("src"), false, &["seq"]).unwrap_err();
        assert!(why.contains("another id"), "{why}");
        assert!(clean(&folder) && !folder.addons().join("Seq").exists());
        // there from before
        addon(&folder.addons().join("seq"), "seq", "1");
        let (good, bad) = installed(&folder, &["seq"]);
        assert!(good.is_empty() && bad[0].contains("another id"), "{bad:?}");
        uninstall(&folder, "seq").unwrap();
    }

    #[test]
    fn another_id_than_wanted_is_refused() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        addon(&t.0.join("src"), "b", "1");
        let why = install_wanted(&folder, &t.0.join("src"), true, &[], "a").unwrap_err();
        assert!(why.contains("\"a\"") && why.contains("\"b\""), "{why}");
        assert!(clean(&folder) && ids(&folder).is_empty());
        install_wanted(&folder, &t.0.join("src"), false, &[], "b").unwrap();
        assert_eq!(ids(&folder), ["b"]);
    }

    #[test]
    fn a_folder_with_all_addons_in_it_is_refused() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        write(t.0.join("manifest.json"), &manifest("x", "1"));
        assert!(install(&folder, &t.0, false, &[]).is_err());
    }

    #[test]
    fn from_archives_with_and_without_a_folder_around() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        let text = manifest("x", "1");
        for (name, around) in [("a.tar.gz", ""), ("b.tgz", "x-v1/"), ("c.TGZ", "./")] {
            let path = t.0.join(name);
            let (m, bin) = (format!("{around}manifest.json"), format!("{around}bin/x"));
            archive(
                &path,
                &[
                    (&*m, EntryType::Regular, &*text),
                    (&*bin, EntryType::Regular, "program"),
                    ("._x-v1", EntryType::Regular, "of macOS"),
                    ("x-v1/l", EntryType::Symlink, "/etc/hosts"),
                ][..if around == "x-v1/" { 4 } else { 3 }],
            );
            let done = install(&folder, &path, false, &[]).unwrap();
            assert_eq!(done.left_out.len(), usize::from(around == "x-v1/"));
            let bin = folder.addons().join("x/bin/x");
            assert_eq!(fs::read_to_string(&bin).unwrap(), "program");
            assert!(!folder.addons().join("x/l").exists());
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(&bin).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o755);
            }
            assert!(clean(&folder));
            uninstall(&folder, "x").unwrap();
        }
    }

    #[test]
    fn an_archive_in_two_parts_is_whole() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        let text = manifest("x", "1");
        let path = t.0.join("a.tgz");
        let all = [
            ("manifest.json", EntryType::Regular, &*text),
            ("run.py", EntryType::Regular, "x"),
        ];
        archive(&path, &all);
        let mut plain = Vec::new();
        let packed = File::open(&path).unwrap();
        MultiGzDecoder::new(packed).read_to_end(&mut plain).unwrap();
        let mut both = Vec::new();
        for part in [&plain[..1024], &plain[1024..]] {
            let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
            io::Write::write_all(&mut gz, part).unwrap();
            both.extend(gz.finish().unwrap());
        }
        fs::write(&path, both).unwrap();
        install(&folder, &path, false, &[]).unwrap();
        assert!(folder.addons().join("x/run.py").exists());
    }

    #[test]
    fn archives_that_leave_the_folder_are_refused() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        let text = manifest("x", "1");
        for bad in ["../x", "/x", "a\\..\\..\\x", "C:x", "a/../../x"] {
            let path = t.0.join("a.tgz");
            archive(
                &path,
                &[
                    ("manifest.json", EntryType::Regular, &text),
                    (bad, EntryType::Regular, "bad"),
                ],
            );
            let why = install(&folder, &path, false, &[]).unwrap_err();
            assert!(why.contains("leads out"), "{bad}: {why}");
            assert!(clean(&folder) && ids(&folder).is_empty());
        }
        assert!(!t.0.join("x").exists() && !t.0.join("f/x").exists());
    }

    #[test]
    fn too_large_is_refused() {
        let t = Temp::new();
        let folder = Folder::at(t.0.join("f"));
        let (text, long) = (manifest("x", "1"), "x".repeat(5000));
        let path = t.0.join("a.tgz");
        let all = [
            ("manifest.json", EntryType::Regular, &*text),
            ("a", EntryType::Regular, &*long),
        ];
        archive(&path, &all);
        let within = |bytes, files| {
            let limits = Limits { bytes, files };
            install_within(&folder, &path, true, &[], None, &|_| Ok(()), limits)
        };
        assert!(within(4000, 10).is_err());
        assert!(within(1 << 20, 1).is_err());
        assert!(within(1 << 20, 2).is_ok());
        write(t.0.join("a.zip"), "x");
        assert!(install(&folder, &t.0.join("a.zip"), false, &[]).is_err());
        assert!(install(&folder, &t.0.join("nothing"), false, &[]).is_err());
    }
}
