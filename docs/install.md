# Install the app

Get your file from the [releases](https://github.com/federico-pepe/push-forward-tethered/releases). The app brings all that it needs. Some add-ons need Python or Node.js, and the app says so.

## macOS

For a Mac with Apple Silicon and macOS 11 or newer. There is no app for a Mac with an Intel processor.

**The app has no signature from Apple.** So macOS cannot verify who made it, and blocks it at the first start. You must allow it one time, and again after each update. If a company manages your Mac, it can forbid this. Then you cannot use the app.

The pictures are from macOS 15. Other versions can look different.

1. Open the `.dmg`. Move **PushForward Tethered** to **Applications**.

   <img src="images/macos-1-dmg.png" width="600" alt="The open .dmg with the folder Applications and the app">

2. Open the app from **Applications**. macOS says that it did not open the app. Click **Done**, not **Move to Trash**.

   <img src="images/macos-2-blocked.png" width="260" alt="The message: PushForward Tethered Not Opened">

3. Open **System Settings > Privacy & Security**. Near the end of the page, find the line about PushForward Tethered. Click **Open Anyway**.

   <img src="images/macos-3-settings.png" width="460" alt="The part Security of the settings, with the button Open Anyway">

4. macOS asks again. Click **Open Anyway**. The blue button moves the app to the trash.

   <img src="images/macos-4-open-anyway.png" width="260" alt="The question: Open PushForward Tethered?">

5. Use Touch ID, or click **Use Password...** and give the password of an administrator.

   <img src="images/macos-5-password.png" width="260" alt="The question for Touch ID or a password">

If you know the terminal, one line does the same as steps 2 to 5:

    xattr -d com.apple.quarantine "/Applications/PushForward Tethered.app"

Do not switch Gatekeeper off. It protects you from other programs, and this app does not need that.

**Update:** close the app, then do all steps again with the new file. **Uninstall:** close the app and move it to the trash.

## Windows

For Windows 10 or 11 with an Intel or AMD processor. You do not need the rights of an administrator.

1. Start the file that ends in `-setup.exe`.
2. If Windows says that it protected your PC, click **More info**, then **Run anyway**. The app has no signature, so Windows does not know it.
3. Follow the installer. If your Windows does not have WebView2, the installer downloads it from Microsoft.

**Update:** start the new installer. If the app runs, the installer closes it and the lights of the Push go off. **Uninstall:** open **Settings > Apps**.

Windows has no MIDI ports for apps. See [MIDI](app.md#midi).

## Linux

For systems from 2022 or newer: Debian 12, Ubuntu 22.04, Linux Mint 21, and newer ones. `x64` is for Intel and AMD, `arm64` for ARM.

**`.deb`, for Debian, Ubuntu and Mint.** Use this one if you can.

1. Open the file with a double click, or use `sudo apt install ./FILE.deb`.
2. If the Push was connected, disconnect its USB cable and connect it again.

**`.AppImage`, for other systems.** It cannot give you the right to use the screen of the Push. Without it, the app shows the line that you need.

1. Make the file executable: `chmod +x FILE.AppImage`. Then start it. If your system says that FUSE is missing, start it with `--appimage-extract-and-run`.
2. For the screen, use the line that the app shows, in a terminal. It makes a rule for `udev`, and needs your password.
3. Disconnect the USB cable of the Push and connect it again.

**Update:** install the new `.deb`, or replace the `.AppImage`. **Uninstall:** `sudo apt remove push-forward-tethered`, or delete the `.AppImage`.

## Your add-ons and settings

They stay when you update or uninstall. They are in a folder of your own:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/push-forward-tethered` |
| Windows | `%AppData%\push-forward-tethered` |
| Linux | `~/.config/push-forward-tethered` |

To remove these too, delete this folder. The work that you saved in add-ons is in it.

## If you used `push-tethered-app`

The first start copies its add-ons and settings. The old folder does not change, so the old app still works. Do not use both at the same time.

## Help

Ask on [Discord](https://discord.gg/8y6aYxy9nU). This project is not approved, endorsed or supported by Ableton.

## Compare your file

`SHA256SUMS` in the release has the SHA-256 of each file.

| System | Command |
|---|---|
| macOS | `shasum -a 256 FILE` |
| Windows | `certutil -hashfile FILE SHA256` |
| Linux | `sha256sum FILE` |
