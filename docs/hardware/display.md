# The screen

Push 2 and Push 3 use the same format. Measured on macOS on 2026-08-20 and 2026-12-29, on Linux and Windows on 2026-12-29. Code: `crates/push-tether/src/usb.rs`, and `push-draw` for the pixels.

## USB

| | Value |
|---|---|
| Vendor | `0x2982` |
| Product | `0x1967` (Push 2), `0x1969` (Push 3) |
| Interface | The one with the name `Ableton Push 3 Display`. It is number 0 |
| Endpoint for the picture | `0x01`, bulk, out |

Find the interface by its name. Push 3 has a second one of the same class, [xPort](xport.md), and you must not write to it.

The interface also has the endpoint `0x81`, in. What comes from it is not known. The picture does not need it.

## A picture

Send two transfers for each picture:

1. The header, 16 bytes: `FF CC AA 88`, then 12 times `00`.
2. The pixels, 327680 bytes.

| | Value |
|---|---|
| Size that you see | 960 x 160 |
| One row | 2048 bytes: 960 pixels, then 128 bytes of nothing |
| One pixel | 16 bits, low byte first: 5 bits blue, 6 bits green, 5 bits red, from the highest bit |
| All bytes of a row | XOR with `E7 F3 E7 FF`, again and again from the start of the row |

## How often

Send a picture again and again, also if it did not change. Else the Push draws its own picture over it. We send 30 pictures in a second, which is about 10 MB. In 5 minutes with two Pushes, no picture failed. The slowest one took 54 ms.

## When the cable is out

A transfer fails. The error is not always "gone": macOS said `0xe00002ed` and then `endpoint stalled` (2026-12-29). So if transfers fail, look at the list of USB devices.
