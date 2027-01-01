# Games and apps on the home screen

English · [Français](titres.md)

Under each computer, KyberNow Link shows its games and apps. One click opens the session and starts the title. Feature 3 of 0.90 ([FONCTIONS.md](refonte-0.90/FONCTIONS.md), settings: [REGLAGES.md](refonte-0.90/REGLAGES.md), "Applications").

This document is the shared contract of Admin, the Rust core and the Link apps. Code: `server/admin/src/titles/` (libraries, pictures, rights, launching), on top of the catalogue in `launch.rs` and `linux_apps.rs`; `apps/core/src/titles.rs`.

## What the user sees

- Under the chosen computer: the title to continue, then the favourites, then the last ones opened. "See all" gives the whole list, with a search and a filter by source.
- One click opens the session and starts the title. **It comes before the "At session start" app** ([link-ui.en.md](link-ui.en.md)), even with the Desktop profile.
- Computer off: the list kept by the device stays there. A chosen title opens once the computer answers, within two minutes; “Stop waiting” forgets it.
- Station older than this version, titles turned off, or no title allowed: the row doesn't appear.

## Where titles come from

| Source | `source` | Windows | Mac | Linux |
|---|---|---|---|---|
| Steam | `steam` | yes | yes | yes (package, Flatpak) |
| Epic Games | `epic` | yes, old and new launcher | yes, old launcher | through Heroic; the new launcher, in preview, has no address there yet to open a game |
| GOG | `gog` | yes, with or without Galaxy | games installed in Applications | through Heroic: no Galaxy for Linux |
| Ubisoft Connect | `ubisoft` | yes | no: Ubisoft has no launcher for Mac | no: no launcher for Linux |
| Apps and launchers | `app` | Start menu | Applications folders | `.desktop` files |

- Games come from the files each launcher keeps on the computer. **No request goes to any service**, neither for the list nor for the pictures.
- A game comes before its menu shortcut: a name appears only once.
- 1000 titles at most. Beyond that, favourites and launchers stay first, then 200 apps, then the most recently played games; the settings say how many titles are left out. Steam's tools, uninstallers, manuals and Windows administration tools are not shown by default.
- **Careful reading.** These files belong to other programs: sizes, counts and depth are bounded, a damaged file is ignored, a path must be absolute and on one of the computer's disks.
- **When.** The list is kept. It is read again with the user's account when a device asks for it and a games or apps folder has changed, at most every two minutes. **Never during a session or a loan**: nothing runs while you play, and a reading in progress stops when a session opens, then starts again after it. It comes after everything else on the computer.
- **The Mac's drives.** A network drive is never read. An external drive is read only after "Reload the list" in Admin: macOS then asks the person for access, and they know why.

### Pictures

A portrait cover already on the computer (the one chosen in Steam, then the caches of Steam, GOG Galaxy, Ubisoft Connect and Heroic), otherwise the program's icon, otherwise a cover the app draws with the name. Each picture is decoded, reduced (400 × 600 for a cover, 256 × 256 for an icon) and written again by the Station: the original is never served. Its name comes from its content; a changed picture has another name.

## Who sees what

| Who | Sees | Starts |
|---|---|---|
| Trusted device, Admin | the home screen's titles, everyone's last plays | yes |
| Added device, or "as before" | the home screen's titles, its own last plays | yes |
| Device added by an invitation, guest of a share, account that may only "Watch" | per "Titles that guests see": **None** (default), Your favourites, Those on the home screen | no |
| The friend of a loan | the apps allowed under Lending, and nothing else | those |

- **A guest sees, but doesn't open**: `can_launch` is false in their list, and the Station refuses the request anyway. The app offers them no button, no favourite and no sentence promising to open a title; it says "{name} shows you their games and apps."
- **A lent computer keeps its row**, inactive: opening a title would take it back from the person ([link-ui.en.md](link-ui.en.md)).
- **The app chosen by a borrower** opens once, when they arrive. If it does not start, or is no longer allowed, the loan's heartbeat carries `title`: `{"state":"failed"}` ([pret.en.md](pret.en.md)), said as for a title.
- **What is hidden from the home screen is hidden from everyone**, and can't be started from Link either. A hidden game stays hidden under its shortcut, under the same name in another launcher, or when its drive is unplugged. Only a trusted device's settings and Admin show it.
- A hidden, refused or unknown identifier gives the same answer.
- The list and the pictures never go through a page served by the relay, only through the apps' encrypted tunnel ([relais.en.md](relais.en.md)).
- No title is written in a log, nor in Admin's feed.
- "Your favourites" and "hidden" are settings of the computer: a trusted device changes them for everyone. Another device keeps its own favourites on itself.

## Launching

The app sends **the title's identifier**, never a path or an address. The Station looks it up among what this device may see, then reads the launcher's library again with the user's account before starting it.

`POST /api/stream/prepare` takes `title` (optional), at the start of the session. When the session resumes after a drop, the app sends `title_opened: true` instead: neither the title nor the start app opens again. The answer, then each heartbeat, carry:

```json
"title": { "id": "steam-570", "state": "launcher", "launcher": "Steam" }
```

| `state` | Meaning |
|---|---|
| `locked` | the computer's session is locked: the title opens once it is unlocked, within 2 min |
| `starting` | asked for |
| `launcher` | its launcher was closed and opens first |
| `updating` | an update is waiting: the launcher installs it before opening the title |
| `open` | open |
| `front` | already open, brought to the front (on Linux, only reported: Wayland doesn't allow it). On Windows and Mac, a program of the game's folder without a window is not the game yet: the title is asked for anyway, and that program is recognised if it opens a window |
| `late` | still locked after 2 min: given up |
| `silent` | asked for, but not seen after 3 min |
| `gone` | no longer installed |
| `failed` | the system refused |
| `unknown` | not a title for this device |

**Session already open.** `POST /api/titles/{id}/open` `{"device_id"}` opens a title in this device's session, with the same rights and the same `title` answer; what follows comes with the heartbeat. `409`: this device has no session. The session's start app stays open; it closes at the end, if that is its setting.

The same title chosen twice starts only once: still on its way, the answer says where it stands; already open, it comes back to the front. A game whose launcher doesn't say its folder can't be seen: after 3 min, choosing it again asks for it again.

The session opens in every case. A title started from the home screen is never closed at the end of the session (an unsaved game would be lost), unless it is also this device's start app, with "Close the app at the end".

The **length of the last play** runs from the moment the game is open to the moment it closes, or to the end of the session. An app only has its date.

## Routes

| Route | What |
|---|---|
| `GET /api/titles` | the list for this device; `ETag`, and `304` with `If-None-Match` |
| `GET /api/titles/image/{name}` | a picture of that list |
| `POST /api/titles/{id}/open` | open this title in this device's session, already open |
| `POST /api/share/titles` | `{"guest", "image"?}`, the guest's secret in a header |
| `POST /api/lend/titles` | `{"login", "password"}` or an account token: the allowed apps, 128-pixel icon included (`data`). The `id` of one of them, in `title` of `/api/lend/borrow`, opens it when the friend arrives |
| `GET`, `PUT /api/computer/titles` | settings: `show`, `guests` (`none`, `favourites`, `home`), and every title; `cut`, those left out (also in `GET /api/titles`, zero for a guest); `left_out`, on Mac, the libraries of an external drive not read yet |
| `PUT /api/computer/titles/{id}` | `favourite`, `shown` |

`resume`: the title to continue, first in the list. `info` carries `titles: {"show", "version"}`: missing from an older Station, `null` for whoever sees nothing. The app asks for the list again when `version` changes.

```json
{ "version": "9f2c…", "show": true, "reading": false, "can_launch": true, "can_change": true, "resume": "steam-570",
  "titles": [ { "id": "steam-570", "name": "…", "kind": "game", "source": "steam",
                "image": "3b1f….jpg", "favourite": true, "opened": { "at": 1766900000, "seconds": 4800 } } ] }
```

## Between versions

| | Older Station | Station with titles |
|---|---|---|
| **Older app** | nothing changes | it doesn't send `title`: "At session start" applies |
| **New app** | no `titles` in `info`: no row | everything |

Unknown source, state or value: the app shows an app without a source, says nothing about an unknown state, and the Station takes "None" for a `guests` value it doesn't know.

## In the core

`titles.rs`. An app written in Rust:

1. `Store::new(private folder)` at launch, then `keep_only` with its computers;
2. `Store::sync` after each `info`, off the interface thread: the list if its version changed, then the missing pictures. A Station that no longer shows titles to this device has the list and pictures erased; its favourites (identifiers) stay until the computer is removed. `keep_going`: `titles::free`, false during a session; `titles::pause` for the rest (a game on a console);
3. `shelf(Store::load)` for the row, `Titles::search` and `sources` for "See all", `opened_text` ("Yesterday, 1 h 20 min"), `drawn` for a cover without a picture;
4. `SessionParams::title` to open a title; `Platform::on_title` says what becomes of it, `Progress::text` words it; `Session::open_title` if the session is already open;
5. `Store::set_favourite`: on the computer from a trusted device, on itself otherwise;
6. `Store::forget` when the computer is removed. 40 MiB of pictures at most per computer.

Swift (`Titles`, `HomeTitles`, `ConsoleClient.syncTitles`) and Kotlin (`Titles`, `HomeTitles`, `ConsoleClient.syncTitles`) go through a single JSON call, `titles::call_json`, whose table is in the code.
