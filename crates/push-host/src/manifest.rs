//! `manifest.json` of an add-on: who it is and how to start it. Rules of the Go app.

use push_frame::json;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub needs_midi_out: bool,
    pub needs_midi_in: bool,
    exec: String,
    /// "darwin/arm64" and its command.
    exec_platforms: Vec<(String, String)>,
}

/// This system, in the words of Go, which manifests use.
pub fn system() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        arch => arch,
    };
    format!("{os}/{arch}")
}

/// An id becomes a folder name, on three systems.
pub fn good_id(id: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let stem = id
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let device = match stem.as_str() {
        "con" | "prn" | "aux" | "nul" => true,
        s => {
            (s.starts_with("com") || s.starts_with("lpt"))
                && s.len() == 4
                && s.ends_with(|c: char| c.is_ascii_digit())
        }
    };
    (1..=64).contains(&id.len())
        && id.chars().all(plain)
        && !id.starts_with('.')
        && !id.ends_with('.') // Windows leaves it out
        && !device
}

impl Manifest {
    /// Of an add-on that is a part of the app.
    pub fn built_in(
        (id, name): (&str, &str),
        version: &str,
        description: &str,
        needs_midi_out: bool,
        needs_midi_in: bool,
    ) -> Manifest {
        Manifest {
            id: id.into(),
            name: name.into(),
            version: version.into(),
            description: description.into(),
            needs_midi_out,
            needs_midi_in,
            ..Manifest::default()
        }
    }

    pub fn read(dir: &Path) -> Result<Manifest, String> {
        let bytes = std::fs::read(dir.join("manifest.json"))
            .map_err(|e| format!("{}: {e}", dir.join("manifest.json").display()))?;
        Manifest::parse(&String::from_utf8_lossy(&bytes))
            .map_err(|e| format!("{}: {e}", dir.join("manifest.json").display()))
    }

    fn parse(text: &str) -> Result<Manifest, String> {
        let mut m = Manifest::default();
        json::object(text, |r, name| {
            let text = match name.to_ascii_lowercase().as_str() {
                "id" => &mut m.id,
                "name" => &mut m.name,
                "version" => &mut m.version,
                "description" => &mut m.description,
                "author" => &mut m.author,
                "exec" => &mut m.exec,
                "needs_midi_out" => {
                    m.needs_midi_out = r.yes()?;
                    return Ok(());
                }
                "needs_midi_in" => {
                    m.needs_midi_in = r.yes()?;
                    return Ok(());
                }
                "exec_platforms" if !r.null() => {
                    let all = &mut m.exec_platforms;
                    return r.object(|r, system| {
                        let command = r.string()?;
                        all.retain(|(s, _)| s != system);
                        all.push((system.into(), command));
                        Ok(())
                    });
                }
                "exec_platforms" => return Ok(()),
                _ => return r.skip().map(drop),
            };
            if !r.null() {
                *text = r.string()?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        let missing = |what| Err(format!("{what} is missing"));
        if m.id.is_empty() {
            return missing("\"id\"");
        }
        if !good_id(&m.id) {
            return Err(format!(
                "{:?} is no id: use A-Z a-z 0-9 . _ -, at most 64, and no name of a Windows device",
                m.id
            ));
        }
        if m.name.is_empty() {
            return missing("\"name\"");
        }
        if m.exec.is_empty() && m.exec_platforms.is_empty() {
            return missing("\"exec\" or \"exec_platforms\"");
        }
        Ok(m)
    }

    fn exec(&self, system: &str) -> Result<&str, String> {
        if self.exec_platforms.is_empty() {
            return Ok(&self.exec);
        }
        let all = &self.exec_platforms;
        if let Some((_, command)) = all.iter().find(|(s, _)| s == system) {
            return Ok(command);
        }
        let mut others: Vec<&str> = all.iter().map(|(s, _)| s.as_str()).collect();
        others.sort_unstable();
        Err(format!(
            "it does not run on {system}, only on {}",
            others.join(", ")
        ))
    }

    /// Program and arguments. Each part that is a file in `dir` becomes its whole path.
    pub fn command(&self, dir: &Path, system: &str) -> Result<Vec<OsString>, String> {
        let exec = self.exec(system)?;
        let part = |p: &str| {
            let here = dir.join(p);
            match here.exists() {
                true => here.into_os_string(),
                false => p.into(),
            }
        };
        let mut command: Vec<OsString> = exec.split_whitespace().map(part).collect();
        let Some(program) = command.first_mut() else {
            return Err("its command is empty".into());
        };
        if !Path::new(program).is_absolute() {
            // "./bin/x" is never one of PATH
            let path = match program.to_string_lossy().contains(['/', '\\']) {
                true => dir.as_os_str().to_owned(),
                false => crate::programs::path().to_owned(),
            };
            let found = find_program(program, &path, ENDINGS);
            let name = program.to_string_lossy().into_owned();
            *program = found.ok_or_else(|| missing(&name))?.into_os_string();
        }
        Ok(command)
    }
}

pub(crate) const ENDINGS: &[&str] = if cfg!(windows) {
    &["", ".exe", ".cmd", ".bat"]
} else {
    &[""]
};

/// Shown on the Push and in the app: ASCII, and short.
fn missing(program: &str) -> String {
    let language = match program {
        p if p.starts_with("python") || p == "py" => "Python 3",
        "node" | "npm" | "npx" => "Node.js",
        _ => return format!("{program} is not installed, or not in PATH"),
    };
    format!("this add-on needs {language}, and it is not on this computer")
}

/// Rust finds only `.exe` on Windows, but pyenv has a `python3.bat`.
pub(crate) fn find_program(name: &OsStr, path: &OsStr, endings: &[&str]) -> Option<PathBuf> {
    let has_ending = Path::new(name).extension().is_some();
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| {
            endings.iter().filter_map(move |ending| {
                // on Windows a file without ending is a script for another shell
                if endings.len() > 1 && ending.is_empty() && !has_ending {
                    return None;
                }
                let mut file = name.to_owned();
                file.push(ending);
                Some(dir.join(file))
            })
        })
        .find(|file| runs(file) && !only_asks(file))
}

/// macOS has a python3 that does nothing but open a window, until the tools of Apple are there.
fn only_asks(file: &Path) -> bool {
    let tools = [
        "/Library/Developer/CommandLineTools",
        "/Applications/Xcode.app",
        "/var/db/xcode_select_link",
    ];
    cfg!(target_os = "macos")
        && file == Path::new("/usr/bin/python3")
        && !tools.iter().any(|t| Path::new(t).exists())
}

#[cfg(unix)]
fn runs(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    file.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runs(file: &Path) -> bool {
    file.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::{Temp, write};

    const GRIDSEQ: &str = r#"{ "id": "gridseq", "name": "GridSeq", "version": "0.2.0",
        "description": "columns = tracks", "author": "federico-pepe",
        "needs_midi_out": true, "needs_midi_in": true, "exec": "python3 run.py" }"#;
    const ARRANGEMENT: &str = r#"{ "id": "arrangement", "name": "Arrangement", "needs_midi_out": false,
        "exec_platforms": { "darwin/arm64": "./bin/darwin-arm64/arrangement",
            "windows/amd64": "./bin/windows-amd64/arrangement.exe" } }"#;

    #[test]
    fn the_real_ones() {
        let m = Manifest::parse(GRIDSEQ).unwrap();
        assert_eq!(
            (&*m.id, &*m.name, &*m.version),
            ("gridseq", "GridSeq", "0.2.0")
        );
        assert!(m.needs_midi_out && m.needs_midi_in);
        assert_eq!(m.exec("linux/amd64"), Ok("python3 run.py"));
        let m = Manifest::parse(ARRANGEMENT).unwrap();
        assert!(!m.needs_midi_out && !m.needs_midi_in);
        assert_eq!(m.exec("darwin/arm64"), Ok("./bin/darwin-arm64/arrangement"));
        let why = m.exec("linux/arm64").unwrap_err();
        assert!(why.contains("only on darwin/arm64, windows/amd64"), "{why}");
    }

    #[test]
    fn what_is_missing_is_named() {
        for (text, word) in [
            (r#"{"name":"x","exec":"x"}"#, "\"id\""),
            (r#"{"id":"x","exec":"x"}"#, "\"name\""),
            (r#"{"id":"x","name":"x"}"#, "\"exec\""),
            (r#"{"id":"../x","name":"x","exec":"x"}"#, "../x"),
            ("", "no object"),
            (r#"{"id":1}"#, "at byte"),
        ] {
            let why = Manifest::parse(text).unwrap_err();
            assert!(why.contains(word), "{text}: {why}");
        }
    }

    #[test]
    fn an_id_is_a_folder_name() {
        for good in [
            "gridseq", "knobs-js", "a.b_c", "A1", "com", "console", "com10",
        ] {
            assert!(good_id(good), "{good}");
        }
        for bad in [
            "", ".", "..", "../x", "a/b", "a\\b", "c:x", ".hidden", "con", "NUL.txt", "a b",
            "\u{e4}", "COM1", "lpt9.x", "a.",
        ] {
            assert!(!good_id(bad), "{bad}");
        }
        assert!(good_id(&"a".repeat(64)) && !good_id(&"a".repeat(65)));
    }

    #[test]
    fn files_of_the_addon_get_their_whole_path() {
        let t = Temp::new();
        write(t.0.join("run.py"), "");
        write(t.0.join("bin/x"), "");
        let m = Manifest {
            exec: "./bin/x run.py --fast other.py".into(),
            ..Default::default()
        };
        let got = m.command(&t.0, "any").unwrap();
        assert_eq!(got[0], t.0.join("./bin/x"));
        assert_eq!(got[1], t.0.join("run.py"));
        assert_eq!(got[2..], ["--fast", "other.py"]);
    }

    #[test]
    fn a_missing_program_is_named() {
        let t = Temp::new();
        let m = Manifest {
            exec: "no-such-program-9 run.py".into(),
            ..Default::default()
        };
        let why = m.command(&t.0, "any").unwrap_err();
        assert_eq!(why, "no-such-program-9 is not installed, or not in PATH");
        assert!(missing("python3").contains("needs Python 3"));
        assert!(missing("node").contains("needs Node.js"));
        let m = Manifest {
            exec: "  ".into(),
            ..Default::default()
        };
        assert!(m.command(&t.0, "any").is_err());
    }

    #[test]
    fn windows_endings() {
        let t = Temp::new();
        for name in [
            "one/python3",
            "one/python3.bat",
            "two/python3.exe",
            "one/node.exe",
        ] {
            write(t.0.join(name), "");
        }
        #[cfg(unix)]
        for name in [
            "one/python3",
            "one/python3.bat",
            "two/python3.exe",
            "one/node.exe",
        ] {
            use std::os::unix::fs::PermissionsExt;
            let all = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(t.0.join(name), all).unwrap();
        }
        let path = std::env::join_paths([t.0.join("one"), t.0.join("two")]).unwrap();
        let find = |name: &str| find_program(name.as_ref(), &path, &["", ".exe", ".cmd", ".bat"]);
        assert_eq!(find("python3"), Some(t.0.join("one/python3.bat")));
        assert_eq!(find("node.exe"), Some(t.0.join("one/node.exe")));
        assert_eq!(find("ruby"), None);
        let here = |name: &str| find_program(name.as_ref(), t.0.as_os_str(), &["", ".exe"]);
        assert_eq!(here("two/python3"), Some(t.0.join("two/python3.exe")));
    }
}
