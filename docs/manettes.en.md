# Controllers: a stick that moves on its own

English · [Français](manettes.md)

A 0.90 feature: the “Controllers” page shows a drifting stick and fixes it, asking for nothing but to let go of it. **The computation, the measuring and the per-controller storage are in the core ([`pad_zone.rs`](../apps/core/src/input/pad_zone.rs)). The page is written for Android (TV, phone and tablet), the Mac, iPhone and iPad, Apple TV, Linux and LG; the other apps follow. In an app without it, nothing changes.** Drawing approved by the author, in the mock-ups: “Manettes” scene on TV, “Controllers” in the app settings on desktop and phone. See also [latence-manettes.en.md](latence-manettes.en.md) and [dualsense.en.md](dualsense.en.md).

## What the person goes through

1. “Controllers” page: their controller, live. A dial shows the true position of each stick. A drifting stick has its dot off centre, and the page offers “Fix this stick”.
2. “Let go of the sticks”, two seconds.
3. A circle appears around the centre: whatever moves inside it no longer counts. A bar adjusts it, “Put it back as it was” erases it.

The page never offers anything by itself during a session. The words “dead zone” come second, for those who know them.

## Rules, in the core

**The zone.**
- Round, one per stick, from 0 to 40% of the range, to the percent. 0: nothing changes, to the byte.
- Inside the zone, the game gets the exact centre. Beyond it, the range is rescaled in the same direction: `(r − zone) / (1 − zone)`. It therefore starts again from zero at the edge, without a jump, and always reaches the end.
- At the end of the range and in the corners (`r ≥ 1`), the value is the controller's.
- A zone needs both axes of a stick: one axis changing may send both.
- **Triggers**: the same computation on a single axis, only if their rest is not at zero.

**Measuring.** Two seconds. The first half second does not count: the stick is coming back. Then:

| What the stick does | Answer |
|---|---|
| strays from its average position by more than 6% of the range | it is being held: measuring starts again by itself |
| settles more than 40% from the centre | it is worn out: no zone is set |
| settles elsewhere | zone = the point furthest from the centre, plus 3%, rounded up |

A worn stick does not always settle in the same place. As long as the adjusting page is open on it, a stick released outside its circle for one second therefore widens the zone, and the page says so. From the list, nothing grows. “Released”: it got there in one go, as if brought back by its spring. Moved there slowly, or settled more than 15 points outside the circle, it is being held: nothing grows.

Pushed more than 80% from the centre, a stick is being held, never “worn out”: no spring leaves it there.

**Offering.** On the page only, if the stick stays still for a second and a half more than 8% from the centre. The offer stays until the stick has rested at the centre: the stick is also used to reach the button. Below 8%, “Adjust the sticks” opens the same page: it says “It comes back to the centre”, and one can measure anyway, or change a setting.

**While measuring and adjusting**, pushing the stick no longer moves from one button to the next: it is being tried. The d-pad and the remote still do.

**Where it applies.** Once, at the entrance of the core, for the computer's games and consoles. The controller as a mouse and the menus an app computes itself must ask the core for the same corrected value. The dial reads the raw value.

**Never twice.**
- Android adds the zone the controller declares (`flat`), axis by axis. With a zone of ours on that stick, it is ignored; without one, nothing changes in a game. **With the page open, the app always gives the raw value, zone set or not**: otherwise an 8% drift under a 10% `flat` would measure as zero, then come back in a game once `flat` is set aside.
- The controller drawn on the phone's screen already has its own: it is neither measured nor corrected.
- A session moves from one device to another without the zone: it belongs to the controller, on this device.

**Delay.** Buttons do not go through this computation. Measured on an Apple silicon Mac, from the entrance of the core to the send queue, nine runs each, median (lowest to highest):

| | Before | After, no zone | After, 18% zone |
|---|---|---|---|
| A button | 201 ns (194 to 208) | 207 ns (196 to 210) | 206 ns (194 to 209) |
| An axis | 115 ns (109 to 119) | 125 ns (115 to 129) | 211 ns (202 to 217) |

Buttons: no difference beyond the noise of the measurement. An axis without a zone costs about 10 ns more, one hundred-thousandth of a millisecond, and waits for nothing more: axes still leave in 4 ms slices. The measurement counts neither the controller, nor the system, nor the network. To redo it: the `delai_des_manettes` test, in `apps/core/src/gamepads/mod.rs`.

## With a game's own zone

Many games already have a dead zone. Microsoft recommends 24% on the left and 26.5% on the right for an Xbox controller; other games use 10%, or let you choose. **The two partly add up**: the game applies its own to the value already corrected. With our zone `z` and the game's `g`, movement starts when the stick is at `z + g × (1 − z)` from the centre.

| Our zone | Game at 10% | Game at 24% |
|---|---|---|
| none | 10% | 24% |
| 8% | 17% | 30% |
| 12% | 21% | 33% |
| 18% | 26% | 38% |
| 25% | 33% | 43% |

**What does not change**: no extra jump, the direction, and the end of the range, always reached. The game stays playable as usual.

**What changes**: the stick must be pushed further before the game reacts, and the useful range is a little shorter. At 18% in a game at 24%, that is 14 more points, and it can be felt when aiming.

**When the setting is of no use.** A game whose zone is larger than the drift already hides it: a 14% drift does not show in a game at 24%. The setting is for games with a small zone, menus and the desktop. If a game lets you choose its zone, lowering it makes up for the sum.

KyberNow does not know which zone the game has: it can neither read nor infer it. Measuring therefore takes the smallest zone that calms the stick, and the bar can reduce it.

## What is kept

Per controller, on this device: make, model, and number when the system gives it. A wireless controller's number is a Bluetooth address: only its fingerprint is kept. A controller without a number never takes the zone of another that has one.

| Device | Number | Two controllers of the same model |
|---|---|---|
| Mac, Windows, Linux, LG (SDL) | when the driver reads it (DualSense, DualShock 4, Switch Pro) | each its own |
| Android | the `descriptor`, when it comes from a number; otherwise it only holds the make, the model and a rank, and the app sets it aside (`PadNumber`) | each its own with a number; otherwise the same, and the page says so |
| iPhone, iPad, Apple TV | none: GameController does not give it | the same for all, and the page says so |

The zone follows the controller when it is plugged in again, over USB as over Bluetooth if the number is the same, and whatever the “Auto, DualSense, Xbox” choice, which only changes what games see.

## Texts

The table in [manettes.md](manettes.md#textes) gives both languages.

“Put it back as it was” acts at once, without asking: measuring again takes two seconds.

## Accessibility

- The dial is read out: “Left stick, 14% from the centre, to the right”, then “centred”. It does not announce every movement.
- The bar is set with the keyboard, the controller's d-pad and a screen reader, in 1% steps.
- The orange of the drift is never alone: the dot has a ring around it, and the sentence says it.
- Reduced motion: the ring of the two seconds moves by quarters.

## What an app has to do

1. At launch: `pad_zone::global().load(stored text)`.
2. Each time a controller is plugged in, before its first axis: `identify(id, PadIdentity::new(make, model, number))`; when unplugged, `forget(id)`. Mac and Windows: already done by the core's reader.
3. Give the core the controller's **raw** value, with no other zone on a stick that has ours.
4. The app's menus and the controller as a mouse: `stick(id, …)` gives the corrected value. To be checked in every app that computes the mouse itself: Android (`PadMouse`), Linux and LG (`mouse_input`, which reads the controller's value today).
5. The page: `Gamepads::page_open(id)`, then `page_tick(raw position)` on every frame, even when nothing moves, but never before the first position received from that controller: an assumed zero would measure as a healthy stick. One position per controller: another one moving does not erase it. The core offers, measures, sets the zone and grows it; `Shown` says what to show (`packed()` for the bridges), and `changed` when to store `json()`. `page_adjust` says which stick is being adjusted; `page_measure`, `page_cancel`, `set_zone` for the buttons and the bar, `page_close` when leaving.
6. The app is no longer in front (another app, the notification shade, a window in the background): cancel the measuring and forget the position, then wait for a new movement. The system sends nothing any more, and a tilted stick would pass for a still, off-centre one.
7. The setting stays on the device: neither the account, nor a transfer to another one.

Mac, iPhone and iPad: `KyberKit/PadSticks.swift` and `Cristal/ReglagesManettes.swift`, through the Apple bridge ([coeur-apple.en.md](coeur-apple.en.md)). On a phone, one screen at a time (`RgPadsHand`); lying down, the dial sits beside the text. iPhone and iPad read their controllers through `GamepadBridge`: back in the app, the page waits for the stick to have moved. On the Mac, outside a session, the core's reader runs while the page is open, and reads the stick position again: SDL does not report that of an off-centre stick nobody has touched.

Windows: page `Gamepads.svelte`, rule `src/sticks.rs`, thread `src/ui/sticks.rs`. When the app goes behind another one, the measurement is dropped and the position is read again on return.

Android: `model/StickZones.kt` and `ui/gamepads/StickPage.kt`. A controller whose number changes from one connection to the other is measured again; it never takes another one's zone.

## Tests

Written, in the core: computation, measuring, held or worn stick, growing circle, a game's zone, two controllers of the same model with and without a number, plugging in again, damaged setting, value corrected only once towards the computer and towards a console, “Xbox” chosen.

Written, on Android: offering, measuring, adjusting and putting back with the remote; cancelled measuring; setting stored, read again, controller in another slot; on-screen controller ignored; a single zone for the controller as a mouse.

Linux and LG: the page and its path are in `apps/ui-common` (`vues/manettes.rs`, `appli/manettes.rs`), and the link with the core in `sticks.rs`, the same for both. SDL says nothing about a stick that doesn't move: its position has to be asked for (`Pads::position`), and nothing is measured before the first one. With the app set aside or the device asleep, SDL no longer follows the sticks: measuring stops, and waits for the stick to move once you're back. Menus and the controller used as a mouse get the corrected value (`Pads::corrected`), without the pointer's fixed zone; the game gets the raw value, which the core corrects once. The setting is written one second after the slider's last step. Tried with a remote, without a real controller.

Apple TV: `Cristal/SticksTV.swift`. tvOS moves the focus with the stick by itself; while adjusting, the other buttons don't take it as long as the stick is pushed. A very quick flick may still change button: to be checked with a real controller.

Still to come, with the other pages: the menus and the mouse of each app.

- **By the author**: their drifting controller, on their Shield.
