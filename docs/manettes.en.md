# Controllers: a stick that moves on its own

English · [Français](manettes.md)

A 0.90 feature: the “Controllers” page shows a drifting stick and fixes it, asking for nothing but to let go of it. **Rules and texts written, drawing proposed, nothing coded.** See also [latence-manettes.en.md](latence-manettes.en.md) and [dualsense.en.md](dualsense.en.md).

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

A worn stick does not always settle in the same place. As long as the page is open, a stick released outside its circle for one second therefore widens the zone, and the page says so.

**Offering.** On the page only, if the stick stays still for a second and a half more than 8% from the centre. Below that, the page says “It comes back to the centre”: measuring is still possible.

**Where it applies.** Once, at the entrance of the core: the computer's games, consoles, the controller as a mouse and the app's menus read the same corrected value. The dial reads the raw value.

**Never twice.**
- Android adds the zone the controller declares (`flat`), axis by axis. With a zone of ours on that stick, it is ignored; without one, nothing changes.
- The controller drawn on the phone's screen already has its own: it is neither measured nor corrected.
- A session moves from one device to another without the zone: it belongs to the controller, on this device.

**Buttons.** They do not go through this computation. Their delay is measured before and after.

## What is kept

Per controller, on this device: make, model, and number when the system gives it.

| Device | Number | Two controllers of the same model |
|---|---|---|
| Mac, Windows, Linux, LG (SDL) | when the driver reads it (DualSense, DualShock 4, Switch Pro) | each its own |
| Android | the system's identifier (`descriptor`), to be checked with two controllers of the same model | each its own, otherwise the same |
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

## Planned tests

- **Computation**: round zone in every direction, no jump at the edge, end of range reached, 0% identical to the byte, bounds, triggers.
- **Measuring**: clear drift, healthy stick, held stick, worn stick, stick settling elsewhere, cancelling.
- **Controllers**: plugged in again, two of the same model with and without a number, whole DualSense, “Auto”, “DualSense” and “Xbox”, Android's zone never counted twice, on-screen controller ignored.
- **The same value everywhere**: computer, console, controller as a mouse, menus.
- **Button delay**, before and after.
- **By the author**: their drifting controller, on their Shield.
