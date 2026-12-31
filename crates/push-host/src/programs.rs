//! Where programs of the user are: Python, Node, ffmpeg.
//!
//! An app that starts from the Finder, a dock or a menu gets the PATH of the system. Homebrew, nvm and
//! pyenv are not in it: only the shell of the user knows them.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::OnceLock;

static PATH: OnceLock<OsString> = OnceLock::new();

/// Ours, or after [`ask_the_shell`] the one of the user.
pub fn path() -> &'static OsStr {
    PATH.get_or_init(|| std::env::var_os("PATH").unwrap_or_default())
}

/// For a program that starts without a terminal, before anything needs [`path`]. Returns at once.
/// Whoever wants the path before the shell has answered waits, 3 seconds at most.
#[cfg(unix)]
pub fn ask_the_shell() {
    use std::io::IsTerminal;
    // the shell of this terminal has done it
    if std::io::stdin().is_terminal() {
        return;
    }
    let ask = || {
        let shell = std::env::var_os("SHELL").filter(|s| !s.is_empty());
        let shell = shell.unwrap_or_else(|| "/bin/sh".into());
        let ours = std::env::var_os("PATH").unwrap_or_default();
        together(shell::ask(&shell, shell::WAIT), &ours)
    };
    let (send, begun) = std::sync::mpsc::channel();
    let work = move || {
        PATH.get_or_init(|| {
            let _ = send.send(());
            ask()
        });
    };
    if std::thread::Builder::new()
        .name("shell".into())
        .spawn(work)
        .is_ok()
    {
        // from here on, others wait for the answer
        let _ = begun.recv();
    }
}

/// Windows has one PATH for all.
#[cfg(not(unix))]
pub fn ask_the_shell() {}

/// The first one counts. Homebrew comes in too, if the shell did not answer.
#[cfg(unix)]
fn together(shell: Option<OsString>, ours: &OsStr) -> OsString {
    let usual = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    let mut all: Vec<PathBuf> = Vec::new();
    let first = shell.unwrap_or_default();
    let first = std::env::split_paths(&first).chain(std::env::split_paths(ours));
    for dir in first.chain(usual) {
        if dir.is_absolute() && !all.contains(&dir) {
            all.push(dir);
        }
    }
    std::env::join_paths(all).unwrap_or_else(|_| ours.into())
}

/// None: not there.
pub fn find(name: &str) -> Option<PathBuf> {
    crate::manifest::find_program(OsStr::new(name), path(), crate::manifest::ENDINGS)
}

#[cfg(unix)]
mod shell {
    use std::ffi::{OsStr, OsString};
    use std::io::Read;
    use std::os::unix::ffi::OsStringExt;
    use std::process::{Command, Stdio};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    pub const WAIT: Duration = Duration::from_secs(3);
    /// Before it, the files of the user can print what they want.
    const MARK: &str = "push-forward-path-follows";

    /// `env` and not `$PATH`: fish writes a list in its own way.
    pub fn ask(shell: &OsStr, wait: Duration) -> Option<OsString> {
        let mut command = Command::new(shell);
        command
            .arg("-ilc")
            .arg(format!("echo {MARK}; /usr/bin/env"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut command = process_wrap::std::CommandWrap::from(command);
        // what it starts must go too
        command.wrap(process_wrap::std::ProcessGroup::leader());
        let mut child = command.spawn().ok()?;
        let mut from = child.stdout().take()?;
        let (send, said) = channel();
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let _ = from.by_ref().take(1 << 20).read_to_end(&mut all);
            let _ = send.send(all);
        });
        let all = said.recv_timeout(wait).ok();
        // done, or it hangs
        let _ = child.kill();
        let _ = child.wait();
        read(&all?)
    }

    pub(super) fn read(all: &[u8]) -> Option<OsString> {
        let mut lines = all.split(|b| *b == b'\n');
        lines.find(|l| *l == MARK.as_bytes())?;
        let path = lines.find_map(|l| l.strip_prefix(b"PATH="))?;
        Some(OsString::from_vec(path.to_vec())).filter(|p| !p.is_empty())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::folder::tests::Temp;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    fn shell(t: &Temp, text: &str) -> PathBuf {
        let path = t.0.join("shell");
        std::fs::create_dir_all(&t.0).unwrap();
        std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn a_shell_that_prints_more_is_understood() {
        let t = Temp::new();
        let text = "echo PATH=/wrong; export PATH=/of/the/user:/bin; eval \"$2\"";
        let got = shell::ask(shell(&t, text).as_os_str(), Duration::from_secs(10));
        assert_eq!(got.unwrap(), "/of/the/user:/bin");
        assert_eq!(shell::read(b"PATH=/x\n"), None);
    }

    #[test]
    fn a_shell_that_hangs_or_is_not_there_does_not_hold_us() {
        let t = Temp::new();
        let begin = Instant::now();
        let wait = Duration::from_millis(300);
        // its child holds the pipe open
        let hangs = shell(&t, "sleep 30 & sleep 30");
        assert_eq!(shell::ask(hangs.as_os_str(), wait), None);
        assert_eq!(shell::ask(OsStr::new("/no/such/shell"), wait), None);
        assert!(begin.elapsed().as_secs() < 5);
    }

    #[test]
    fn each_folder_once_and_the_shell_first() {
        let got = together(Some("/a:/bin:rel:/a".into()), OsStr::new("/bin:/b"));
        assert_eq!(got, "/a:/bin:/b:/opt/homebrew/bin:/usr/local/bin");
        let got = together(None, OsStr::new("/bin"));
        assert_eq!(got, "/bin:/opt/homebrew/bin:/usr/local/bin");
    }
}
