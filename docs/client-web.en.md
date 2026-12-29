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

## What the page guarantees

- **Upcoming steps are visible**: preparation, connection, first frame, also announced to screen readers.
- **A failure says what to do**: try again, switch to H.264, open Admin, go back home.
- **A 0.13.5 Station works**: no route changes.
- **The page only loads its own files**, and the picture from the computer that serves it: the security policy (`server/admin/src/assets.rs`) only opens the engine's WebAssembly, its `worker` and the ports of that same address.
- **It opens fast**: only one language is read, and the session is read separately once the entry is on screen.
- French and English, light and dark following the system, keyboard, 320 points wide, reduced motion.

## Compare with the mockups

`cd tests/maquettes && node banc.mjs essaie client-web`. The showcase (`server/web/src/link/vitrine.ts`) feeds fake answers to the real pages; it is never shipped.
