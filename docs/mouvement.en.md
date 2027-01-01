# Motion in the 0.90 interface

English · [Français](mouvement.md)

The contract shared by the Link apps, Admin, the relay, the installers and the site. It describes the six gestures of the “Crystal” mockups (`docs/refonte-0.90/cristal/mouvement.js`) and the opening of the block. The values live in [`brand/v3/source/jetons.json`](../brand/v3/source/jetons.json) (`motion`, `curves`) and reach each language through `brand/v3/produits`.

A menu is born from the control that opens it. A **front** of light at 45°, parallel to the cut in the symbol, crosses the surface and reveals each item as it passes. What closes is faster than what opens, along the same path.

## Rules

1. One animation per gesture. The old menu entrances are replaced, not added to.
2. Nothing waits for an animation to end: click, keyboard, controller and screen reader act from the start.
3. An opposite gesture restarts from where the front is, in the same direction.
4. A value that changes never replays its panel's entrance.
5. A background blur is switched off while a front moves (plain fill `sessionFrontFill`), then restored.
6. System menus, dialogs and notifications keep their own motion.
7. The system's reduced motion setting is followed at all times, without restarting the app.

## Where the maths lives

| Where | What |
|---|---|
| `kybernow_rules::motion` (`apps/core/rules/src/motion.rs`, re-exported by the core: `kybernow_core::rules::motion`) | The pure maths: plan of a front, clip, beam, item entrances, curves. No allocation, no dependency |
| `brand/v3/produits/web/mouvement.js` | The same maths, and the six gestures ready for a page |
| `brand/v3/produits/swift`, `kotlin` | Durations and curves only (`KN.Motion`, `KnTokens.Motion`) |
| `brand/v3/source/mouvement-vecteurs.json` | The mockup as measured in Chrome: the tests of both implementations follow it to a hundredth of a point |

**A native app calls the core once per gesture**, at the start: `Front::open(…)` returns the plan (direction, start, end, duration, curve), `front.item(…)` the delay of each item. Its own engine (Core Animation, SwiftUI, Compose) then animates a single value, the distance `d`, with that curve. The structures are `repr(C)` and live on the stack: a call through a bridge is not measurable. The bridge functions (`apps/apple`, `apps/android/jni`) are added with the first screen that uses them. Linux and LG TVs, which draw everything themselves, read `distance_at(ms)` on every frame, without a bridge. Windows, Admin, the web client, the installers and the site use `mouvement.js`.

The Android app does this calculation in Kotlin (`apps/android/app/src/main/java/fr/leslignesclaires/kybernow/ui/cristal/Front.kt`): its tests run without the native library. `FrontTest` holds it to the same measurements as the core. A rule that changes must change in three places: core, web page, Kotlin.

## The front

Surface coordinates: origin at the top left, y downwards, `W` × `H` points, `c` the side of the cut corner at the bottom right (0 without a cut corner).

**Direction and start.** The centre of the control is clamped into the surface: `x` to [0, W], `y` to [0, H].

- `(x + y) / (W + H) ≤ 0.5`: the front starts from the **top left**. This is a control above or to the left. Start: `d₀ = max(36, 0.55 × (x + y))`.
- otherwise it starts from the **bottom right**: `d₀ = max(36, 0.55 × (W + H − x − y))`.
- without a control: top left, `d₀ = 44`.

**Clip.** For a distance `d`, keep:

| Start | Visible points | Polygon |
|---|---|---|
| Top left | `x + y ≤ d` | (0, 0), (d, 0), (0, d) |
| Bottom right | `(W − x) + (H − y) ≤ d`, outside the cut corner | (W, H − c), (W, H − d), (W − d, H), (W − c, H) |

The points go beyond the surface: its edges stop them. The slope is always that of the cut in the symbol, from bottom left to top right.

**Beam of light**, when opening only: 2 points thick, colour `beam`, parallel to the front, its axis moved one point inwards in x and in y (`x + y = d − 2`). Two `sheath` glows: blur 10 and spread 1, then blur 34, spread 4 and opacity 0.45. It is clipped by the rounded edges of the surface. Opacity 1 until half the time, then down to 0 at the end, linearly.

## The six gestures

### Open (`ouvre`, `Front::open`, `open`)

- `d` goes from `d₀` to `W + H − c` (top left) or `W + H` (bottom right), curve `out`.
- Duration: `min(420, 250 + 0.11 × (W + H))` ms.
- Each visible item (40 at most) goes from transparent to opaque in 260 ms, curve `out`, and slides 7 points in x and in y **along with the front**: from (−7, −7) when starting at the top left, from (+7, +7) otherwise.
- Its delay: `p × duration × 0.42`, where `p` is the position of its corner nearest the start: `(x + y) / (W + H)`, or `(W + H − x − y − w − h) / (W + H)`.

### Close (`ferme`, `Front::close`, `close`)

- `d` goes from the whole surface to `0.6 × d₀`, 170 ms, curve `sym`, without a beam.
- The whole surface keeps its opacity until half the time, then fades linearly.
- The caller removes the surface at the end. It waits for that end before restoring the original clip, otherwise the surface reappears for a frame.

### Swap (`passe`, `swap_*`, `swap`)

Next page, back, tab, submenu. Direction 1: further; −1: back.

- The old content, frozen, fades linearly in 90 ms and slides 18 points against the direction.
- The surface takes its new size in 260 ms, curve `out`, if it changes by more than one point.
- The new content cascades in: 10 points of shift on the side of the direction, 12 ms of initial delay.

### Expand (`deplie`, `expand`)

- Height and opacity, from the current value to the full height in 260 ms (`out`), or to zero in 170 ms (`sym`). The starting opacity is the uncovered share.
- On a fresh opening, the content cascades in without a shift, after 40 ms.

### Marker (`repere`, `marker`)

The background of the active choice slides and resizes in 240 ms, curve `out`. First placement: no animation. A single marker per group.

### Cascade (`cascade`, `list_item`)

A list or results arriving: 24 items at most, a fade and a 14-point slide in 240 ms, curve `out`, 22 ms apart, 220 ms of delay at most. The following ones are simply there.

## Interruption

| What happens | Result |
|---|---|
| Reopening during a close | The front restarts from its distance, **same direction**, with the duration of a full opening; items do not replay their entrance |
| Closing during an opening | Same direction; it starts from its distance and ends at `0.6 × d₀` of the given control |
| Collapsing during an expansion, or the reverse | The height starts from its value; no cascade |
| Swapping during a front | The front stops at once, the surface is whole |

## Reduced motion

| Gesture | Instead |
|---|---|
| Open | 120 ms fade |
| Close | 90 ms fade |
| Swap, expand, marker, cascade | Nothing: the final state at once |
| Block when connecting | The beam lights up at once, the picture fades in over 220 ms; 200 ms on the way back |

## The block

Two values, from 0 to 1: `feu` (the beam crosses the cut) and `ouv` (the halves part). What they draw is in [plongee.en.md](plongee.en.md).

| Gesture | Value | Duration | Curve |
|---|---|---|---|
| A connection step | `feu` → steps passed / number of steps | 260 ms (200 ms for the first) | `out` |
| Glow of a connection under way | one pass along the cut | 1,600 ms loop, 1,310 of them passing | `wait` |
| Connecting, 1 | `feu` → 1 | 360 ms × (1 − feu); after the steps, 120 ms | `beam` |
| Connecting, 2 | `ouv` → 1 | 690 ms × (1 − ouv) | `split` |
| End of session, 1 | `ouv` → 0 | 640 ms × max(0.3, ouv) | `join` |
| End of session, 2 | `feu` → 0 | 360 ms | `out` |
| A computer goes off or on | `vie` | 700 ms | `out` |
| Changing the picture behind the block | fade of the old one | 420 ms | the system's ease-out |

`feu` starts at once. `ouv` starts as soon as the beam is lit and there is a picture to enter: the last known one is enough, the session's first picture is not awaited. With no picture at all, the block stays lit until the video, which fades in. A new call picks up the current values. A connection cancelled before the opening puts the beam out without waiting.

The steps, their marks and the glow: [plongee.en.md](plongee.en.md), “The steps”. It is the only loop in the interface; it stops with the connection screen.

**Coming in through an edge** ([ecran-en-plus.en.md](ecran-en-plus.en.md)). On a device that became an extra display, the block straddles the edge that touches the computer: the left one if it is placed on the right, and the other way round. `edge_place` gives its place: on the edge, halfway up, side `min(0.52 × width; 0.62 × height)`. The block goes there in 360 ms, `out` curve, while the beam lights up, then opens and closes there with this table's gestures. Reduced motion: in place at once, then the fade.

The stele of a console follows the same steps, with its own durations: [plongee.en.md](plongee.en.md), “The stele of consoles”.

## Startup

The system shows a still image, the block switched off, without text. The app's first picture is the same, in the same place; then (`startup` in `jetons.json`, in milliseconds from that first picture):

| Start | What moves | From … to |
|---|---|---|
| Normal, 640 ms | the block lights up | 0 to 200 |
| | the beam runs through the cut, curve `beam` | 90 to 330 |
| | the block reaches its place and size | 200 to 560 |
| | the computer's last picture appears | 240 to 600 |
| | the home screen appears and rises 10 points | 330 to 640 |
| | the home screen is there: the beam goes out, curve `out`, unless a connection has started | 640 to 1000 |
| First opening, 560 ms | the block, off, reaches its place | 60 to 420 |
| | the welcome screen | 200 to 560 |
| From a title | the block lights up in place; the beam follows the connection; the picture opens as when connecting | depends on the network |

Except for the beam, everything follows the `out` curve. The home screen accepts a press as soon as it shows. Slow start: nothing before 2 s, then what the app is doing; after 8 s, “Open without waiting”. Reduced motion: the home screen at once, with a 200 ms fade.

The still images for each system are in `brand/v3/produits/demarrage`. The system's image and the app's first one must overlap to the pixel: an app that can export its own block replaces the image with that export. Reasons and limits: [DEMARRAGE.md](refonte-0.90/DEMARRAGE.md) (in French).

## Checking

- `cargo test -p kybernow-rules motion`: the core's maths against the measurements.
- `node --test "brand/v3/tests/*.test.mjs"`: the maths for pages, and the source against the mockups.
- `node brand/v3/tools/releve-mouvement.mjs --web`: the module for pages, played in Chrome, returns exactly the mockup's measurements.
- In an app: freeze the gesture at 10, 25, 50 and 75% and compare with `brand/v3/planche/mouvement-maquette.png`.

## Known limits of the mockup

- Reopening in the second half of a close gives the surface its opacity back at once: only the distance restarts from where it is. A native app may resume the opacity too.
- Closing restores the original clip two frames after the end: the surface must be hidden before that.
