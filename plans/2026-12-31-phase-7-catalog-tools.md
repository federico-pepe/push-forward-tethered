# Phase 7: Catalog and Tools Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Install and update add-ons from the catalog, see if there is a newer app, watch the screen of the Push in a browser, and record it to a file.

**Architecture:** Two new crates. `push-catalog` is the only code that uses the internet. It gives a downloaded file to `push_host::install`, which does the rest as today. `push-view` gets each picture that the host has drawn, and gives it to a browser or a file. It works on threads of its own, so a slow browser or disk never holds up the Push. The desktop app of phase 8 uses both crates as they are.

**Tech Stack:** Rust 1.92.0. New: `ureq` 3.6 (HTTPS), `sha2`, `png`, `gif`. `ffmpeg` on the computer of the user, only for `.mp4` and `.mov`.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 7, and `internal/{catalog,updatecheck,mirror,capture}` in `push-tethered-app` at `7fbeba7`.

**Needs:** phase 6. A Push 3 for Task 6.

## Decisions for the owner

1. **The catalog is in this repo:** [catalog/catalog.json](../catalog/catalog.json). The owner made the repo public on 2026-12-31, so everybody can read it. It has two add-ons today, `knobs-js` and `bcaseq`. The address is in one place in the code. The Go app keeps its own copy.
2. **We compare each download with the SHA-256 that GitHub gives for it.** The Go app did not. This finds a damaged or cut file. It does not make an add-on safe: who installs one trusts its author, as today. `install` says this in one line.
3. **An update keeps the files of the user, and the version before goes to `old-add-ons`.** This is what `install --replace` does since phase 4. Nothing is updated without a command of the user.
4. **The check for a new app stays silent until there is a release.** `version --check` asks GitHub, and only this command does. Today the answer is always "no newer release", because there is none. Phase 8 puts the check into the window, with its switch.
5. **The mirror is off until you ask for it:** `run ADD-ON --mirror`. In the Go app it was always on, at port 3000, which many other programs use. Ours is at port 7790, or at `--mirror PORT`. Only this computer can open it. In the app with windows (phase 8), the mirror is always on (decided by the owner on 2026-12-31).
6. **Recording: `run ADD-ON --record FILE`**, with `.gif`, `.mp4` or `.mov`. An existing file is never written over. The Go app did that.
7. **Of the ten probes of the Go app, none is ported.** What they did is in `devices`, `run --user-mode`, `proto flash`, `proto ports` and `monitor`, or the question is answered. One new one: `proto listen` shows the raw MIDI of the Push. Without such a listener, we could not find the fault in `padpointer` on 2026-12-31.

## Differences from the Go app

| Part | Go app | Here | Why |
|---|---|---|---|
| Versions of add-ons | `1.0.0-beta` and `1.0.0` counted as equal | The order of semver, as the check for the app has it | One comparison for both. The final release was never offered |
| Versions that are no numbers | Compared as text: "different" could mean "older" | Different is shown, but not called newer | We do not know |
| Id in the download is not the id in the catalog | It was installed under its other id | Refused | The user did not ask for that one |
| Id of a built-in module in the catalog | Install failed late | Shown as not usable | Reserved since phase 6 |
| Broken entry in the catalog | The whole catalog was refused | Only this entry is left out, with a line | One fault must not hide the others |
| No internet | The catalog was empty | The last catalog is shown, and we say how old it is | |
| Picture for the browser | Made twice as large by the app | Sent as it is, the page makes it larger without blur | Less work in the app |
| Recording: `ffmpeg` is slow or ends | The Push waited, or got an error for each picture | Pictures are left out and counted, or the recording ends with one line. The Push goes on | The Push comes first |
| `.gif` | All pictures in memory, 60 seconds at most, and no word about it | Written as it goes, no limit | |

## Global Constraints

- Only `push-catalog` opens a connection to the internet, and only after a command of the user.
- Only `https`. Also after a redirect. One exception, for tests and authors: if the catalog itself is on this computer (`http://127.0.0.1`), its files can be there too.
- Requests carry no name of the user, the computer or the Push. The `User-Agent` is `push-forward-tethered`.
- Limits: 5 seconds and 1 MB for a catalog or an answer of GitHub, 60 seconds and 50 MB for a download.
- An id from the internet is checked with `good_id` before it gets into a path or a command. A `github_repo` is `owner/name` with letters, digits, `.`, `_` and `-`.
- Text from the internet can hold control characters. The terminal gets it through `plain`.
- The mirror listens on `127.0.0.1` only, and answers only if `Host` is `127.0.0.1` or `localhost` with our port. Else a page on the internet could read the screen through a made-up name.
- `host.draw` and `screen.show` never wait for a browser, a file or `ffmpeg`.
- Without a viewer and a recording, a picture costs nothing more than now.
- No test asks the internet, or opens the real settings folder. Each has a small server of its own on `127.0.0.1`.
- Comments in code: `caveman` skill. Documents: `simple-english` skill.

## Files

- `crates/push-catalog/`: `src/lib.rs` (`Catalog`, `Entry`, `Shop`), `src/web.rs` (requests, limits), `src/version.rs`, `src/cache.rs`, `src/tests.rs`.
- `crates/push-view/`: `src/lib.rs`, `src/mirror.rs`, `src/page.html`, `src/record.rs`, `tests/{mirror,record}.rs`.
- `crates/push-frame/src/json.rs`: nothing new. The reader is public since phase 6.
- `crates/push-host/src/{session,install}.rs`: a place for the picture, and `install_wanted` with the id that we expect.
- `apps/cli/src/main.rs`: the new commands. `apps/proto/src/main.rs`: `listen`.
- `docs/catalog.md` (new: for users, and how an author gets an add-on in), `README.md`, `CLAUDE.md`, roadmap, `docs/hardware-results.md`.

## Commands

```
push-forward-tethered catalog                  add-ons that you can get, and their versions
push-forward-tethered install ADD-ON           from the catalog. A path has a / or \ in it, or ends in .tar.gz or .tgz
push-forward-tethered update [ADD-ON]          without a name: only shows what is newer
push-forward-tethered version --check          is there a newer app?
push-forward-tethered run ADD-ON --mirror [PORT] --record FILE
proto listen [--seconds N]                     raw MIDI of each Push. Sends nothing
```

`install NAME` takes a folder `NAME` if there is one, as today. Else it looks in the catalog.

`--catalog ADDRESS` takes another catalog, so that an author can try an entry first.

## Review Focus

- The internet goes away in the middle of a download. Expected: an error, no half add-on, the installed one still works.
- Wi-Fi is on, but there is no internet, or a hotel page answers in place of GitHub. Expected: an end after 5 seconds, a clear line, no page of the hotel in the cache.
- GitHub refuses, because there were 60 requests in this hour. Expected: the versions from the cache, and a line that says when to try again.
- The browser with the mirror is closed, sleeps, or stays open after the app has ended and started again. Expected: the Push does not notice, and the page goes on by itself.
- The disk gets full during a recording. Expected: one line, the Push goes on, the part until then can be opened if the format allows it.

---

### Task 1: Versions, catalog and cache

**Files:** Create `crates/push-catalog/`.

**Interfaces:**
- Produces: `newer(a: &str, b: &str) -> Option<bool>` (None: cannot say). `Catalog::read(text: &str) -> Result<Catalog, String>`. `left_out` in it are the entries left out, with the reason. `Entry { id, name, description, author, homepage, repo, asset }`.
- Produces: `Shop::new(folder: &Path, address: &str) -> Shop`, `shop.catalog() -> Result<Catalog, String>`, `shop.latest(&Entry)` and `shop.latest_now(&Entry) -> Result<String, String>`, `shop.fetch(&Entry, to: &Path) -> Result<Release, String>`. `Release { version, compared: bool }`.

- [x] **Step 1: HTTPS first.** `ureq` with `native-tls` on macOS and Windows. On Linux `rustls` with `ring`, because the other way needs OpenSSL there. Tried on 2026-12-31: `rustls` stops our Windows check on a Mac (it needs a C compiler for Windows), `native-tls` does not. Expected: clippy for `x86_64-pc-windows-msvc` passes. **If it does not, stop and choose again.**
- [x] **Step 2: Write the failing tests:**
  - `versions`: the cases of `updatecheck_test.go` and `catalog_test.go`, but for the first two rows of the table. `v1.0.0` equals `1.0.0`.
  - `reads_the_real_catalog`: a copy of `catalog.json` of 2026-12-31. `another_catalog_version_is_refused`. `one_bad_entry_does_not_hide_the_others` (id `../x`, repo `a/b/c`, no asset).
  - `asks_once_in_six_hours`, `unchanged_costs_nothing` (`If-None-Match`, 304), `offline_shows_the_last`, `a_page_that_is_no_json_does_not_reach_the_cache`, `a_damaged_cache_is_no_cache`.
  - `a_wrong_hash_is_refused`, `too_large_is_refused` (also without `Content-Length`), `a_cut_download_is_refused`, `http_is_refused` (also after a redirect).
- [x] **Step 3:** `cargo test -p push-catalog`. Expected: does not compile.
- [x] **Step 4:** Write it. The cache is one file, `catalog-cache.json`, written to a new file and renamed. A fault in it is never an error for the user.
- [x] **Step 5:** The same command. Expected: all pass.

### Task 2: Commands for the catalog

**Files:** Modify `apps/cli/src/main.rs`, `crates/push-host/src/install.rs`.

**Interfaces:**
- Consumes: `Shop` of Task 1.
- Produces: `install_wanted(folder, from, replace, reserved, wanted: &str)`: refuses another id than `wanted`.

- [x] **Step 1: Write the failing tests:** `another_id_than_wanted_is_refused` in `install.rs`. In `apps/cli/tests/catalog.rs`, with the real program and a server on `127.0.0.1`: `installs_and_updates` (a file that the user made is still there, the version before is in `old-add-ons`), `update_without_a_name_changes_nothing`, `an_update_that_fails_leaves_the_old_one`, `a_folder_comes_before_the_catalog`, `a_newer_one_that_is_installed_stays`.
- [x] **Step 2:** Expected: they fail.
- [x] **Step 3:** Write it. `http://127.0.0.1` counts only if the catalog is there too, in each build.
- [x] **Step 4:** Expected: all pass. Then once by hand with the real catalog and `--folder` in the temporary folder: `catalog`, `install knobs-js`, `update`.

### Task 3: Check for a newer app

- [x] **Step 1: Write the failing tests:** the cases of `updatecheck_test.go`: the highest version counts, not the first in the list. No draft. A final version is only offered final ones. A 404 is "no release yet", not an error.
- [x] **Step 2:** Write `shop.newer_app(current: &str) -> Result<Option<NewApp>, String>` and `version --check`. It shows the address, and downloads nothing.
- [x] **Step 3:** Expected: all pass.

### Task 4: Mirror

**Files:** Create `crates/push-view/`. Modify `crates/push-host/src/session.rs`.

**Interfaces:**
- Produces: `session::run(..., show: &mut dyn FnMut(&Canvas))`, called after each `host.draw`. `Mirror::open(port: u16) -> Result<Mirror, String>`, `mirror.address()`, `mirror.show(&Canvas)`.

- [x] **Step 1: Write the failing tests:** `the_picture_is_exact` (PNG back to pixels), `waits_for_a_change` (an answer without a picture after 1 second), `no_viewer_no_work`, `another_host_name_is_refused`, `only_get`, `a_viewer_that_never_reads_holds_nobody`, `100_open_connections_are_the_end` (more are closed), `a_port_in_use_is_said_and_the_push_runs`.
- [x] **Step 2:** Expected: does not compile.
- [x] **Step 3:** Write it with `std::net`, HTTP/1.1, one answer for each connection. The page asks for one picture after the other, as in the Go app: a stream was one picture late in Chrome.
- [x] **Step 4:** Expected: all pass. Measure `show` with and without a viewer. Expected: below 0.1 ms without, below 2 ms with one.

### Task 5: Recording and `proto listen`

**Files:** Create `crates/push-view/src/record.rs`. Modify `apps/proto/src/main.rs`.

**Interfaces:**
- Produces: `Recorder::open(file: &Path, say) -> Result<Recorder, String>`, `recorder.show(&Canvas)`. `Recorder::close(self) -> Result<Recorded, String>` with the number of pictures written and left out.

- [x] **Step 1: Write the failing tests:** `gif_can_be_read_back` (size, number of pictures, time), `an_existing_file_stays`, `another_ending_is_refused`, `without_ffmpeg_we_say_so` (a `PATH` without it), `a_slow_ffmpeg_leaves_pictures_out` and `an_ffmpeg_that_ends_ends_the_recording` (a small program of ours in its place), `the_colors_are_those_of_the_panel` (5, 6 and 5 bits).
- [x] **Step 2:** Expected: does not compile.
- [x] **Step 3:** Write it. The thread of the recorder has a queue of 30 pictures. Pictures come 30 times a second, a `.gif` takes each third one. `close` waits 10 seconds at most for `ffmpeg`.
- [x] **Step 4:** Expected: all pass. With the real `ffmpeg`, if there is one: record 3 seconds, `ffprobe` says 960x160.
- [x] **Step 5:** `proto listen`: opens the inputs of each Push, and prints time, port and bytes. No Active Sensing. It has no output, so it cannot send.

### Task 6: Guide, review, and the Push

- [x] **Step 1:** `docs/catalog.md`, `README.md`, `CLAUDE.md`, roadmap.
- [x] **Step 2:** All tests, clippy with `-D warnings` for macOS and Windows, `cargo fmt --check`.
- [x] **Step 3:** One review of the whole branch by a fresh reviewer. Repair what is important.
  Done on 2026-12-31: 5 important findings and 9 small ones are repaired. Left as they are: a local program can hold a place of the mirror by sending very slowly. Ctrl-C during a download leaves a file of 50 MB at most in the temporary folder. If ffmpeg needs more than 10 seconds at the end, the video is lost.
- [x] **Step 4: On a Push 3.** The owner looks:

| Do | What must happen |
|---|---|
| `catalog`, `install knobs-js`, `run knobs-js` | Two add-ons with versions, then the knobs are on the Push |
| `run ui-demo --mirror`, open the address, go through the pages | The browser shows the same as the Push, at once |
| Close the browser, open it again | Nothing changes on the Push. The picture is back |
| `run seq --record a.mp4`, 10 seconds, Ctrl-C. The same with `a.gif` | Both files play, with the right speed |

- [x] **Step 5:** With the owner's word: commit, push, pull request. The GitHub build must run before the merge of phase 8 at the latest: phases 6 and 7 were not built on Linux and Windows.

**Done when:** an add-on from the catalog runs on a Push, the mirror and both kinds of recording work, and all tests pass on macOS.
