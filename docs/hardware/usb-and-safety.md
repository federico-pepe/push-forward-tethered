# USB and safety

Read this before you try something new on a real Push.

## Never

- **Claim the interfaces of MIDI or sound.** They are then gone for the system and for Live. Claim the screen only.
- **Write to [xPort](xport.md)** (interface 6 of a Push 3). Nobody outside of Ableton knows what it does.
- **Firmware, vendor requests, a USB reset, or a new configuration.** A Push that does not start is worse than any missing function.
- **Detach the drivers of the whole device.** This takes away sound and MIDI. In `libusb`, this is `SetAutoDetach`.
- **Use a Push that installs an update.**

If the screen hangs, pull the cable, or switch the Push off and on.

## Buttons

- The leftmost button above the screen can take a Push 3 out of controller mode. So never ask a person to press all buttons.
- While a program draws the screen, the buttons above it are normal buttons.
- If you do not know which control sent a message, look at the touch notes. They come before and after a turn.

## Right to open the Push

macOS and Windows need nothing. On Linux, the user needs a rule for `udev`. The `.deb` installs it:

    SUBSYSTEM=="usb", ATTR{idVendor}=="2982", TAG+="uaccess"

The name of its file must start with a number below 73. Else `uaccess` does nothing.

## Text

The fonts for the screen have only ASCII. All other characters become a box, and no error tells you. So look at the screen, not only at the log.
