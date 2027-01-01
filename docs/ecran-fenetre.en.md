# The display follows the window

“Resolution › Match the window”: the KyberNow Link window changes size, and the computer's display takes that size. The session and the connection stay open. Computers only (Mac, Windows, Linux).

A computer changes size **live**, or only **on request** when its display has to be rebuilt (Windows, KDE). The session opens in a window, where the home screen was, and the computer takes that size. With any other resolution, it opens as before.

The rule lives in the core (`apps/core/src/follow.rs`), the same for every app.

## What the person sees

| Situation | What happens |
|---|---|
| The window is still moving | the picture stretches, nothing changes on the computer |
| The gesture is over, live | the last frame stays, then the sharp picture arrives at the new size |
| The gesture is over, on request | the picture fits the window; a discreet notice offers “Match the display”: “On this computer, changing the size takes a few seconds.” The command stays in the Picture panel |
| A game is open | for 10 s, then without an answer nothing changes and the command stays in the Picture panel: “Match the display to this window?”; “Keep” holds for that size, a yes for that change only |
| Display to rebuild during a recording or a share | the same question, with the reason |
| Full screen | the computer keeps its size; on the way back, the window gives its own again |
| The computer refuses | the previous size comes back, and the app says so |
| Two refusals in a row | the display stops following for this session |

A guest, a friend borrowing the computer or a session with several displays never changes the size.

## The rule

- **End of the gesture**: 80 ms after the app says so. If the system does not say it, the window must have stayed still for 400 ms.
- **Never rebuilt on its own**: a display that has to be rebuilt only changes when the person picks “Match the display”. The request holds for that size.
- **Size the display already knows**: if one is within 1% of the window, it is taken live, without asking.
- **No back and forth**: 0.8 s between two changes. A refused size is not asked again.
- **Rounding**: down, to an even number of whole points. The picture never exceeds the window. A mere rounding gap changes nothing: a session opened at the size of the window doesn't restart the picture, even if the app rounds differently or the computer lowered the resolution.
- **Bounds**: from 640 × 480 to the largest size announced at the start, never beyond 7680 × 4320, nor 4096 pixels a side in H.264.
- **Scale**: the device's, at the start of the session. It does not change with the size, or text would jump to half or double.
- **Game**: the app asks the Station before stopping the picture. If the Station cannot tell (some Linux desktops), the Game profile or a title launched from the home screen counts as a game.
- **Another resolution picked during the session**: the last request wins. During a change it waits for its end; the app always gets `Adapted` or `AdaptFailed`.
- **Larger screen plugged in during the session**: the app announces the largest screen plugged in. Beyond the room reserved at the start, a Mac has to rebuild its display: the app offers it.
- **Resuming**: after a cut, the session asks for the last size it got.
- **Recording**: live, it goes on in a new file. If the display has to be rebuilt, the app asks first: it stops after 3 s without a picture.
- **Share guests**: live, they follow. If the display has to be rebuilt, the app asks first.

## What each Station can do

| Station | Live | How |
|---|---|---|
| Mac | yes | `CGVirtualDisplay` changes mode; the largest size is reserved at creation |
| Linux, GNOME | yes | the capture asks for the picture at the new size, Mutter follows |
| Linux, Sway and Hyprland | yes | the compositor changes the mode |
| Linux, KDE Plasma | no | KWin sets the size of a virtual display when it creates it |
| Windows | the sizes it knows | SudoVDA sets its modes at creation: 800 × 600, 1280 × 720, 1366 × 768, 1920 × 1080, 2560 × 1440, 3840 × 2160, and the requested size at 50, 75, 100, 125 and 150%. A plain Windows mode change takes them, as “Restore” does. No command adds one |

When the Station cannot, or does not know the request (0.13.5 and earlier), “Match the display” rebuilds it through `prepare`, as when the window moves to another screen. This takes a few seconds; the computer's own displays may light up for a moment.

### Measured

From the mouse released to the first frame, in an Ubuntu 24.04 VM (GNOME 46), encoding on the processor, on 29/12/2026:

| Case | Time |
|---|---|
| Live | 0.33 to 1.07 s; once 2.7 s, while two apps were opening |
| Display rebuilt (Station 0.13.5) | 1.2 and 1.3 s |

GNOME undoes its layout twice when a virtual display changes size: the scale is lost and the computer's display lights up, for less than half a second. The display agent puts it back at once, for 4 s. Admin's watch waits as long before believing that a game changed the resolution.

Mac, Windows, Sway, Hyprland and KDE: not measured yet.

To run it again: `apps/core/examples/fenetre.rs`, a session without a window against a real Station.

## The protocol

- `POST /api/stream/prepare` accepts `follow`: `{"max_width", "max_height", "scale"}`. The answer gains `resize`, and `sizes`, the `[width, height]` sizes the display takes without being rebuilt.

| `resize` | Meaning |
|---|---|
| `live` | any size, live |
| `on_request` | the display has to be rebuilt, except for `sizes`; assumed when the Station says nothing |
| `none` | nothing: no virtual display, several displays, computer on loan |

- `POST /api/stream/resize`: `{"device_id", "width", "height", "refresh", "game"}`, for the device in session only (`409` otherwise), at least half a second after the previous change (`429` otherwise). `game`: the person agreed during a game.
- Answer: `state`, and `applied`, the display's mode afterwards.

| `state` | Meaning |
|---|---|
| `changed` | done |
| `game` | a game is open, nothing changed |
| `rebuild` | this display does not change live: `prepare` |
| `failed` | refused, back to the previous mode |

An unknown state counts as `failed`. An app that does not send `follow` sees no difference.

## For an app

1. Open the session with `custom_resolution` (a single display) and the size of the picture area, in pixels, as `mode`.
2. Right after the start: `Session::follow` with the size of the device's screen and its pixels per point (1 or 2).
3. On every change: `window_size`. `window_dragging` if the system tells the start and end of the gesture. `window_full_screen` on the way in and out.
4. `Platform::on_follow`: `Offer` offers “Match the display” (discreet notice and Picture panel), `Question` asks, `Cleared` withdraws both, `Failed` shows the notice. Answered by `follow_answer`. Closing the notice of an offer is not an answer. `FollowNotice::text` gives the text.
5. “Match the window” picked during the session: `follow`, then `set_mode` at the size of the window. The person has just asked for it, the display is rebuilt at once.
6. Keep the last frame until the next one, without a connection screen.

Texts: `follow.*` in the core; `taille.*` and `windowSize.*` in the screen catalogs.
