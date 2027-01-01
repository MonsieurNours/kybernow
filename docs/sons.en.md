# Interface sounds in 0.90

English · [Français](sons.md)

> **On 29/12/2026 the author chose the “Atelier” (Workshop) family, with sounds on by default.** Link for Mac, Windows, iPhone, iPad, Android, Linux and LG and the web client play them; Admin and the Station icon only play “Knock knock”. The other apps will follow.

Eight short sounds from a single family: a block of crystal set in plaster. They start from gestures on real materials (thick glass, plaster, wood, brass, a breath of air), cut, tuned and balanced by [`brand/v3/sons/sons.py`](../brand/v3/sons/sons.py). Where they come from, the model that produced them and its licence: [`RECETTE.md`](../brand/v3/sons/prises/RECETTE.md) (in French). The contact is plaster or wood, the light is crystal, with a touch of brass.

Apps take the files from [`brand/v3/produits/sons`](../brand/v3/produits/sons), as WAV or FLAC.

File names: `pass` (Crossing), `back` (Return), `knock` (Knock knock), `key` (Key), `notch` (Notch), `lamp` (Lamp), `clap` (Clapperboard), `snag` (Snag).

## What plays when

| Sound | Exactly when | Where |
|---|---|---|
| Crossing | The block starts to open (the [engine](plongee.en.md)'s “opening” phase), not on the click | All Link apps, web client |
| Return | The block starts to close (“closing” phase); a session cut off by a failure plays Snag instead | All Link apps, web client |
| Knock knock | A request arrives: new device, guest, borrowing, extra display. Once per request, at least three seconds apart | The host's device; the Station icon if nobody is in a session |
| Key | Access is granted | The device that was waiting |
| Notch | The selection moves, with a controller or a remote | Android TV, LG, Linux, Steam Deck, Raspberry Pi; Windows and Mac with a controller |
| Lamp | The computer being woken answers | The app that woke it |
| Clapperboard | Recording has really started, not on the click | The device that started it |
| Snag | A connection, a wake-up or a request fails, and the screen says so | The app concerned |

A sound always goes with something written on screen. It is never the only way to find out.

## Rules

1. **The setting.** “Interface sounds”, under General, with “You can turn them off at any time.” It applies to this device and does not sync. **On by default**, on a new install and after an update. The plan and the mockup said the opposite: this decision replaces them.
2. **Silence during a session**, except Knock knock and Clapperboard, 12 dB lower. Clapperboard plays only once, on the device that started the recording, and is not in the video. Crossing is the last sound before the session, Return the first one after it.
3. **Microphone on: no sound at all**, Knock knock and Clapperboard included; a sound already playing stops, in 8 ms. The request is shown, and vibrates if the device can.
4. **Never two at once.** A new sound cuts the previous one with an 8 ms fade. Notch does not cut the others: it stays silent. It never repeats within 60 ms.
5. **No Notch for touch, mouse or keyboard.** None at the end of a list either, when nothing moves.
6. **Silent mode wins**: the iPhone switch, Do Not Disturb for the Station icon, a muted ringer on Android. **On the Mac**: with the app in the background, Knock knock, Lamp and a failed wake's Snag are handed to the notification, which macOS silences; with the app in front, Do Not Disturb does not mute them: macOS only tells this mode to apps that ask for one more permission, and we do not ask. **On Windows**, the same rule: outside the app, the notification keeps its own sound, which “Do not disturb” silences, and Knock knock does not play on top.
7. **Nothing goes to the computer or into a recording.** The app plays its sounds on an output of its own, never through the session's audio engine. The Station captures everything its computer plays, so its icon stays silent whenever a session is open.
8. **Nothing waits for a sound.** Files are read at launch, off the interface thread, and played in under 20 ms from a separate thread. Output missing or busy: stay silent, with no message and no retry. Never on the path of the picture, the session's audio or the buttons.
9. **Reduced motion**: sounds remain. Crossing starts with the fade.

A Bluetooth headset adds its own delay, often more than 100 ms: the 20 ms are counted up to the app's output.

## Vibration

If the device can vibrate and its vibrations are on. Never on the controller during a session: it belongs to the game.

| Sound | iPhone | Android |
|---|---|---|
| Crossing, Return | `impact(.soft)` as the picture settles | `PRIMITIVE_LOW_TICK` |
| Knock knock | two `impact(.rigid)`, 150 ms apart | two `PRIMITIVE_CLICK` |
| Key, Lamp | `notification(.success)` | `EFFECT_CLICK` |
| Clapperboard | `impact(.medium)` | `EFFECT_CLICK` |
| Snag | `notification(.error)` | `EFFECT_DOUBLE_CLICK` |
| Notch | none | none |

Vibration follows its own setting: it stays when sounds are off.

## How, app by app

| App | Simplest way | Worth knowing |
|---|---|---|
| Mac | `AVAudioPlayer`, one per sound, `prepareToPlay()` at launch | Done: `apps/macos/KyberNow/Cristal/Sons.swift`; rules and test apart (`SonsRegles.swift`, `apps/macos/tests/sounds`) |
| iPhone, iPad | `AudioServicesPlaySystemSound` | Follows the silent switch and leaves the audio session alone, which a session sets to `.playback`. No volume control: second, quieter Knock knock and Clapperboard files |
| Apple TV | `AVAudioPlayer` | The system already makes a sound when focus moves: no Notch |
| Windows | Web Audio in the home page; in-memory `PlaySoundW` for Knock knock and Clapperboard during a session | The home screen is a page, the session another window |
| Linux, Steam Deck, Raspberry Pi | A separate SDL output: `device/sounds.rs`, with rules and test in `apps/ui-common/src/sons.rs` | Written, not yet heard. 512-frame buffer, 11 ms. Opened on the first sound, closed after 5 s of silence. Without a sound server (ALSA alone), the output can't be shared: nothing during a session |
| Android, Android TV | `SoundPool`, usage `ASSISTANCE_SONIFICATION` | Written: `model/UiSounds.kt`, with rules and test apart (`SoundRules.kt`, `SoundRulesTest`); not yet heard on a device. Follows the muted ringer. On TV, turn off the system's navigation sounds in our views, or Notch is heard twice. On TV, during a 5.1, 7.1 or Dolby session, neither Knock knock nor Clapperboard until the author has listened on their Shield; in stereo, they play |
| LG | An SDL output, released as soon as it connects: `apps/webos/src/device/sounds.rs`, same rules as Linux | Written, not yet heard. No Knock knock, Clapperboard or Crossing: everything is silent from the moment it connects, until a TV is known to accept two outputs |
| Browser | Web Audio, `latencyHint: 'interactive'`, resumed on the first click | Before that click the browser holds sound back: stay silent |
| Admin, in a browser | Like the browser | Only Knock knock, and only with no session open. Open on the computer itself, it stays silent: the icon does it |
| Station icon | The notification's sound: `UNNotificationSound` on Mac, `PlaySoundW` and a silent notification on Windows, `sound-file` on Linux | Only Knock knock, and only with no session open. Its other notices are silent. On Windows, “Do not disturb” is only recognised for a presentation, a full screen or the first hour |

The eight WAV files weigh about 0.9 MB, and 0.2 MB as FLAC. Pages and Android read FLAC; the others take WAV. No MP3 or AAC: they add silence at the start.

## Durations and levels

A file starts on the contact, with no silence. The second peak of Crossing comes at about 620 ms, when the picture fills the screen.

| | Crossing | Return | Knock knock | Key | Notch | Lamp | Clapperboard | Snag |
|---|---|---|---|---|---|---|---|---|
| File, ms | 1040 | 920 | 380 | 660 | 58 | 680 | 300 | 520 |
| Block motion, ms | 690 | 640 | | | | | | |

- Perceived loudness: −24 LUFS over the loudest 200 ms, K-weighted. Notch is 4 dB lower, because it comes back often.
- True peak: −6 dBTP at most. Volume 1 in the app: the level is already in the file.
- Measurements for each sound are in [`mesures.json`](../brand/v3/sons/mesures.json). The “telephone” column is a model of a small speaker, not a real phone.

## Rebuilding the sounds

```sh
python3 brand/v3/sons/sons.py            # sounds and measurements (numpy, ffmpeg)
python3 brand/v3/sons/sons.py --verifie  # recompute and compare with the fingerprints
```

The takes are in the repository and the seeds are fixed. Another numpy version may change a last digit, and so the fingerprint, with nothing to hear.

## To be decided

**The KyberNow Link OS startup sound** is older and has a different character. Keep it, or remake it in the Atelier family.

## Next

Each app wires the sounds in its own batch, with a test on a real device.
