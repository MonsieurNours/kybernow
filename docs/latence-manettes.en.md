# Controller latency on Android

English · [Français](latence-manettes.md)

What delayed a controller command in KyberNow Link for Android and Android TV (ticket 14: Shield Pro 2019, Xbox controller over Bluetooth; Bbox 4K, Freebox Player), what was fixed on 28/12/2026, and how to measure it. **Measured on Android 10 and 17 emulators; never yet on a real box.**

## Where the delay comes from

Three paths add up: the command (from the press to the game), the picture and the sound. The logs of ticket 14 clear the computer (encoding: 6 ms) and the network (no datagram lost, 0.8 ms round trip), and that Shield is wired.

| Cause | Verdict | Measured effect | Fix |
|---|---|---|---|
| **Screen queue never emptied** | **Proven on Android 10**; very likely on Android 11 (the Shield), same system code; absent on Android 17 | One 120 ms hiccup leaves 117 ms of delay until the end; a stream 0.1% faster than the screen (60 Hz on 59.94 Hz) climbs to 240 ms in under a minute, then the decoder saturates and frames are thrown away | Frame dated now (`jni/src/video.rs`): steady delay, 4 to 16 ms |
| **Commands held until the next frame** | **Proven**, wireless or wired; buttons wait too while a stick moves | Android 17: sticks 7.5 ms (95% under 18.9), buttons 7.2 ms (16.8). Android 10: 12.4 and 9.6 ms | `requestUnbufferedDispatch` for controllers (`PadTimes.readAtOnce`): 1.0 and 1.4 ms. Android 11 and later; Android 10 does not allow it |
| **Sound buffer that never shrinks** | Likely: 96 ms shown on the ticket's Shield | Each underrun lengthened the buffer by one burst for the whole session | One burst less after 20 s without an underrun, wait doubled if that was too short (`jni/src/tuner.rs`) |
| **Repeated vibrations** | Likely, radio effect not measurable here | The same order 60 times a second: 600 sends in 10 s | 3 sends (`RumbleFilter`) |
| **Low-latency Wi-Fi lock** | Ruled out for ticket 14 (cable); possible elsewhere, not proven | – | Not taken when the network runs over cable alone. Kept on Wi-Fi: without it, the picture stutters. The trial APK compares |
| **Background work** | Ruled out, by reading | Computer discovery, multicast and Admin polling stop as soon as the session covers the home screen; no Bluetooth scan | – |
| **Main thread, send queue** | Ruled out as a cause of its own | A button leaves at once, without a queue; sticks wait 4 ms at most in the core; the button combination holds nothing back | – |

**The screen queue.** MediaCodec renders each frame with a time. By default it is the stream's, and the Station's starts from zero: too far from the device's clock, it is ignored and the system no longer drops any frame. Each late frame then stays ahead of the next ones. Nothing showed it: Statistics estimates display at one frame after decoding.

**The comparison.** An open-source client known for its low latency (Moonlight for Android) also asks for controllers to be read at once and dates its frames with the current time, and it keeps Wi-Fi in low latency. Only its behaviour and documentation were used; no code comes from it.

## Not explained yet

- **The very late sound**: the buffer is only one part. The rest (Android's 7.1 mixing, TV, soundbar) cannot be seen from here. To compare: Sound set to “Stereo”.
- **The empty statistics** of ticket 14 (“0% of frames”): the computer was not heard, or its times were rejected. After 10 s the log now says which; meanwhile, the device's own decoding and display still show.

## Measuring

- **Statistics**, “Controller” line: what the device adds, from the press as Android sees it to the send, over 30 seconds. The radio path, before Android, does not show; the computer sends no acknowledgement.
- **Log**, every 30 s: `manette :` (wait, send, reads, vibrations, link, Wi-Fi band, lock) and `son :` (output delay, buffer, underruns).
- **Bench** (`apps/android/tests/latence/run.sh affichage` or `manette`), without a remote computer.
- **Blind Wi-Fi trial**, trial APK only: Wi-Fi sessions alternate between A and B (“Trial” line in Statistics). One of the two keeps the lock, drawn at random; only the log says which.
