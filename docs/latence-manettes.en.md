# Controller latency on Android

English · [Français](latence-manettes.md)

What delayed a controller command in KyberNow Link for Android and Android TV (ticket 14: Shield Pro 2019, Xbox controller over Bluetooth; Bbox 4K, Freebox Player), what was fixed on 28/12/2026, and how to measure it. **Measured on Android 10 and 17 emulators; never yet on a real box.**

## Where the delay comes from

A user whose box is on Ethernet plays very well with the controller over USB, and badly with the same controller over Bluetooth. Picture, sound and network are the same: the cause of **that** delay exists only over Bluetooth. It is a report, not a measurement.

| Cause | Verdict | Measured effect | Fix |
|---|---|---|---|
| **Vibrations written on the commands' path** | **Best explanation of the Bluetooth delay.** Mechanism proven; the slowness of the writes is simulated | 60 orders a second, 30 ms per write: a button leaves in 69 ms to 2.9 s depending on the run on Android 10 (5 to 9 ms without vibrations), in 2 to 5 s on Android 17 (1.5 ms) | A thread of its own, the latest order replaces the others, 16 a second at most over wireless, nothing when nothing changes (`model/Rumble.kt`): 13 to 14 ms and 3 ms |
| **Screen queue never emptied** | **Proven on Android 10**, very likely on Android 11 (the Shield), absent on Android 17. Applies to USB just as much: does not explain the report | One 120 ms hiccup leaves 117 ms of delay until the end; a stream 0.1% faster than the screen (60 Hz on 59.94 Hz) climbs to 240 ms in under a minute | Frame dated now (`jni/src/video.rs`): steady delay, 4 to 16 ms |
| **Commands held until the next frame** | **Proven**, over USB too | Android 17: sticks 7.5 ms (95% under 18.9), buttons 7.2 ms (16.8). Android 10: 12.4 and 9.6 ms | `requestUnbufferedDispatch` (`PadTimes.readAtOnce`): 1.0 and 1.4 ms. Android 11 and later; Android 10 does not allow it |
| **Sound buffer that never shrinks** | Likely: 96 ms shown on ticket 14's Shield | Each underrun lengthened the buffer for the whole session | One burst less after 20 s without an underrun (`jni/src/tuner.rs`) |
| **Low-latency Wi-Fi lock** | Ruled out on Ethernet: Android applies it only when connected to an access point. Possible on Wi-Fi, not proven | – | Not taken when the network runs over cable alone, kept on Wi-Fi; the trial APK compares |
| **Searches during the session** | Ruled out | Computer discovery, multicast and Admin polling stop as soon as the session covers the home screen (multicast lock released, checked on an emulator); no Bluetooth scan | – |
| **Lights, sensors, battery** | Ruled out, by reading | The app writes no light or sensor; the battery is read only when a controller is plugged in | – |

**Vibrations.** The computer sends one at each change the game asks for, often every frame. kynput delivers it while holding its router's lock, which each button takes to leave (`un_rappel_lent_retient_les_commandes`, in the core); Android was the only app playing it on the spot. A slow write therefore held the commands back, and a motor at rest also got a 1 ms vibration. Android itself does not read the controller during a write: a separate thread is not enough, orders must be spaced too.

**Limits.** The bench imitates a slow write with a virtual controller; the real time of a Bluetooth write is still to be read in the log. A controller to which Android gives no vibrator receives nothing: that is the case of the Xbox controller over Bluetooth on the author's Shield, where this cause cannot play a part.

**The other apps** play nothing under that lock. Mac and Windows (`gamepads/sdl.rs`), Linux, LG, iPhone and Apple TV do read and write the controller on one thread, without discarding repeated orders: worth watching, nothing was measured there.

**The screen queue.** The logs of ticket 14 clear the computer (encoding: 6 ms) and the network (no datagram lost, 0.8 ms round trip). MediaCodec renders each frame with a time. By default it is the stream's, and the Station's starts from zero: too far from the device's clock, it is ignored and the system no longer drops any frame. Each late frame then stays ahead of the next ones. Nothing showed it: Statistics estimates display at one frame after decoding.

**The comparison.** An open-source client known for its low latency (Moonlight for Android) also asks for controllers to be read at once and dates its frames with the current time, and it keeps Wi-Fi in low latency. Only its behaviour and documentation were used; no code comes from it.

## Not explained yet

- **The very late sound**: the buffer is only one part. The rest (Android's 7.1 mixing, TV, soundbar) cannot be seen from here. To compare: Sound set to “Stereo”.
- **The empty statistics** of ticket 14 (“0% of frames”): the computer was not heard, or its times were rejected. After 10 s the log now says which; meanwhile, the device's own decoding and display still show.

## Measuring

- **Statistics**, “Controller” line: what the device adds, from the press as Android sees it to the send, over 30 seconds. The computer sends no acknowledgement.
- **Log**, every 30 s, `manette :`: wait, send, time between two stick reads and gaps over 40 ms (the radio shows there), vibrations received and written per second, longest write, the controller's link and vibrators, the box's network (Ethernet, or Wi-Fi and its band), lock, app load; `son :`: output delay, buffer, underruns.
- **Bench** (`apps/android/tests/latence/run.sh affichage`, `manette` or `vibrations`), without a remote computer.
- **Blind trial**, trial APK only: “Trial” in the session menu goes from A to D during the game, with or without the Wi-Fi lock, with or without vibrations. The device draws at random what each letter hides; only the log says it (`session/PadTrial.kt`).
