# The web client in 0.90

English · [Français](client-web.md)

Open the computer from a browser, with nothing to install (`/link/`). Same design as the apps: the `web.*` mockups in `docs/refonte-0.90`, shared rules in [link-ui.en.md](link-ui.en.md). How it works in detail: [server/README.en.md](../server/README.en.md), “KyberNow Link web client”.

## A single room

The block and the computer's picture stay from one page to the next (`Room.svelte`, `dive.svelte.ts`): password, home, “Join”, “Borrow”, connection steps. On the first frame, the block opens and the session takes its place; at the end, it closes on its last frame. The graphics card is left to the video: the block is drawn from images ([plongee.en.md](plongee.en.md), fallback).

## Where each setting went

| Before | Now |
|---|---|
| Home: profile, requested display, “Connect”, “Join with a code”, Admin | Home |
| Home: what this browser can read | “What this browser can do”, below home and in the settings |
| Settings: video format, mouse or touch, full screen, sound, clipboard, language, log, sign out | Settings |
| Settings: virtual display, bitrate, automatic keyboard, session menu, “Ctrl acts as ⌘”, microphone, transport, picture path, statistics, Station, phone tips | Settings, “All settings” |

No browser key changes (`kybernow.ecran.prefs`, `kybernow.lang`…): settings already made are kept.

## During the session

The controls are the ones every page shares ([apps/cristal](../apps/cristal/README.md), `session/`): the bar at the top or the floating button, and by touch a handle on the right edge that pulls out a drawer. Rules and texts: [link-ui.en.md](link-ui.en.md), “Version 0.90”, “The session”.

| Before | Now |
|---|---|
| Latency, curve, format; “Statistics” | The state (“Smooth”), then “Statistics”; the format under “Picture” |
| Profile | “Picture and quality”, with the bitrate and the format, until now only in the home settings |
| Sound, microphone | “Sound, microphone and camera”; the microphone is also one click away in the bar |
| Mouse, “Keys”, clipboard, session menu, “Ctrl acts as ⌘” | “Controls” |
| “Share”, “Lend the computer…”, “Record” | “Share”, three tabs; the recording time stays in the bar |
| Request to join or borrow, floating card | A notice, with “Accept” and “Decline” |
| “PyroWave” banner, notices, “Connection lost” | A notice; a question in the middle while the link is down |
| “Are you still there?” | The same question, in the middle, with its countdown |
| Touchpad or direct touch, gestures, keyboard | “Controls” in the drawer; the keyboard on the handle |
| “Give back the computer”, “Disconnect” | At the end of the bar; it asks only if leaving stops a recording or a share |
| “More” menu | Gone: the bar tightens and keeps all its controls |

- **Changing a picture setting** keeps the last frame, dimmed, until the next one; choices made close together only restart once. The bitrate changes without a restart when the engine can do it.
- **What the browser can't do isn't shown**: camera, HDR, displays, other computers, consoles, on-screen controller, received bitrate. Its “Picture” panel therefore has no colours, resolution or adaptive bitrate.
- **New on the keyboard**: `B` opens the bar, `/` the list of shortcuts (after Ctrl + Alt + Shift). Opened from the keyboard, the bar takes the focus: Tab, arrows and Esc stay with the page.
- **The controller drives the bar**: L1 + R1 + Start + Select, held for 250 ms, open and close it; D-pad or left stick to move, A to select, B to go up a level. Meanwhile, and until its buttons are released, the game sees a controller at rest.
- **A question in the middle takes the keyboard, the mouse and the controller**: nothing goes to the computer while it waits. “The connection dropped” offers “Try again” (a guest or a friend comes back with their code instead).
- **Interface sounds** ([sons.en.md](sons.en.md)): Crossing, Return, Knock knock, Key, Clapperboard and Snag, on by default, silent before the first click. “Interface sounds” is in “All settings”, under “General”, and applies to this browser, Admin included.
- **The pen is a mouse**: no pressure or tilt in the browser (see [stylet.md](stylet.md)).
- **No extra work while the picture runs**: with the bar closed nothing is redrawn; figures only reach the screen when the bar is open or the figures are pinned.

## What the page guarantees

- **Upcoming steps are visible**: preparation, connection, first frame, also announced to screen readers.
- **A failure says what to do**: try again, switch to H.264, open Admin, go back home.
- **A 0.13.5 Station works**: no route changes.
- **The page only loads its own files**, and the picture from the computer that serves it: the security policy (`server/admin/src/assets.rs`) only opens the engine's WebAssembly, its `worker` and the ports of that same address.
- **Opened from the relay, it keeps nothing** ([ouvrir-dans-le-navigateur.en.md](ouvrir-dans-le-navigateur.en.md)): everything the page reads or writes in the browser goes through `lib/kept.ts`, in memory only in this mode. A test refuses any other access.
- **It opens fast**: only one language is read, and the session is read separately once the entry is on screen.
- French and English, light and dark following the system, keyboard, 320 points wide, reduced motion.

## Compare with the mockups

`cd tests/maquettes && node banc.mjs essaie client-web`. The showcase (`server/web/src/link/vitrine.ts`) feeds fake answers to the real pages; it is never shipped.
