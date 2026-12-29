# Interface sounds in 0.90

English · [Français](sons.md)

> **A proposal, awaiting the author's approval. No app plays these sounds yet.** The author first picks a family, or a mix, on the listening page [`brand/v3/sons/ecoute.html`](../brand/v3/sons/ecoute.html).

Eight short sounds from a single family: a block of crystal set in plaster. They start from gestures on real materials (thick glass, plaster, wood, brass, a breath of air), cut, tuned and balanced by [`brand/v3/sons/sons.py`](../brand/v3/sons/sons.py). Where they come from, the model that produced them and its licence: [`RECETTE.md`](../brand/v3/sons/prises/RECETTE.md) (in French).

| Family | Materials |
|---|---|
| Cristal (Crystal) | Thick glass, touched and rubbed |
| Plâtre (Plaster) | Plaster set down and slid, a breath of air |
| Atelier (Workshop) | Crystal and plaster, with a little wood and brass |
| Synthèse (Synthesis) | No recordings: the first version, entirely computed, kept for comparison |

File names: `pass` (Crossing), `back` (Return), `knock` (Knock knock), `key` (Key), `notch` (Notch), `lamp` (Lamp), `clap` (Clapperboard), `snag` (Snag).

## What plays when

| Sound | Exactly when | Where |
|---|---|---|
| Crossing | The block starts to open (the [engine](plongee.en.md)'s “opening” phase), not on the click | All Link apps, web client |
| Return | The block starts to close (“closing” phase); a session cut off by a failure plays Snag instead | All Link apps, web client |
| Knock knock | A request arrives: new device, guest, borrowing. Once per request, at least three seconds apart | The host's device; the Station icon if nobody is in a session |
| Key | Access is granted | The device that was waiting |
| Notch | The selection moves, with a controller or a remote | Android TV, LG, Linux, Steam Deck, Raspberry Pi; Windows and Mac with a controller |
| Lamp | The computer being woken answers | The app that woke it |
| Clapperboard | Recording has really started, not on the click | The device that started it |
| Snag | A connection, a wake-up or a request fails, and the screen says so | The app concerned |

A sound always goes with something written on screen. It is never the only way to find out.

## Rules

1. **The setting.** “Interface sounds”, under General, with “You can turn them off at any time.” It applies to this device and does not sync. Off by default, as in the plan and the mockup.
2. **Silence during a session**, except Knock knock, 12 dB lower. Crossing is the last sound before the session, Return the first one after it.
3. **Microphone on: no sound at all**, Knock knock included. The request is shown, and vibrates if the device can.
4. **Never two at once.** A new sound cuts the previous one with an 8 ms fade. Notch does not cut the others: it stays silent. It never repeats within 60 ms.
5. **No Notch for touch, mouse or keyboard.** None at the end of a list either, when nothing moves.
6. **Silent mode wins**: the iPhone switch, Do Not Disturb for the Station icon, a muted ringer on Android.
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
| Mac | `AVAudioPlayer`, one per sound, `prepareToPlay()` at launch | |
| iPhone, iPad | `AudioServicesPlaySystemSound` | Follows the silent switch and leaves the audio session alone, which a session sets to `.playback`. No volume control: a second, quieter Knock knock file |
| Apple TV | `AVAudioPlayer` | The system already makes a sound when focus moves: no Notch |
| Windows | Web Audio in the home page; in-memory `PlaySoundW` for Knock knock during a session | The home screen is a page, the session another window |
| Linux, Steam Deck, Raspberry Pi | A separate SDL output, like `device/chime.rs` | 512-frame buffer, 11 ms. Open it on the first sound, close it after 5 s of silence |
| Android, Android TV | `SoundPool`, usage `ASSISTANCE_SONIFICATION` | Follows the muted ringer. On TV, turn off the system's navigation sounds in our views, or Notch is heard twice |
| LG | An SDL output, closed before the session | First check that the TV accepts two outputs; if not, no Knock knock during a session |
| Browser | Web Audio, `latencyHint: 'interactive'`, resumed on the first click | Before that click the browser holds sound back: stay silent |
| Station icon | The notification's sound: `UNNotificationSound` on Mac, `PlaySoundW` and a silent notification on Windows, `sound-file` on Linux | Only Knock knock, and only with no session open |

A family's eight WAV files weigh about 0.9 MB, and 0.2 MB as FLAC. Pages and Android read FLAC; the others take WAV. No MP3 or AAC: they add silence at the start.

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
python3 brand/v3/sons/sons.py            # sounds, measurements and listening page (numpy, ffmpeg)
python3 brand/v3/sons/sons.py --verifie  # recompute and compare with the fingerprints
```

The takes are in the repository and the seeds are fixed. Another numpy version may change a last digit, and so the fingerprint, with nothing to hear.

## To be decided

1. **The family**, or one sound from one and one from another.
2. **Clapperboard.** A recording always starts during a session, so rule 2 would silence it every time. Proposal: play it like Knock knock, 12 dB lower, once, since the person has just asked for it. It would not be in the video.
3. **Off by default?** That is what the plan says. If so, the welcome screens could offer them once.
4. **The KyberNow Link OS startup sound** is older and has a different character. Keep it, or remake it in the chosen family.

## Next

Once the family is chosen, its eight files go into `brand/v3/produits/sons`, fingerprinted like the images, and the other families are removed along with their takes. Each app wires them in its own batch, with a test on a real device.
