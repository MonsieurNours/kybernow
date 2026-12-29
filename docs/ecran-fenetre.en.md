# The display follows the window

“Resolution › Match the window”: the KyberNow Link window changes size, and the computer's display takes that size. The session and the connection stay open. Computers only (Mac, Windows, Linux).

The rule lives in the core (`apps/core/src/follow.rs`), the same for every app.

## What the person sees

| Situation | What happens |
|---|---|
| The window is still moving | the picture stretches, nothing changes on the computer |
| The gesture is over | the last frame stays, then the sharp picture arrives at the new size |
| A game is open | “Match the display to this window?”; “Keep” holds for that size, a yes for that change only |
| Full screen | the computer keeps its size; on the way back, the window gives its own again |
| The computer refuses | the previous size comes back, and the app says so |
| Two refusals in a row | the display stops following for this session |

A guest, a friend borrowing the computer or a session with several displays never changes the size.

## The rule

- **End of the gesture**: 80 ms after the app says so. If the system does not say it, the window must have stayed still for 400 ms, or 1.2 s when the display has to be rebuilt.
- **No back and forth**: 0.8 s between two changes, 3 s when the display is rebuilt. A refused size is not asked again.
- **Rounding**: down, to an even number of whole points. The picture never exceeds the window.
- **Bounds**: from 640 × 480 to the largest size announced at the start, never beyond 7680 × 4320, nor 4096 pixels a side in H.264.
- **Scale**: the device's, at the start of the session. It does not change with the size, or text would jump to half or double.
- **Game**: the app asks the Station before stopping the picture. If the Station cannot tell (some Linux desktops), the Game profile or a title launched from the home screen counts as a game.
- **Resuming**: after a cut, the session asks for the last size it got.
- **Recording**: live, it goes on in a new file. If the display has to be rebuilt, the window waits for the recording to end; it would stop otherwise.

## What each Station can do

| Station | Live | How |
|---|---|---|
| Mac | yes | `CGVirtualDisplay` changes mode; the largest size is reserved at creation |
| Linux, GNOME | yes | the capture asks for the picture at the new size, Mutter follows |
| Linux, Sway and Hyprland | yes | the compositor changes the mode |
| Linux, KDE Plasma | no | KWin sets the size of a virtual display when it creates it |
| Windows | no | SudoVDA sets its modes at creation: 800 × 600, 1280 × 720, 1366 × 768, 1920 × 1080, 2560 × 1440, 3840 × 2160, and the requested size at 50, 75, 100, 125 and 150%. No command adds one |

When the Station cannot, or does not know the request (0.13.5 and earlier), the display is rebuilt by `prepare`, as when the window moves to another screen. This takes a few seconds; the computer's own displays may light up for a moment.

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

- `POST /api/stream/prepare` accepts `follow`: `{"max_width", "max_height", "scale"}`. The answer gains `resize`: the display can change live.
- `POST /api/stream/resize`: `{"device_id", "width", "height", "refresh", "game"}`, for the device in session only (`409` otherwise). `game`: the person agreed during a game.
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
4. `Platform::on_follow`: `Game` asks the question (answered by `follow_answer`), or withdraws it when the size is absent; `Failed` shows the notice.
5. Keep the last frame until the next one, without a connection screen.

Texts: `taille.*` and `windowSize.*` in the catalogs.
