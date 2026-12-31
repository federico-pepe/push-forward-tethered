# xPort

Interface 6 of a Push 3, class "vendor", with the name `Ableton Push 3 xPort`. A Push 2 does not have it. **Never write to it.** This app does not open it.

What follows is from tests that only read, on macOS in controller mode without Live (2026-08-25 and 2026-08-26). Nothing in this app needs it.

- The Push sends data on the endpoint `0x84` all the time, also if nobody touches it.
- The data has frames of 136 bytes. Each one has the bytes `FF FF FF 3F` and then a counter.
- A finger on one pad changed byte 105 of the frame, in 10 of 10 tries. Another pad changed byte 9, also in 10 of 10. For a third pad, in the bottom row, we found nothing.

Not known: which byte is for which pad, if the value is the pressure, and what the other bytes are. To find that, read without a pause. If you wait between two reads, data is lost, and the frames do not fit together.
