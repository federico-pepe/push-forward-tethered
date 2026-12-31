# The app with a window

The app connects a Push 2 or a Push 3 to your computer, and runs add-ons on it. It works by itself: you install nothing else. Some add-ons need Python or Node.js. The app tells you if one is missing.

## Start

1. Connect the Push with its USB cable. A Push 3 Standalone must be in controller mode.
2. Start the app. If there is only one Push, the app connects it.
3. Click **Start** beside an add-on.

The next time, the last add-on of this Push starts by itself. If you clicked **Stop**, none starts.

If there is more than one Push, click **Connect** on each one that you want. Each Push has a card with its screen and its own add-on.

If you pull the cable, the card goes. When the cable is back, the app connects the Push again, with the same add-on. Until then, it does not connect another Push by itself, because Live can use that one.

After **Disconnect**, the app leaves the Push alone. To use it again, click **Connect**, or pull the cable and connect it again.

## Two Pushes of the same model

The system gives them the same MIDI name. The app cannot know which is which, so it connects neither of them. Disconnect the cable of one.

## With Ableton Live

Live and the app cannot both have the screen and the pads. There are two ways:

- Without Live: start the app when Live is closed. The app has the full Push.
- Beside Live: check **Keep Push in User Mode**. The **User** button on the Push then changes between Live and the add-on.

To get the screen of the Push too, start the app before Live. If the lights of Live stay dark after the app has ended, press **User** two times.

This checkbox is off at each start of the app. While it is on, no add-on starts by itself after a connection.

## MIDI

An add-on that sends notes does so through a MIDI port of the app:

| Push | Notes of add-ons go to | Add-ons hear |
|---|---|---|
| First | `PushForward Tethered` | `PushForward Tethered In` |
| Second | `PushForward Tethered 2` | `PushForward Tethered In 2` |

Choose this port as an input in Live or in another program. On a Push 3 you can use its MIDI sockets instead: open **MIDI of add-ons** on the card. The add-on then starts again.

Windows cannot make MIDI ports for an app. The app works without them, but other programs do not hear the notes. To send notes to other programs, make a port with this name in loopMIDI.

## Add-ons

**Catalog** shows the add-ons that you can get. If one needs another program, for example Node.js, the catalog says so. You can also install a folder or a `.tar.gz` file from your computer. If an add-on runs, stop it before you update or uninstall it.

The app deletes no add-on. The old version goes into the folder `old-add-ons`. An add-on is a program with the same rights as you: install only those of authors that you trust.

## Record the screen

Click **Record** and choose a file. A `.gif` always works. If `ffmpeg` is on your computer, you can also choose `.mp4` or `.mov`. **Open in browser** shows the screen outside of the app, on this computer only.

## Settings and log

The app looks for a new app and new add-ons at its start. To switch this off, open **Settings**.

**Log** shows what happened. The same lines are in `logs/app.log` in the folder of the app:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/push-forward-tethered` |
| Windows | `%AppData%\push-forward-tethered` |
| Linux | `~/.config/push-forward-tethered` |

## Close

Close the window to end the app. The lights of the Push go off, and the Push goes back to Live if Live runs.
