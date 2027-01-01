# Lights

You light pads and buttons with MIDI. You need no message before it. Measured on Push 3 on 2026-08-18 and 2026-08-20, on Push 2 on 2026-08-19. Seen again on both on 2026-12-29. Code: `crates/push-tether/src/surface.rs`.

| | Message on channel 1 | Off |
|---|---|---|
| Pad | Note on. Note 36 is bottom left, 99 is top right. The velocity is the color | Velocity 0 |
| Button | Controller with the number of the button. The value is the color | Value 0 |

## Colors

A color is a number from 0 to 127 in the palette of the Push. The numbers next to each other are not similar colors. The full table is in [push3-led-colors.md](https://github.com/keremimo/push-forward/blob/main/docs/push3-led-colors.md) of PushForward. White is 120 on pads and 122 on buttons.

**Buttons.** On 2026-08-18 we sent all values from 0 to 127 to a button above the screen and to Play, on a Push 3. Both showed different colors. But `push-map` says that Play on a Push 3 has only a white light, and that the value is its brightness. We did not solve this. The colors are sure for the 16 buttons at the screen and for the 8 scene buttons.

## Which port

The mode of the Push decides which port has the lights:

| Mode | Lights work on |
|---|---|
| Live Mode | Live port |
| User Mode | User port |

On the wrong port, nothing lights, and there is no error. A change of the mode turns no light off.

## At the end

Turn all lights off on each way out, also after Ctrl-C and after a fault. The Push keeps them on until somebody writes a new value.

The Push never tells you about its lights. If another program lights a pad, you get no message.
