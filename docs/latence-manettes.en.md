# Controller latency on Android

English · [Français](latence-manettes.md)

What delayed a controller command in KyberNow Link for Android and Android TV (ticket 14: Shield Pro 2019, Xbox controller over Bluetooth; Bbox 4K, Freebox Player), what was fixed on 28/12/2026, and how to measure it. **Display and controller reading are measured on a real Shield TV 2019 (Android 11); vibrations on Android 10 and 17 emulators only. Two real sessions measured, on the Shield.**

## Where the delay comes from

A user whose box is on Ethernet plays very well with the controller over USB, and badly with the same controller over Bluetooth. Picture, sound and network are the same: the cause of **that** delay exists only over Bluetooth. It is a report, not a measurement.

| Cause | Verdict | Measured effect | Fix |
|---|---|---|---|
| **Vibrations written on the commands' path** | **Best explanation of the Bluetooth delay.** Mechanism proven; the slowness of the writes is simulated | 60 orders a second, 30 ms per write: a button leaves in 69 ms to 2.9 s depending on the run on Android 10 (5 to 9 ms without vibrations), in 2 to 5 s on Android 17 (1.5 ms) | A thread of its own, the latest order replaces the others, 16 a second at most over wireless, nothing when nothing changes (`model/Rumble.kt`): 13 to 14 ms and 3 ms |
| **Frames kept ahead by the screen** | **Proven on a real Shield TV** and on Android 10, absent on Android 17. Applies to USB just as much: does not explain the report | Shield, 60 frames a second: 115 ms between the frame ready and the frame shown, from start to end (26 ms at 50 frames a second). Android 10: one 120 ms hiccup leaves 117 ms | Extra frames are skipped (`jni/src/pacing.rs`): 45 ms on the Shield, seven frames skipped once, no gap |
| **Commands held until the next frame** | **Proven**, over USB too | Shield (Android 11): sticks 12.4 ms (95% under 17.5), buttons 11.1 ms (13.7). Android 17: 7.5 and 7.2 ms. Android 10: 12.4 and 9.6 ms | `requestUnbufferedDispatch` (`PadTimes.readAtOnce`): 2.5 and 6.8 ms on the Shield, 1.0 and 1.4 ms on Android 17. Android 11 and later; Android 10 does not allow it |
| **App sound delayed by the Shield** | **Proven on a real Shield TV**: its Dolby processing (“MS12”) applies to any app that is not a game | About 345 ms during a real session; at rest, through AAudio like the app: 334 ms in 7.1, 313 in stereo | The app declares itself a game up to Android 11 (`android:isGame`, `values/game.xml`): 75 to 80 ms in 7.1, 18 ms in stereo, with the app in front (through AudioTrack, `run.sh son`: 380 ms, then 30 to 130). Sound on “Stereo” therefore saves 60 ms for anyone without a home cinema |
| **Sound buffer that never shrinks** | Possible, not measured on a box | Each underrun lengthened the buffer for the whole session | Underruns of the first ten seconds are forgotten after 20 s of calm; a size that cuts later is never used again (`jni/src/tuner.rs`) |
| **Low-latency Wi-Fi lock** | Ruled out on Ethernet: Android applies it only when connected to an access point. Possible on Wi-Fi, not proven | – | Not taken when the network runs over cable alone, kept on Wi-Fi; “Trial” lets you compare |
| **Searches during the session** | Ruled out | Computer discovery, multicast and Admin polling stop as soon as the session covers the home screen (multicast lock released, checked on an emulator); no Bluetooth scan | – |
| **Lights, sensors, battery** | Ruled out, by reading | The app writes no light or sensor; the battery is read only when a controller is plugged in | – |

**Vibrations.** The computer sends one at each change the game asks for, often every frame. kynput delivers it while holding its router's lock, which each button takes to leave (`un_rappel_lent_retient_les_commandes`, in the core); Android was the only app playing it on the spot. A slow write therefore held the commands back, and a motor at rest also got a 1 ms vibration. Android itself does not read the controller during a write: a separate thread is not enough, orders must be spaced too.

**Limits.** The bench imitates a slow write with a virtual controller; the real time of a Bluetooth write is still to be read in the log. A controller to which Android gives no vibrator receives nothing: that is the case of the Xbox controller over Bluetooth on the author's Shield, where this cause cannot play a part.

**The other apps** play nothing under that lock. Mac and Windows (`gamepads/sdl.rs`), Linux, LG, iPhone and Apple TV do read and write the controller on one thread, without discarding repeated orders: worth watching, nothing was measured there.

**Frames ahead.** Up to Android 11, the screen shows every frame in order, one per scan. One frame ahead absorbs the jitter; those that pile up stay for good. They wait in two places.

- **The video chip's reserve.** On the Shield it fills at the start, and nothing reports it. Seven frames skipped once, the picture settled, empty it without a gap on screen; it does not fill again (40 s with jitter and hiccups). Done on every TV up to Android 11, even those without a reserve: they lose seven frames once, a second and a half after the start.
- **Android's queue**, after a hiccup or when the stream is a touch faster than the screen (60 Hz on 59.94, the Shield's case). The app counts frames against the real scans and skips only what exceeds one frame ahead, when it lasts a third of a second. A steady stream loses nothing.

**Tried and dropped**: dating each frame. With 3 ms of jitter or a busy device, Android 10 skipped one in ten to one in four, and the Shield ignores the dates.

**Limits.** 45 ms remain on the Shield: two scans and the wait for the next one; skipping more frames gains nothing. Scans missed by the screen itself cannot be seen from the app: their delay stays, as before.

**The comparison.** An open-source client known for its low latency (Moonlight for Android) also asks for controllers to be read at once and dates its frames with the current time, and it keeps Wi-Fi in low latency. Its manifest also asks the Shield not to hold commands back (`com.nvidia.immediateInput`): tried on the bench on the Shield, that setting gives the same times as our immediate reading, alone or on top of it (sticks 2.4 ms, buttons 6.4 to 7.0 ms), so it was not taken. It declares itself a game too. Only its behaviour and documentation were used; no code comes from it.

**Screen slower than the stream.** With 60 frames a second on a 50 Hz screen, common on French boxes, ten must be skipped every second. The first version of the rule skipped them three or four in a row; they now go one at a time, after a single catch-up at the start (3 frames; 5 or 6 at 30 or 24 Hz). Established by calculation (`un_ecran_plus_lent_saute_sans_paquets`, `un_ecran_plus_lent_part_sans_grand_saut`), not measured on a 50 Hz screen. On the Shield, a stream of 72 frames a second on 60 Hz keeps 45 ms and no gap, before as after.

**Stream that freezes or slows down.** Each frame is judged as it arrives: as soon as the lead has melted, the next one is shown, and a television's reserve is only emptied during a full-rate stream. Before, a number of frames to skip was fixed in advance: after a stream that froze then barely moved, the picture could stay still for several seconds (`un_flux_qui_ralentit_garde_ses_images`).

## Empty statistics: explained

“0% of frames” came from the clock sync, stopped at its very first answer: the Station marks the ids of its numbered packets (feedback channel), and the app compared them mark included. Fixed in Kyber (`0094-kynet-horloge-numerotee.patch`, [kyber-changes.en.md](kyber-changes.en.md)).

## Two real sessions

Shield TV 2019, 4K HEVC at 60 frames a second, Xbox controller over Bluetooth, box on Ethernet, 28/12/2026, before the sound fix: frame ready to frame shown **28 ms**; the app adds 2.5 ms to a command; a moving stick read every 12 to 22 ms; no vibration written (no vibrator). Felt: picture fine, controller slightly late, sound late.

The same day, same hardware, sound and clock fixed, two and a half minutes: sound output **72 to 85 ms** in 7.1 (345 before), without underruns; frame ready to frame shown 14 to 18 ms, at 45 to 60 frames a second; command 2.5 ms; computer clock synced, capture and encoding times received.

## Measuring

- **Statistics**, “Controller” line: what the device adds, from the press as Android sees it to the send, over 30 seconds. The computer sends no acknowledgement.
- **Log**, every 30 s, `manette :`: wait, send, time between two stick reads and gaps over 40 ms (the radio shows there), vibrations received and written per second, longest write, the controller's link and vibrators, the box's network (Ethernet, or Wi-Fi and its band), lock, app load; `son :`: output delay, buffer, underruns.
- **Bench** (`apps/android/tests/latence/run.sh affichage`, `manette` or `vibrations`), without a remote computer. `affichage` also counts frames never shown and gaps over 25 ms, with thresholds; a busy computer skews an emulator.
- **“Trial”**, in the session menu of a trial APK only: Normal, A no vibration, B no low-latency Wi-Fi, C without both. A session always starts in Normal, and the screen says what is chosen (`session/PadTrial.kt`).
