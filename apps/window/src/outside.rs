//! Opens an address in the browser of the user.

use std::process::{Command, Stdio};

/// Where users get help. Also in `page/app.js`.
const DISCORD: &str = "https://discord.gg/8y6aYxy9nU";

/// Text of the catalog comes here: only pages of GitHub, and our own Discord.
pub fn may_open(address: &str) -> bool {
    if address == DISCORD {
        return true;
    }
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"-._~/%#".contains(&b);
    let path = address.strip_prefix("https://github.com/");
    path.is_some_and(|p| p.len() < 500 && p.bytes().all(fine))
}

/// `address`: one of ours, or [`may_open`]. Never a shell.
pub fn open(address: &str) -> Result<(), String> {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("/usr/bin/open")
    } else if cfg!(windows) {
        let mut command = Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else {
        Command::new("xdg-open")
    };
    let command = command.arg(address);
    let command = command.stdin(Stdio::null()).stdout(Stdio::null());
    let mut child = command
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("no browser: {e}. The address is {address}"))?;
    // else it stays in the list of processes
    std::thread::spawn(move || _ = child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_github_and_our_discord() {
        let good = super::may_open;
        assert!(good("https://discord.gg/8y6aYxy9nU"));
        assert!(good("https://github.com/a/b/releases/tag/v1.0"));
        for bad in [
            "https://github.com.x.org/",
            "https://discord.gg/another",
            "https://discord.gg/8y6aYxy9nU/x",
            "http://github.com/a",
            "https://github.com/a b",
            "https://github.com/a&calc",
            "https://github.com/a?x=\"y\"",
            "file:///etc/passwd",
            "-a",
        ] {
            assert!(!good(bad), "{bad}");
        }
    }
}
