# The whole DualSense

English · [Français](dualsense.md)

Feature 5 of 0.90: the device's controller behaves in the computer's games as if it were plugged into it. **Written and tried without a controller, on Linux as far as the kernel's driver and SDL; not yet tried with a real DualSense, nor in a game** (“Still to try”).

No setting is needed. In a session, “Controller seen by games: Auto, DualSense, Xbox” changes what games see; the controller reconnects for a moment.

## What goes through

| | Linux Station | Mac Station | Windows Station, today | Windows with a DualSense driver |
|---|---|---|---|---|
| Seen by games | DualSense (uhid) | DualSense (CoreHID) | DualShock 4 (ViGEmBus) | DualSense |
| Buttons, sticks, triggers, rumble | yes | yes | yes | yes |
| Gyroscope, accelerometer | yes | yes | yes | yes |
| Touchpad (two fingers, click) | yes | yes | yes | yes |
| Adaptive triggers | yes | yes | no | yes |
| Light bar | yes | yes | yes | yes |
| Player lights, microphone button | yes | yes | no | yes |
| Battery | yes | yes | yes | yes |
| HD haptics, speaker | with the whole controller on | yes, never tried | no | depends on the driver |

| Device | Gyroscope | Touchpad | Adaptive triggers | Light bar | Battery |
|---|---|---|---|---|---|
| Mac, Windows (the core's reader, SDL) | yes | yes | yes | yes | yes |
| Linux, Steam Deck, Raspberry Pi (SDL) | yes | yes | yes, if SDL reads the controller through `hidraw` | yes | yes |
| iPhone, iPad, Apple TV (GameController) | yes | yes | yes; bow, gallop and machine leave the trigger free | yes | yes |
| Android 12 and later | yes | no: Android makes it a separate mouse | no: no interface for apps | yes | yes |
| Android 10 and 11 | no | no | no | no | no |
| LG TV | depends on what webOS lets SDL read, never checked | same | same | same | same |
| Browser | no, see below | no | no | no | no |

**App in the background.** On iPhone, iPad and Apple TV, the triggers and light are given back to the controller, then taken again on return: the app keeps the game's last request, which the computer would not repeat. On Android, the sensors switch off as soon as the app loses the screen or the focus, and on again on return. The battery is read again there every minute. On every device, a controller used as a mouse sends neither motions nor touchpad to the game.

A DualShock 4 gives its gyroscope, touchpad and light the same way. An Xbox controller shown as a DualSense keeps what it has: its buttons and its rumble.

**Sound.** A DualSense plugged in by cable is also a sound card: speaker (channels 1 and 2), HD haptics (channels 3 and 4), microphone, headphone jack. Neither uhid nor CoreHID creates a sound card: the Linux Station therefore plugs in a whole USB controller, and the Mac Station shows the card apart (“The controller's sound”, below). On Windows it takes a driver, to be decided. Microphone and headphone jack do not go through: KyberNow already carries the device's microphone and sound.

**Browser.** The web's controller interface gives neither sensors, touchpad nor triggers. WebHID would, in Chrome and Edge on a computer, after a permission given to each site; not in Safari, Firefox, nor on phones. Not written.

## Auto, DualSense, Xbox

The choice is made in the app, by announcing to the computer which controller to create (`apps/core/src/input/pad_view.rs`). So it also works with 0.13.5 Stations, and changes in the middle of a session.

- **Auto**: a PlayStation controller stays a DualSense if the computer says it can create one; otherwise it becomes an Xbox controller, like all the others. On Windows without a driver it is therefore Xbox, which every game knows. With a 0.13.5 Station too, which says nothing, even on Mac and Linux: its DualSense has neither sensors nor triggers, and on Linux some games take cross for square.
- **DualSense**: every controller shows as a DualSense; on Windows without a driver, as a DualShock 4, with gyroscope, touchpad and light.
- **Xbox**: all of them as Xbox.
- **The controller drawn on the screen** of the phone or tablet shows A, B, X, Y: games always see it as an Xbox controller, whatever the choice. The app announces it separately (`gamepad_plug_on_screen`): real controllers have the same numbers.

**The former setting** (“Xbox 360” or “Faithful”) is carried over once (`PadView::from_former`). “Xbox 360”, which was the default, becomes “Auto”. “Faithful” was a choice: it stays (`asis`), shows as “DualSense”, and a PlayStation controller remains one even on Windows without a driver.

As long as an app only has the former setting (“Xbox 360” or “Faithful”), nothing changes for it. The Station says what it can do in `gamepads.dualsense` of `GET /api/stream/info`, read at each connection without delaying it, then at the start of the session; the session's word prevails. “Auto per game” does not exist: the computer does not know in advance what a game knows.

`Session::pad_choice()` (`kn_session_pad_choice_json`, `Native.padChoice`) gives, for each controller, what games see and what works, with the reason otherwise.

## Protocol

One more kynput input type, `GamepadExtra` (12), next to buttons, axes and rumble, which do not change. Format and tests: `kynput-types/src/types/gamepad_extra.rs` (patch `apps/macos/kyber-patches/0007`).

1. On connection, the Station announces the best controller it creates and what goes through it (`Host`).
2. After each plug, the app says what the controller has (`Caps`); the Station answers with what games see (`Model`).
3. The app only sends what both have: `Motion` (gyroscope in 1/16 degree per second, accelerometer in 1/8192 g, time of the measure), `Touch` (two fingers, click, microphone), `Slide` (fingers already down that slide: this message, which travels apart and may come late or early, neither puts one down nor lifts one, and only counts for the same contact, numbered by the app), `Battery`.
4. The Station sends back `Effect`: a DualSense's output report, cut down to triggers and lights. Volumes, microphone and power never go through, and the app removes them on its side too. Of the triggers, only real effects go through (modes 0x01, 0x02, 0x05, 0x06, 0x11, 0x12, 0x21 to 0x23, 0x25 to 0x27); any other frees the trigger, on both sides (`safe_trigger`). Modes 0xFC to 0xFE set the trigger's motor and could leave a real controller out of order.

5. To a controller that can play them, the Station also sends `Haptics` and `Speaker` (“The controller's sound”).

Each message carries a whole state: the next one makes up for a lost one. Sound has no state: a lost 10 ms is missing, nothing more.

| | 0.13.5 Station | 0.90 Station |
|---|---|---|
| **0.13.5 app** | as before | the app ignores the announcement (one line in the log); as before |
| **0.90 app** | no announcement: nothing new is sent | everything |

Nothing is sent without an announcement because a 0.13.5 Station stops on an unknown controller button. The same holds the other way: effects only come after `Caps`, which a 0.13.5 app does not send. Linux gives the controller a colour as soon as it is created, before any game; it is kept and leaves with the answer to `Caps`.

**Rights.** A guest without the controllers neither sends nor receives any of this. Menu open: fingers lifted, rotation stopped. Session behind another one, right withdrawn, device gone: the same, and triggers and light given back to the controller. They are also given back before “Controller seen by games” changes in the middle of a game, when the link starts again, at the end of the session and when quitting the app: the game that held them will not loosen them any more. An effect still on its way to the former controller is ignored. A motion does not count as presence ([sessions-inactives.en.md](sessions-inactives.en.md)): a controller lying on a table always measures something. A finger or a click does.

## The controller's sound

Written and tried without a controller or a game (`kynput/src/dualsense_sound.rs`, patch `0113`; in the apps, `apps/core/src/playstation/dualsense.rs`). **The Linux and Mac Stations can send it** (below); not yet the Windows one.

The Station takes what a game plays on its DualSense's sound card (48 kHz, four channels), 10 ms at a time:

| | What leaves | Rate |
|---|---|---|
| HD haptics (channels 3 and 4) | `Haptics`: 16-bit, stereo, 3 kHz, like a PlayStation | 96 kbit/s |
| Speaker (channel 2) | `Speaker`: 48 kHz, 4 bits per sample (IMA ADPCM); each message reads on its own | 192 kbit/s |

- **Silence**: nothing leaves. The speaker only gets sound when the game sends it there: on a real controller too, it is mute otherwise.
- **Network**: plain packets, never sent again (`0113-kynet`). A lost one makes a 10 ms hole; when a sound handed to the line has still not left after 60 ms, the next ones are dropped until it does. A line full of picture does not silence it: measured on a real throttled connection, with a picture slightly heavier than the line (20 to 230 Mbit/s), 98% of the sound arrives, and the longest hole is 60 ms. After a cut, nothing comes back all at once, and neither the pointer, the buttons nor the picture wait for that sound. The app does not play a packet that arrives after a newer one.
- **A controller without a sound card** (Bluetooth, phone, another brand, and any 0.13.5 app): the Station draws a plain rumble from the HD haptics. A game that only speaks to the sound card is thus felt everywhere. If the game asks for a plain rumble itself, that one alone leaves.
- **In the app**: Mac, Windows and Linux open the sound card of the DualSense plugged in over USB when the computer announces it has sound for it, and close it at the end of the session. A guest without the controllers does not open it; it follows that right during the session. If the PC is itself a Station presenting a DualSense to its games, Link for Linux and Link for Windows leave that one alone. It is the output PlayStation games already use. The app then tells the computer what the controller can play, and corrects itself if the cable is removed. 20 ms ahead, 60 at most.
- **Two DualSense on one device**: nothing says which one is the sound card. Neither plays, rather than the wrong one; both rumble plainly.
- **Speaker**: the app turns it on at the first sound (`speaker_effect`), at the volume Linux gives it, and gives it back at the end. The game does not set its volume.
- **“Rumble” off** in the Linux session menu: HD haptics stop too.

**Not written**: sound over Bluetooth; a controller's sound card on iPad, Android or an LG TV; a volume setting.

### Linux Station, the whole controller

uhid only creates the controller, not its sound card. The kernel has a virtual USB controller, `vhci_hcd`, found in Debian, Ubuntu, Fedora and Arch: a whole DualSense plugs in there, its four interfaces included, and Linux uses its own drivers.

**Tried on 2027-01-02 with the real kernel, in a virtual machine (Ubuntu 24.04, kernel 6.8, WirePlumber 0.4, ARM processor); never with a real controller, nor in a game.** A test program stood in for the app:

- Linux uses its own drivers (`hid-playstation`, `snd-usb-audio`). A button reaches the game in 0.2 to 0.3 ms (median), about 1 ms at worst one time in a hundred; 500 out of 500.
- The four-channel card appears within half a second, and its levels are exact through PipeWire and through ALSA. Neither the default output nor the default microphone moves.
- HD haptics and the speaker come out of kynput without a lost packet, as far as that: the network and the app were not part of this test.
- Ten minutes of sound in a row (longest gap: 0.3 s, once), twenty plugs out of twenty, a restart with the controller plugged in.
- The helper stopped in the middle of a game: the controller comes back through uhid, with the buttons still held, less than a tenth of a second after Linux shows it.

**A limit of the kernel**: removed the very moment it arrives, the controller may stay visible for five seconds (once in about thirty quick removals). The next one plugs in all the same.

**Off by default.** Loading a kernel module takes administrator rights. `sudo /usr/lib/kybernow-station/bin/kybernow-station-gamepad on` loads it, now and at each start, and opens the helper's socket; `off` undoes everything; `state` says `on`, `off` or `missing`. From a window, the same command goes through `pkexec`, which shows the system's password prompt. The button in Admin is not written.

**Without it** (never turned on, module missing, helper broken, immutable system): uhid, as before, without the sound. If the helper stops during a session, the controller comes back through uhid at once, with everything that was held. A slow helper does not hold the other controllers: after 300 ms the plugging goes on apart; with no answer in 5 seconds, uhid.

**Who does what.**

1. kynput, with the user's account, connects to `/run/kybernow-station/gamepad.sock` for each PlayStation controller (patches `0113`, `dualsense_usb.rs`, and Linux `0114`).
2. systemd starts the root helper, `kyber-admin gamepad serve`. It checks that the account is the Station's, makes a pair of sockets and hands one end to the kernel.
3. The kernel speaks USB/IP on that end; the helper answers as the controller would (`server/gamepad-usb`, no dependency). When the connection closes, the controller unplugs.

**A controller that repeats itself.** Linux drops the reports until its driver has finished welcoming the controller: a button held from the start, with nothing else moving, did not exist for the game. The helper therefore repeats the state every 50 ms when nothing changes, as a real controller does all the time; through uhid, the controller repeats it for its first two seconds.

**Sleep.** The kernel's virtual controller refuses it while a gamepad is plugged in. systemd therefore stops the helper just before (`Conflicts=sleep.target`); a session that outlives the sleep gets its controller back through uhid. Checked in two steps: the controller leaves before the computer goes to sleep, and the kernel then agrees to sleep. A real sleep, wake-up included, is still to try.

**Security.** Nothing listens on the network: a pair of sockets and a local socket, and the helper has no network (`PrivateNetwork`). Plugging in any USB device would give a drive or a network card to a program without rights: the helper can only present a DualSense, and only takes 64-byte reports. A message too large or a USB request out of bounds closes the connection.

**Sound card.** A WirePlumber rule (`60-kybernow-gamepad.conf`, and `.lua` for version 0.4, in Ubuntu 24.04 and Debian 12) keeps the four channels together and puts this card last, so that the computer's sound never goes there by itself. It only targets a DualSense on the virtual controller: neither a real one, nor another device that went through that controller. `on` puts it in place and restarts WirePlumber (the sound stops for a moment); `off` removes it. Checked with WirePlumber 0.4. **To check**: the same rule with WirePlumber 0.5 (Fedora, recent Ubuntu), and what Proton sees. WirePlumber stops, and all sound with it, if it cannot read a rule: `on` always makes it readable by everyone.

### Mac Station, the sound card apart

CoreHID's virtual controller stays; the Station's sound module (`server/macos/audio-driver/KyberNowPad.h`) shows a four-channel “DualSense Wireless Controller” card next to it, with the real one's identifiers. No driver nor right to add: this module already is the one for the Station's sound and microphone.

**Written, tried by calling the module as the system would; never installed, nor tried in a game.**

- **For the length of a session.** kynput reads a hidden input, “KyberNow Manette (retour)” (Mac patch `0116`): that reading makes the card appear, its end removes it, even if the Station stops dead.
- **Never the Mac's output**: the module refuses it, and Link does not take it for a real controller.
- **Opened and closed on a thread apart**: Core Audio can take its time there, and the other controllers do not wait. The app is only told about the sound once the card is open.
- **One card only**, for the first DualSense of the first session: nothing says which controller a game speaks to. The others rumble as before.
- **Older module** (Station updated, its module not yet replaced): no card, nothing else changes.

**The limit**: macOS announces no rumble for a virtual controller. A Mac game that only goes through GameController will not rumble, card or not. A game that looks for the controller's sound card (a Windows game run on a Mac, for example) may.

**Why not a whole USB controller**, as on Linux: macOS can create a virtual USB controller (`IOUSBHostControllerInterface`), with a right to ask Apple for, but a project that uses it says sound transfers do not go through.

## Latency

Buttons, sticks and triggers keep their path. Motions are grouped by 4 ms (the gyroscope's average keeps the rotation right), never retried, and a still controller only sends ten per second.

**On the network.** Kyber sends every input on a single QUIC stream, in order: a lost packet holds back the next ones. Motions, and a finger sliding on the touchpad, therefore leave on a stream of their own, opened by the first one (`server/kyber-patches/0099`). A finger put down or lifted and the touchpad's click stay with the buttons. Measured on 29/12/2026 (`cargo run --release -p kybernow-core --features pyrowave --example touches_et_mouvements`), wait of a button in milliseconds, travel included, 28 s per case:

| One way, losses | | Median | 95% | 99% |
|---|---|---|---|---|
| 2 ms, 0% | without motions | 3.0 | 4.2 | 4.4 |
| | 250 per second, own stream | 3.0 | 4.1 | 4.4 |
| 2 ms, 1% | without motions | 3.1 | 4.3 | 46.4 |
| | same stream | 3.2 | 4.4 | 13.8 |
| | own stream | 3.1 | 4.2 | 5.3 |
| 15 ms, 1% | without motions | 16.5 | 17.2 | 74.1 |
| | same stream | 16.5 | 30.4 | 53.5 |
| | own stream | 16.5 | 17.2 | 22.6 |

With its own stream, a button never waits longer than before, and less when the network loses packets: steady sending reveals the loss sooner. This is a fake network on one computer, not a real link.

**In the app.** Mac and Windows read controllers every 4 ms instead of 10 when a computer uses the motions; buttons gain from it. Effects are played like rumble, the last one replacing the others.

## Stations

- **Common** (`kynput/src/dualsense.rs`, patch `0098`): a DualSense's USB input report, its feature reports, the reading of its output reports. The calibration announced is neutral: the measure is exact for whoever applies it (Linux, SDL, Steam) and for whoever ignores it. The sensors' clock follows the device's, not the arrival of packets.
- **Rumble**: an output report without a rumble flag stops the motors, as on a real controller; that is how SDL stops them.
- **Address**: Linux refuses two DualSense with the same Bluetooth address. Each session has its own process, which counts its controllers from 0: a number drawn once per process sets the host's apart from a guest's.
- **Linux** (`0016`): uhid and the kernel's `hid-playstation` driver. Tried on 29/12/2026 (Ubuntu 24.04, kernel 6.8, no network):
  - kernel (`evdev`): 90 °/s and 1 g read back exactly, touchpad with two fingers, click, battery. From a button reaching the Station to a program reading it: median 0.15 ms, 95% 0.27 ms without motions; 0.08 and 0.13 ms with 250 motions per second;
  - SDL 3, through `hidraw`: sensors, touchpad, click, buttons, and the way back to the app for the light, a trigger effect and a rumble;
  - SDL 2 (2.30.0 and 2.32.8) does not see the `hidraw` of a virtual USB controller and goes through `evdev`: buttons and rumble, sensors with 2.32, but no touchpad, light or triggers. A game that ships an old SDL stays there;
  - the controller now announces a real one's HID version (1.11). With the former one, SDL 2 got the button order wrong: cross came as square, already in 0.13.5.
- **Mac** (`0021`): the “KyberNow Manettes” helper does not change; it already gave back the output reports. GameController, SDL and Steam read a real DualSense's reports. **To check**: that GameController gives sensors and triggers for a virtual controller (it does not announce rumble there, [station-macos.en.md](station-macos.en.md)).
- **Windows** (`0098`): ViGEmBus's DualShock 4 gets the complete report (ViGEmBus 1.17 and later; older, the short report as before), and its light comes back. The driver forgets a report that arrives with no pending read: a button, a stick or a finger is now tried again, for about 3 ms. All controllers share one thread: if the driver stays silent, it is waited for once only, until it takes a report again. What it refused is given to it again every 10 ms until it takes it: a released button does not stay down, a controller that stopped no longer turns. Simulated on a Mac, 400 buttons refused in a row: 2.6 ms of waiting in all, against 3.9 s without this rule. Only one motion per controller waits in the queue, always the last. None of this has run on Windows.

## A real DualSense on Windows: to be decided

**Test of 2027-01-02, in a virtual machine only; nothing is shipped nor installed for anyone.** usbip-win2 0.9.8.1, Windows 11 on ARM (26300), secure boot on (`server/gamepad-usb/src/windows.rs`, test program `examples/essai_windows.rs`):

- **Installed our way**, without the project's installer: 22 seconds, no restart; the filter is only listed on our virtual controller's hub, no other USB port moved. The receive mode behind the known blue screen is never asked for.
- **The whole controller is seen**: game controller, speaker, microphone. 500 button presses out of 500 read back, 0.2 ms median; output and feature reports; the four sound channels arrive at the level played.
- **Plugs**: twenty, three times in a row, and a cut in the middle of a sound. A hibernation, then a Windows shutdown, with the controller plugged in and a sound playing: clean. **No blue screen**, in two runs, the second from a fresh machine.
- **An hour without stopping**, sound and buttons together. The sound had holes, up to 4 seconds: the virtual machine freezes at times (a witness thread that only wakes up stops with it). How steady the sound is remains to be measured on a real PC.
- **Sound output**: Windows takes any card that arrives as its default output. The helper notes what was chosen, and puts it back at once (`default_sound.rs`): eleven plugs out of eleven. A real DualSense, or ours chosen by hand afterwards, is left alone.
- **Removal**: controller, driver, filter and the traces of plugged controllers go without a restart. Windows keeps the driver's service key, marked for deletion, until the next restart; after it, the computer is identical to what it was. The driver can be installed again without waiting for that restart.
- **Link**: the driver comes to us over TCP, on 127.0.0.1, a random port open for the length of a plug; the connection must be the system's, and know a name drawn at random.

Left: a real PC (x64, ordinary sleep, steadiness of the sound, games). The program that would hold it for kynput (`kybernow-gamepad.exe`) exists; without a driver installed by us, kynput does not look for it and the DualShock 4 stays.

Study of 29/12/2026, on documents only; **no driver was installed or tried**. Windows offers no way to create a controller without a driver. Everything else is written and tried against a fake driver (`kynput/src/dualsense_driver.rs`); with no driver chosen, nothing changes.

| Way | Licence | Controller sound | x64 | ARM64 | Signature | Risks |
|---|---|---|---|---|---|---|
| Driver of [usbip-win2](https://github.com/vadimgrn/usbip-win2), with our local USB/IP server | BSD-2 | yes | yes | yes | Microsoft, done by the project | kernel; in 0.9.8.1 its filter attaches to every USB 3 hub and a blue screen is confirmed; fixes written, not released |
| Our own driver, user mode (UMDF2) | ours | no | yes | no | ordinary certificate | trust dialog at installation; a similar driver is refused by BattlEye |
| Our own driver, kernel mode | ours | yes | yes | yes | Microsoft, with an EV certificate | cost, delays, blue screens on us |
| ViGEmBus | BSD-3 | no | yes | yes | already signed | archived repository; DualShock 4 only |

ViGEmBus stays in every case, and the “Xbox” choice goes back. No driver should be promised for online games: two games refuse to start with a similar driver, and anti-cheat vendors publish no rule.

## Still to try

**The controller's sound, Mac Station**: sound module installed, a session with a DualSense; the card appears in Audio MIDI Setup, the Mac's output does not change, it goes away at the end. Then a game that uses it.

**The controller's sound, Linux Station** (`kybernow-station-gamepad on`): a distribution with WirePlumber 0.5 (Fedora), a real sleep and its wake-up. Then with a real DualSense plugged in over USB on a Mac, a PC or a Linux computer: fine haptics and speaker in a game that uses them, cable removed in the middle of a game, one hour in a row.


With a real DualSense. Nothing was tried that way, Steam included. Start with the Linux or Mac Station, over USB then Bluetooth; then the Windows Station, with “DualSense” chosen (gyroscope, touchpad and light, without the triggers). Steps 1 to 5 show in Steam, “Test controller”.

1. Press each button: the right one lights up, cross is cross.
2. Turn the controller, then lay it down: the picture follows, then stops.
3. Slide one finger, then two; lift, put down elsewhere: the dots follow, without going back to the former place.
4. Click the touchpad: the touchpad responds, not Create.
5. Look at the battery: about the controller's own.
6. Press R2 in a game with adaptive triggers: it stiffens, the light changes.
7. Open the session menu while turning the controller: the game no longer moves.
8. Leave the app (iPhone, iPad, Apple TV, Android), come back: triggers and light are released, then come back; nothing turns meanwhile.
9. Choose “Xbox”, then “Auto”, in the middle of a game: the game's icons change, the controller still responds.
10. Switch the controller off, then on: everything works again.
11. Leave the session: loose triggers, original light.
12. Invite someone who also has a DualSense, Linux Station: both controllers respond.
13. Mix a 0.13.5 app and a 0.90 Station, then the reverse: buttons and rumble as before.
14. LG TV: read in the log what the controller gives there.
