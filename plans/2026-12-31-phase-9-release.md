# Phase 9: Release and Switch Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A user downloads one file, installs the app without a terminal, and finds the add-ons and settings of the Go app in it.

**Architecture:** Tauri's own tool makes the packages from the program that cargo builds. One script, `tools/package.sh`, does this on each system, so a package from a Mac at home and one from GitHub are made in the same way. A tag starts a GitHub workflow that builds, tests and packs, and puts all files into a **draft** release. Only the owner publishes it.

**Tech Stack:** Rust 1.92.0, `tauri-cli` 2.13.1 (the ready program from its GitHub release, compared with a fixed SHA-256), `cargo-about` for the licenses. No Node, no new crate in the app.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 9. The owner's rules of 2026-12-31: the app works by itself, the download has only the app, and **there is no signature for macOS**.

**Needs:** phase 8. For Task 6: the Mac, the Windows VM and Linux Mint, each with a Push 3.

## Tried before this plan (2026-12-31, on a Mac with macOS 15.7)

| Question | Answer |
|---|---|
| Does Tauri's tool pack a program that is already built? | Yes: `cargo-tauri bundle` makes a `.app` and a `.dmg` of 4.5 MB from our program of 13 MB, in a few seconds |
| Is the app valid without an account at Apple? | Yes, with `signingIdentity: "-"` (ad hoc). `codesign --verify --deep --strict` passes. Apple Silicon starts no program without at least this |
| Does macOS accept it after a download? | No. `spctl` says "rejected". The user must allow it by hand, see below. What the dialogs say is not tried yet: Task 1 |
| What does Tauri's Windows installer do if the app runs? | From its source: it ends the program. Then the lights of the Push stay on. A hook of ours runs before that |
| What does its uninstaller delete? | From its source: with a checkbox, the folders with the name of our identifier. Our add-ons and settings are in `push-forward-tethered`, so they stay |
| Which Linux can start our program? | One that is at least as new as the system of the build. Ubuntu 24.04 is too new for Linux Mint 21, Debian 12 and Raspberry Pi OS 12. GitHub removes its Ubuntu 22.04 in April 2027 |
| Do we ship a font that we may not? | No. The only fonts are Tamzen and basicfont, and both are free. Their notices must come along |

## macOS without a signature

What we can do, and what we cannot:

- The app is signed ad hoc. So macOS says that it cannot verify the app, and not that the app is damaged.
- The user allows it once: open the app, close the message, then **System Settings > Privacy & Security > Open Anyway**, with the password of the Mac. Since macOS 15, a click with the Control key is no way around this.
- **This comes back with each update**, because each download is a new app for macOS.
- For users of the terminal, one line does the same: `xattr -d com.apple.quarantine "/Applications/PushForward Tethered.app"`.
- A Mac that a company manages can forbid it. Then there is no way.

The release page, the README and `docs/install.md` say this **before** the download, with pictures of the real dialogs. We never tell a user to switch Gatekeeper off for all apps.

If the owner gets an Apple account one day, only `signingIdentity` and three secrets of the workflow change.

## Decisions for the owner

1. **The first version is `v0.1.0-beta`** (the owner, 2026-12-31). GitHub marks it as a pre-release. We test the same packages before, from a build by hand. In a `.deb` the version is `0.1.0~beta`: for Debian, `0.1.0-beta` is newer than `0.1.0`, so the final version would not replace it.
2. **A tag makes a draft, the owner publishes.** No script and no workflow publishes. A published version is offered to all who have the app.
3. **macOS: only Apple Silicon**, as in the Go app. Intel would double the build time on a Mac, and nobody can test it here.
4. **Windows: an installer for one user**, without administrator rights, not signed. SmartScreen warns: **More info > Run anyway**. If WebView2 is missing, the installer downloads it. An installer with WebView2 inside is 127 MB larger, so we do not make one. SignPath gives signatures to open projects for free: a later step, not this phase.
5. **Linux: `.deb` and `.AppImage`, for x64 and ARM.** We build in a container of Ubuntu 22.04, so they start on systems from 2022 on. The `.deb` brings the USB rule. The `.AppImage` cannot, so the app shows the line to add.
6. **No update from inside the app.** It says that there is a newer version and opens the page, as now.
7. **The Go app gets one last release without programs**: `v0.3.0`. Its update check offers it to all users, and the page says where to go. Then its README says that it is finished. The repo is not deleted, and not archived for the first weeks, so that users can still write to us.
8. **`feat/audiostat-probe` in the Go app stays behind** (the owner, 2026-12-31): the app does not need its result. The branch is not deleted.

## Where the work stands (2027-01-01)

Tasks 1 to 7 are done. The owner tested the packages from GitHub with a Push 3 on macOS, Windows and Linux Mint, and all worked. After these tests came the line about Ableton and the links to GitHub and Discord, in the window and in the settings. `v0.1.0-beta` is published since 2027-01-01, from the draft of `release.yml`. A test app with version 0.0.9-beta showed it and opened the right page. Open: the switch of the Go app and the roadmap (Task 8, Steps 5 and 6).

What we found on the way:

- Ubuntu 24.04 took `liboss4-salsa-asound2` for `libasound2`, and the app did not start. The `.deb` now names `libasound2t64` first.
- `licenses.txt` is one text for all systems and is compiled into the app, in place of a file in each package. A release compares it.
- Old notes said controller 52 is Master and 53 is Stop Clip on a Push 2. Our code has 28 and 29, compared with a real Push 2. The documents follow the code.
- Not solved: old notes say that Play on a Push 3 has colors. `push-map` says that it is white only. See `docs/hardware/lights.md`.

## Global Constraints

- Only the owner pushes a tag and publishes. No workflow has the right to write, but for the one job that makes the draft.
- A release is built without a cache and from the tag alone. Actions that are not from GitHub are not used in it.
- The version is in one place: `[workspace.package]` in `Cargo.toml`. A tag that differs stops the build.
- A package never has the feature `made-up` in it.
- The lights of the Push go off on each way out, also when an installer replaces the app.
- No installer touches the folder `push-forward-tethered` or `push-tethered-app`.
- `keremimo/push-forward` and its rules do not change.
- Documents: `simple-english` skill. Comments in code: `caveman` skill. No private data in files, commits or pictures.

## Files

- `Cargo.toml`, `apps/{cli,window}/Cargo.toml`: one version, license.
- `apps/window/tauri.conf.json`: `bundle`. `apps/window/installer/`: `hooks.nsh` (Windows), `70-pushforward-tethered.rules` and `postinst.sh` (Linux).
- `tools/package.sh` (new), `tools/tauri-cli.sha256` (new). `tools/app.sh` goes: the new script does more.
- `about.toml`, `about.hbs` (new): the list of licenses.
- `.github/workflows/build.yml`: packages in the download. `.github/workflows/release.yml` (new).
- `docs/install.md`, `docs/hardware/*.md` (new), `docs/app.md`, `README.md`, `CLAUDE.md`, `CHANGELOG.md` (new), roadmap.
- In `push-tethered-app`: `README.md`, `MANUAL.md`, `CHANGELOG.md`.

## Review Focus

- An update while the app runs with a Push. Expected: the app ends in its normal way, the lights go off, and the new version starts with the same add-ons.
- A Mac that never saw the app, with the file from a browser. Expected: exactly the dialogs of `docs/install.md`.
- A user who has the Go app too. Expected: the add-ons and settings are copied once, and the old folder does not change.
- The app is started from the `.dmg` and not from Applications. Expected: it works, and nothing of it stays on the `.dmg`.
- Linux without the USB rule. Expected: the window says what to do, and MIDI works.

---

### Task 1: One version, and the `.dmg`

First, because macOS without a signature is the open risk.

**Files:** Modify `Cargo.toml`, `apps/{cli,window}/Cargo.toml`, `apps/window/tauri.conf.json`. Create `tools/package.sh`, `tools/tauri-cli.sha256`. Delete `tools/app.sh`.

**Interfaces:** Produces `tools/package.sh [OUT]`: builds, packs for this system, writes into `OUT` (`dist` if it is missing), and prints each file. The names are `PushForward-Tethered-VERSION-SYSTEM.EXT`, with `macos-arm64.dmg`, `windows-x64-setup.exe`, `linux-x64.deb`, `linux-x64.AppImage`, `linux-arm64.deb`, `linux-arm64.AppImage`.

- [x] **Step 1:** `[workspace.package] version = "0.1.0-beta"`, `license = "MIT"`, and `version.workspace = true` in both apps. Expected: `cargo pkgid` gives 0.1.0-beta for both, and `cargo test --locked` passes.
- [x] **Step 2:** `bundle` in `tauri.conf.json`: `active`, category `Music`, copyright, `macOS.signingIdentity` `"-"`, `macOS.minimumSystemVersion` `"11.0"`.
- [x] **Step 3:** `tools/package.sh` for macOS. It downloads `cargo-tauri` 2.13.1 into `target/`, compares it with `tools/tauri-cli.sha256`, and stops if they differ. After the build: `tools/only-the-system.sh`, `codesign --verify --deep --strict`, and the program must not have the feature `made-up`. Expected: one `.dmg` of about 5 MB.
- [x] **Step 4:** Change one byte of the downloaded tool. Expected: the script stops and packs nothing.
- [x] **Step 5: The owner, on the Mac** (2026-12-31: worked, all steps)**:** download the `.dmg` with a browser, so that macOS marks it. Install it, open it, and allow it. Take a picture of each dialog. **If macOS says "damaged", stop: then the ad-hoc way does not work, and we choose again.** Connect the Push 3, run a Node add-on and a built-in one, record once, quit. Expected: all as in phase 8.

### Task 2: Windows installer

**Files:** Modify `tauri.conf.json`, `tools/package.sh`. Create `apps/window/installer/hooks.nsh`.

- [x] **Step 1:** `bundle.windows`: `nsis.installMode` `currentUser`, `webviewInstallMode` `downloadBootstrapper`, `installerHooks`. Only `nsis`, no `.msi`.
- [x] **Step 2:** `NSIS_HOOK_PREINSTALL` and `NSIS_HOOK_PREUNINSTALL`: find the window of the app, send it `WM_CLOSE`, and wait 20 seconds at most until its process is gone. The app needs 6 seconds, and 11 more if it still writes a recording. After that, Tauri's own question comes.
- [x] **Step 3:** `tools/package.sh` in the Git Bash of GitHub. After the build, install with `/S`, look that the program is there, uninstall with `/S`, and look that a file in `%AppData%\push-forward-tethered` is still there. Expected: ok on `windows-latest`.

### Task 3: Linux packages

**Files:** Modify `tauri.conf.json`, `tools/{package,linux}.sh`. Create `apps/window/installer/70-pushforward-tethered.rules`, `postinst.sh`.

- [x] **Step 1:** In Docker with Ubuntu 22.04: `cargo build --release -p push-forward-tethered-app`. **If it does not build, stop:** then Ubuntu 24.04 is the oldest system, and the guide says so.
- [x] **Step 2:** The rule: `SUBSYSTEM=="usb", ATTR{idVendor}=="2982", TAG+="uaccess"`. It gives the Push only to the user in front of the computer. The number must be below 73, else `uaccess` has no effect. `postinst.sh` loads the rules again, and is no error if there is no `udevadm`, as in a container.
- [x] **Step 3:** `.deb` with `depends`: ALSA too, because Tauri only adds WebKitGTK and GTK. Expected: `apt-get install ./FILE.deb` in fresh containers of Ubuntu 22.04, Ubuntu 24.04 and Debian 12 installs all that is needed, and `push-forward-tethered-app module monitor` answers `init`.
- [x] **Step 4:** `.AppImage` with `APPIMAGE_EXTRACT_AND_RUN=1`, because a container has no FUSE. Tauri downloads more tools for this, and one of them has no fixed version. Write that into `CLAUDE.md`. Expected: `FILE.AppImage module monitor` answers `init` in the same three containers.
- [x] **Step 5:** In `push-center`: a Push whose screen we have no right to open gets its own state, and the card shows the line to add and a **Copy** button. Test with the made-up hardware: `Denied` gives this state, `Busy` does not.

### Task 4: Licenses

**Files:** Create `about.toml`, `about.hbs`. Modify `tools/package.sh`, `tauri.conf.json`, `apps/window/page/`.

- [x] **Step 1:** `cargo about generate` makes `THIRD-PARTY.html` from the crates that go into the app. `about.toml` lists the licenses that we accept. An unknown one stops the script. The notices of Tamzen, basicfont and, for the `.AppImage`, WebKitGTK (LGPL) are written by hand in `about.hbs`.
- [x] **Step 2:** The file is in each package, and **Settings > Licenses** opens it. Expected: works in all packages, and `tests/page.rs` passes.

### Task 5: The workflow for a release

**Files:** Create `.github/workflows/release.yml`, `CHANGELOG.md`. Modify `build.yml`.

- [x] **Step 1:** `build.yml` uploads what `tools/package.sh` made, not the bare program. The Linux jobs pack in the container of Ubuntu 22.04.
- [x] **Step 2:** `release.yml`, for tags `v*`. First job: the tag is `v` plus the version, the commit is on `main`, and `CHANGELOG.md` has a part for this version. Then the four builds with all tests and packages, without a cache, `contents: read`. The last job, `contents: write`: `SHA256SUMS`, and `gh release create --draft --verify-tag` (with `--prerelease` if the version has a `-`) with the text from `CHANGELOG.md`. If a draft or a release for this tag is there, it stops.
- [x] **Step 3:** The text of the release starts with a table: your computer, your file, and what your system will say. For macOS the steps from above.
- [x] **Step 4:** Commit and push to a branch, then a build by hand with macOS. Expected: 6 packages.

### Task 6: The owner tests the packages

With the files of Task 5, each one downloaded with a browser, with a Push 3:

- [x] **macOS:** as in Task 1, Step 5, but from GitHub.
- [x] **Windows VM:** install, start from the Start menu, no console window, connect, one add-on. Then install again **while the app runs with the Push connected**. Expected: the lights go off, and after it the app starts with the same add-ons.
- [x] **Linux Mint, `.deb`:** remove the old file `/etc/udev/rules.d/99-push-display.rules` first, else it hides a fault of ours. Install with a double click, plug the Push in again. Expected: the screen works at once.
- [x] **Linux Mint, `.AppImage`:** without the `.deb` and without the rule. Expected: the card shows the line. After you add it, the screen works.
- [x] **A user of the Go app:** on a computer with the settings of the Go app. The owner renames the folder `push-forward-tethered`, starts the app, and puts the folder back after the test. Not with `--folder`: this option copies nothing. Expected: the add-ons and saved patterns are there. On Windows the copy worked already (log of 2026-12-31).

### Task 7: Documents

**Files:** Create `docs/install.md`, `docs/hardware/{display,lights,midi-input,live,usb-and-safety,push2-and-push3,xport}.md`. Modify `docs/app.md`, `README.md`, `CLAUDE.md`.

- [x] **Step 1:** `docs/install.md`: one part for each system, with the pictures of Task 1. How to uninstall, and where the settings stay.
- [x] **Step 2:** From `MANUAL.md` into `docs/app.md`, only what is missing there: record MIDI into Live, an external clock, the MIDI sockets of the Push 3, and problems with their solution. Not the parts about buttons that this app does not have.
- [x] **Step 3:** From `docs/protocol/` into `docs/hardware/`: what the Push does, with the date and how we know it. Leave out names of Go files and old faults of our own code. Compare each number with `push-map` and `push-tether`. If they differ, the code is right, because the pixels and lights were seen: write the difference into the plan. From `docs/platform/`: the names of MIDI ports on Windows and Linux.
- [x] **Step 4:** `README.md`: first what it is, a picture, and the download. The terminal and the build come later. "Not made or supported by Ableton" is near the top, as in the Go app. `CLAUDE.md`: how to make a release.

### Task 8: Release and switch

- [x] **Step 1:** All tests on four systems, clippy, `cargo fmt --check`. One review of the whole branch by a fresh reviewer, if the owner agrees. Pull request, and merge after the owner's word. Done without the fresh reviewer.
- [x] **Step 2: The owner:** tags `v0.1.0-beta` on `main` and pushes the tag. The workflow makes the draft.
- [x] **Step 3:** Compare the files of the draft with `SHA256SUMS`, and start each package once more. **The owner publishes.**
- [x] **Step 4:** Start a build with version 0.0.9-beta made for this test (a final version hears only of final ones). Expected: it offers 0.1.0-beta, and the button opens the right page.
- [ ] **Step 5:** In `push-tethered-app`, by pull request: the README says that the app is finished and where the new one is, and `MANUAL.md` starts with the same line. Its own workflow makes a release with programs from each tag, so the owner makes `v0.3.0` in the browser from a tag that does not start it, or we take the `release` job out first. Expected: the Go app 0.2.8 shows the new version, and its button opens our page.
- [ ] **Step 6:** Roadmap: phase 9 is done.

**Done when:** a user of the Go app sees the message there, installs the new app from its page on macOS, Windows or Linux without a terminal, and finds their add-ons and settings.

## Not in this phase

Signatures for macOS and Windows, Intel Macs, Windows on ARM as its own program, Homebrew, winget, Flathub, updates inside the app, and a test on a Raspberry Pi.
