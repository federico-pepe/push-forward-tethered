# Phase 1: Shared Button Map Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One crate in `push-forward` that knows every button, pad and touch sensor of Push 2 and Push 3, and builds on macOS, Windows and Linux.

**Architecture:** `push-midi/src/buttons.rs` moves unchanged into a new crate, `push-map`, without dependencies. `push-midi` re-exports it as `push_midi::buttons`, so no user of it changes a line. A second module, `model`, adds what depends on the model: names, encoders, lights.

**Tech Stack:** Rust 1.92.0, edition 2024, no dependencies.

**Spec:** [2026-12-29-roadmap.md](2026-12-29-roadmap.md), phase 1. Source of the names: `~/Developer/push-tethered-app/internal/pushmap/`.

## Global Constraints

- The work is in `~/Developer/push-forward` (GitHub `keremimo/push-forward`), on a branch, through a pull request. This plan stays here.
- Always the `federico-pepe` account. Name, email and remote are set in that clone (2026-12-29). Before a `gh` write, `gh api user --jq .login` must say `federico-pepe`.
- No commit, push or pull request without the owner's word.
- `#![forbid(unsafe_code)]`, `publish = false`, `license = "MIT"`.
- `push_midi::buttons::*` keeps every name, type and value. `tests/recorded.rs` passes unchanged.
- Rules of that repo: `caveman` skill for comments, `simple-english` for docs, docs in the same commit, rebuilt programs in the same commit.

## Review Focus

1. An add-on that uses `push_midi::buttons as b` still compiles, unchanged. (Task 1)
2. Controller 15 on Push 3 is a press with the value 127, never a turn by -1. (Task 2)
3. A light for a button that Push 2 lacks is not in its list. (Task 2)
4. An unknown number gives no name and no panic, for all 256 values. (Task 2)
5. A Docker build that copies only named folders finds the new crate. (Task 3)

---

### Task 1: The crate `push-map`

**Files:**
- Create: `crates/push-map/Cargo.toml`, `crates/push-map/src/lib.rs`
- Move: `crates/push-midi/src/buttons.rs` to `crates/push-map/src/buttons.rs` (`git mv`, no other change but the doc comment "Push 3's" stays)
- Modify: `Cargo.toml` (`members`), `crates/push-midi/Cargo.toml` (`push-map = { path = "../push-map" }`), `crates/push-midi/src/lib.rs`

**Interfaces:**
- Produces: `push_map::buttons::*`, and `push_midi::buttons` as `pub use push_map::buttons;`

- [ ] **Step 1:** Run `cargo test --locked -p push-midi -p push-app`. Expected: pass. Note the number of tests.
- [ ] **Step 2:** Create the crate, move the file, replace `pub mod buttons;` in `push-midi` by the re-export.
- [ ] **Step 3:** Run `cargo test -p push-map -p push-midi -p push-app`. Expected: pass, the same number of tests as in step 1, `Cargo.lock` has `push-map` and nothing else new.
- [ ] **Step 4:** Run `rustup target add x86_64-pc-windows-msvc`, then `cargo check -p push-map --target x86_64-pc-windows-msvc`. Expected: no error.
- [ ] **Step 5:** Commit together with task 3: the committed programs must fit their sources.

### Task 2: What differs between the models

**Files:**
- Create: `crates/push-map/src/model.rs` (tests in the same file)
- Modify: `crates/push-map/src/lib.rs`

**Interfaces:**
- Produces, all exported from the root of the crate:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model { Push2, Push3 }

impl Model {
    pub fn from_product(id: u16) -> Option<Model>;     // 0x1967, 0x1969
    pub fn name(self) -> &'static str;                 // "Push 2", "Push 3"
    pub fn is_encoder(self, cc: u8) -> bool;
    /// Buttons and encoders. None: this Push does not have it.
    pub fn control(self, cc: u8) -> Option<&'static str>;
    /// Touch sensors. None for pads.
    pub fn touch(self, note: u8) -> Option<&'static str>;
    /// Every named control that is no encoder, in order of number.
    pub fn lights(self) -> impl Iterator<Item = u8>;
}
```

The names are part of the add-on protocol. Copy them letter by letter from `buttonNames` and `touchNames` in `pushmap/buttons.go` and `touch.go`. What differs:

| Number | Push 2 | Push 3 |
|---|---|---|
| Controller 15 | `Swing encoder turn`, an encoder | `Tempo encoder press` |
| 52 | `Master` | none |
| 53 | `Stop Clip` | none |
| 87 | `New` | none |
| 111 | `Browse` | `Volume encoder press` |
| 70 (jog wheel) | none, no encoder | `Jog wheel turn`, an encoder |
| 80, 81, 82, 83, 91, 92, 93, 94, 95 | none | as in `buttonNames` |
| Touch note 9 | `Swing encoder touch` | none |
| Touch notes 11, 13 | none | `Jog wheel touch`, `D-Pad center touch` |

The Go code gives Push 2 the names of touch notes 11 and 13 too. It has neither control, so here they are none.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn controller_15_and_111_differ() {
    assert!(Model::Push2.is_encoder(15) && !Model::Push3.is_encoder(15));
    assert_eq!(Model::Push2.control(15), Some("Swing encoder turn"));
    assert_eq!(Model::Push3.control(15), Some("Tempo encoder press"));
    assert_eq!(Model::Push2.control(111), Some("Browse"));
    assert_eq!(Model::Push3.control(111), Some("Volume encoder press"));
}

#[test]
fn a_push_names_only_what_it_has() {
    for cc in [70, 80, 81, 82, 83, 91, 92, 93, 94, 95] {
        assert_eq!(Model::Push2.control(cc), None, "{cc}");
        assert!(Model::Push3.control(cc).is_some(), "{cc}");
    }
    for cc in [52, 53, 87] {
        assert!(Model::Push2.control(cc).is_some(), "{cc}");
        assert_eq!(Model::Push3.control(cc), None, "{cc}");
    }
    assert!(!Model::Push2.is_encoder(70) && Model::Push3.is_encoder(70));
    assert_eq!(Model::Push2.touch(9), Some("Swing encoder touch"));
    assert_eq!(Model::Push3.touch(9), None);
}

#[test]
fn every_number_is_safe_and_names_are_ascii() {
    for model in [Model::Push2, Model::Push3] {
        for n in 0..=255 {
            for name in [model.control(n), model.touch(n)].into_iter().flatten() {
                assert!(name.is_ascii() && !name.is_empty());
            }
            assert!(!(36..=99).contains(&n) || model.touch(n).is_none());
        }
    }
}

#[test]
fn lights_are_buttons_only() {
    for model in [Model::Push2, Model::Push3] {
        let all: Vec<u8> = model.lights().collect();
        assert!(all.is_sorted() && all.iter().all(|&cc| !model.is_encoder(cc)));
        assert!((20..=27).chain(102..=109).all(|cc| all.contains(&cc)));
    }
    // LIGHTS has no 15 and 111: presses without a light. Harmless to darken, as in Go
    assert!(crate::buttons::LIGHTS.iter().all(|&cc| Model::Push3.lights().any(|l| l == cc)));
}
```

- [ ] **Step 2:** Run `cargo test -p push-map`. Expected: does not compile, `Model` is missing.
- [ ] **Step 3:** Implement `model.rs` with the signatures above. One `match` per function, using the constants of `buttons`.
- [ ] **Step 4:** Compare the names with Go once: a temporary Go test in the scratch folder's clone of `push-tethered-app` prints `ButtonNameFor` and `TouchNameFor` for both devices and 0 to 127. An example `crates/push-map/examples/names.rs` prints the same lines. `diff` shows only Push 2's touch notes 11 and 13.
- [ ] **Step 5:** Run `cargo test -p push-map && cargo clippy -p push-map --all-targets -- -D warnings`. Expected: pass.

### Task 3: Build lists, docs, programs

**Files:**
- Modify: `Makefile` (`CRATES`, `BOX_RUST`), `scripts/program-sources.sh` (`FOLDERS`), `CLAUDE.md` (shared crates, test command), `docs/architecture.md` (table and text of the shared crates), `docs/scripts.md` (list of sources), `docs/adding-a-hack.md` (table), `CHANGELOG.md`
- Rebuild: `hacks/push-manager/push-manager`, `push-manager.sources`, `hacks/push-catalog/push-catalog`

- [ ] **Step 1:** Add `push-map` in every place where `git grep -n push-midi` lists crates to copy, test or hash.
- [ ] **Step 2:** CHANGELOG, under `Unreleased`, `Added`: "For add-ons in Rust: the crate `push-map` has the names and numbers of the controls of Push 2 and Push 3, and builds on every system. `push_midi::buttons` stays as it is."
- [ ] **Step 3:** Run `make -C hacks/push-manager && make -C hacks/push-catalog && sh scripts/program-sources.sh check`. Expected: no warning.
- [ ] **Step 4:** Run `make test`, `make test-scripts`, `make test-hacks` and `make -C hacks/push-manager test-rust`. Expected: all pass. If one fails, run it on `main` too before looking for the cause here.
- [ ] **Step 5:** With the owner's word: commit all three tasks, push the branch `push-map`, open the pull request.

### Task 4: Take it here

**Files:**
- Modify: `Cargo.toml` (`push-map` next to `push-draw`, both with the same new `rev`), `crates/push-tether/Cargo.toml`, `crates/push-tether/src/lib.rs`, `event.rs`, `surface.rs`

- [ ] **Step 1:** In `push-tether`, delete `Model`, `is_encoder` and `buttons()`. Use `push_map::Model` and export it as `push_tether::Model`.
- [ ] **Step 2:** Run `cargo test && cargo clippy --all-targets -- -D warnings`. Expected: pass. The test of `buttons()` goes away with it, `controller_15_differs` stays.
- [ ] **Step 3:** Before the merge, `rev` may name the last commit of the branch. After it, take the commit on `main`.

**Done when:** the pull request is merged, and `push-tether` has no table of its own.
