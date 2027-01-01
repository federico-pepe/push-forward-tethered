# The app with a window

How to install it: [install.md](install.md).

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

### Record the notes of an add-on in Live

1. Add a MIDI track in Live.
2. In **MIDI From** of this track, choose `PushForward Tethered`.
3. Arm the track and record.

If the port is not in the list, switch on **Track** for it in Live's MIDI settings.

### Follow a clock

Add-ons can follow the clock of another program or device, if they are made for it. The built-in step sequencer and the beat counter do.

1. Send the clock to `PushForward Tethered In`. In Live, switch on **Sync** for this output in the MIDI settings.
2. Start **Beat Counter** to look if the clock arrives. It counts from 1 to 4.
3. Press play in the program that sends the clock.

If the clock stops, the step sequencer uses its own tempo again.

### The MIDI sockets of a Push 3

For a synthesizer or drum machine that is connected to the Push 3 with a MIDI cable, open **MIDI of add-ons** on the card and choose the sockets, for in, out or both. A Push 2 has no MIDI sockets.

## Add-ons

**Catalog** shows the add-ons that you can get. If one needs another program, for example Node.js, the catalog says so. You can also install a folder or a `.tar.gz` file from your computer. If an add-on runs, stop it before you update or uninstall it.

The app deletes no add-on. The old version goes into the folder `old-add-ons`. An add-on is a program with the same rights as you: install only those of authors that you trust.

## Record the screen

Click **Record** and choose a file. A `.gif` always works. If `ffmpeg` is on your computer, you can also choose `.mp4` or `.mov`. **Open in browser** shows the screen outside of the app, on this computer only.

## Settings and log

The app looks for a new app and new add-ons at its start. To switch this off, open **Settings**.

At the bottom of the window and of **Settings** are two links: **GitHub** opens the page of the project, and **Help on Discord** opens the place for questions.

**Log** shows what happened. The same lines are in `logs/app.log` in the folder of the app:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/push-forward-tethered` |
| Windows | `%AppData%\push-forward-tethered` |
| Linux | `~/.config/push-forward-tethered` |

## Close

Close the window to end the app. The lights of the Push go off, and the Push goes back to Live if Live runs.

## If something does not work

| What you see | What you can do |
|---|---|
| The app says that another program has the screen | Mostly this is Live. Close Live, click **Connect**, then start Live again |
| The card shows a line to copy, on Linux | You have no right to use the screen of the Push. Use this line in a terminal, then disconnect the cable and connect it again |
| No Push in the window | Is the cable connected? Is a Push 3 in controller mode? |
| Live lights the pads, or plays when you press them | Check **Keep Push in User Mode** |
| The lights of Live stay dark | Press **User** two times |
| Two Pushes of the same model do not connect | Disconnect the cable of one. See above |
| An add-on does not start | The card says why. Often Python or Node.js is missing. More is in **Log** |
| Other programs do not hear the notes, on Windows | Make a port with loopMIDI. See **MIDI** |

Ask for help on [Discord](https://discord.gg/8y6aYxy9nU). This project is not approved, endorsed or supported by Ableton, so do not ask Ableton for help with it.

Add the file `logs/app.log`. Look at it before you send it: it can have the name of your user folder in it.
