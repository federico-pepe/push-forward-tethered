# The Push and Ableton Live

Measured with Live 12 on macOS and a Push 3 on 2026-08-20, 2026-10-03 and 2026-12-29. What users do: [app.md](../app.md).

## Who has the screen

A program beside Live has it: `Push3.app`, or `Push2DisplayProcess.app` for a Push 2. Live starts it. Only one program can have the screen.

| What happens | The screen |
|---|---|
| Live starts first | Live has it. The next program gets an error |
| Another program is first | Live runs without it |
| That program gives it back while Live runs | Live takes it at once, and keeps it until Live ends |
| You end the program beside Live | Live starts it again after about 2.3 seconds |
| Live ends | Free at once |
| Live crashes | Free after about 5 seconds |

## Pads and lights

Nothing protects these. In Live Mode, Live and another program both get the pads, and both write the lights. There is no message that tells you this.

User Mode solves it: Live gets no pads, and its lights do not show. See [midi-input.md](midi-input.md#live-mode-and-user-mode).

- 8 to 19 seconds after its start, Live puts the Push into Live Mode once. To keep User Mode, ask for it again after that.
- **Do not answer this change in a few milliseconds.** An early test did, while it had the screen. The Push showed no picture any more, and only a hard reset helped (2026-10-03).
- After User Mode, the lights of Live stay dark. Live sends a light only when it changes. To press **User** two times brings them back (2026-12-29). We found no message that does the same.
- If you press Shift and User together, the Push does not send User, and starts its greeting again after about 5 seconds.

## Messages that are only there with Live

While Live runs, the Push sends two kinds of SysEx on the Live port, some times in a second. They start with `F0 00 21 1D 01 01`, then `3A` or `38`. They do not depend on what you touch. `3A` looks like the battery, and `38` looks like the sound settings. We do not use them.
