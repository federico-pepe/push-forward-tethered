# Changelog

The versions of PushForward Tethered. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

- The line about a new version has a yellow background.

## [0.1.0-beta] - 2027-01-01

The first version. It replaces `push-tethered-app` 0.2.8.

### New

- An app with a window for macOS, Windows and Linux. It connects a Push 2 and a Push 3, also at the same time.
- Seven built-in add-ons, and a catalog with more. Add-ons of `push-tethered-app` run without changes.
- The first start copies the add-ons and settings of `push-tethered-app`. The old folder does not change.
- The screen of the Push in a browser, and as a GIF. With ffmpeg, also as a video.
- User mode: an add-on runs beside Live.
- Links to GitHub and to help on Discord, at the bottom of the window and of the settings.
- Helpers to write add-ons in Python, Node, Go and Rust.

### Known problems

- macOS and Windows do not know who made the app, because it has no signature. See [install.md](docs/install.md).
- There is no app for a Mac with an Intel processor.
- Windows has no virtual MIDI ports. For add-ons that send MIDI to another program, install loopMIDI.
