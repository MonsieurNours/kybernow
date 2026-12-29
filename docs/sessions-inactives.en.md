# Inactive sessions

English · [Français](sessions-inactives.md)

A forgotten session doesn't keep the computer busy: after 15, 30 or 60 minutes of doing nothing, it closes by itself. Two minutes before, the app asks “Are you still there?”. The setting starts on **Never**.

## What you see

- **The setting** “Inactive sessions” (Never, 15, 30, 60 min), in Admin (Security) and for a trusted device ([droits.en.md](droits.en.md), `PUT /api/computer/idle`). It applies right away, including to the session in progress.
- **The notice**, in the middle of the picture, two minutes before the end: “Are you still there?”, the time left, “Stay”. **Any real action clears it**, in the session or in its bar: “Stay” is there for anyone wondering what to do.
- **The end** says why: “Session closed after 30 minutes without activity.”, with “Come back”. Never the text of a failure, nor of a host cutting the session.

| Who does nothing | What happens |
|---|---|
| The device in session | its session closes; the computer's windows stay open, and it can go to sleep |
| A guest, or someone watching | they leave on their own; the share and the host's session go on |
| The device in session, with guests | its guests leave first, each on their own; its notice comes next |
| The friend the computer is lent to | the computer is given back; no “Come back”, they ask for it again |

**A recording in progress holds back the end** of the host's session: the notice says so, with no countdown. Once the video is done, the two minutes start. A guest leaves all the same: the video goes on without them.

**A film playing isn't activity**: the person watching isn't cut off for all that, they see the notice and move the mouse.

## When the session isn't on screen

That's the forgotten session itself: a tab behind others, a minimised app, a computer open behind another one. **Its countdown moves too**, but the person is warned another way:

| Where the session is | How they're warned |
|---|---|
| A browser tab in the background | the tab's title: “Living room PC: are you still there?”; and a browser notification if it already has permission. The page never asks for it just for this |
| App hidden or in the background | a system notification, or a mark on the app |
| Behind another session of the app | the same notice, with “Stay”, on top of the session the person is looking at; its title names the computer |

The notice is on the picture too, for anyone coming back before the end. Coming back after the end, the page says why and offers “Come back”.

**A session on screen is never closed without the notice being shown on it.** On screen with no picture (it's reconnecting), the notice couldn't be seen: the countdown waits. As soon as a session is shown or hidden, the app warns again, where the person is.

## What counts

A real action, even a brief one, always counts: a key, a click, a touch, the pen, text, the wheel, the mouse, a controller's button, stick or trigger. Whether the computer receives it doesn't matter: a guest with no right to play is there too.

These don't count:

- a held key repeating (pressing and releasing it do);
- a resting mouse trembling: the pointer must move 6 points away in under a second, and go somewhere. Small random steps end up moving away too: a gesture must go five times further than they do. **With the notice shown, 6 points are enough**: a fast mouse barely nudged clears it. In exchange, a mouse that keeps moving on its own clears it too: its forgotten session stays open, and no one is cut off by mistake;
- a drifting pointer, in one go or in jerks: 5 seconds straight on, or five bursts in a row in the same direction, and the movement is taken back out. At the first change of course, it counts again;
- a resting controller, even with a worn stick: a stick or trigger must move by a quarter of its travel, at once or gently, within 6 seconds.

When in doubt, it's an action: better a session that lasts than a person cut off.

The app only tells the Station **a duration**: how long nothing has moved. Not what, nor where, nor which key. The logs, on either side, only mention **the notice and the end**; never the activity, its time or its length. On the input path it costs one clock read and a few comparisons, about a tenth of a microsecond per mouse movement. No extra packet: the duration goes with the heartbeat, every 5 seconds.

## Nobody is cut off by surprise

The Station decides, and only on a heartbeat that has just told it the person still hasn't done anything.

- **The countdown only moves if the app says the person has been warned**: the notice shown, or, with the session not on screen, told another way (above). An app that doesn't say so keeps its session.
- **An earlier app** (0.13.5 and older) says nothing about activity: its session is never closed. Neither are its guests of the same version, and the host then waits for them to leave.
- **A cut, sleep, a Station restarting**: past 20 seconds without news, the notice comes back with its full two minutes. The connection coming back isn't an action. While a picture is reconnecting, the notice couldn't be seen: the countdown waits.
- **The computer's or device's time** isn't used: only durations, on clocks that never go back.
- **A long loading time**: nothing counts before the first picture. After that, waiting for a game without touching anything is an absence like any other, with the same notice.
- **Setting shortened mid-session**: two minutes of notice, even if the new duration has already passed. Lengthened or “Never”: the notice goes away.
- **Another device takes over** during the notice: that's the end being told.
- **“Stay awake during a session”** changes nothing here: the computer stays awake as long as the session lasts, notice included.

Everyone only answers for themselves: a device can neither keep someone else's loan nor close their session.

## Exchange with Admin

In the three heartbeats (`POST /api/stream/heartbeat`, `/api/share/beat`, `/api/lend/beat`), one more field, `idle`:

| Direction | `idle` | |
|---|---|---|
| App → Station | `{"ms": 1680000, "shown": 7}` | since the last action; `shown`: the notice the person has been warned about, or missing. Without this field, or unreadable: never closed |
| Station → app | missing or `null` | nothing to show; a displayed notice goes away |
| | `{"id": 7, "minutes": 30, "ends_in": 115}` | the notice, and the seconds left |
| | `{"id": 8, "minutes": 30, "held": true}` | the notice with no countdown: a video is being recorded |
| | `{"minutes": 30, "ended": true}` | closed; with `"end": true` (host) or `"end": "idle"` (guest, borrower) |

The end is repeated as long as the app asks: a lost answer doesn't leave it without a reason. Unknown fields and values are ignored on both sides, and an answer the app can't read closes nothing. `"end": "idle"` never goes to an earlier app.

Admin's feed says so: “Session of {device} closed after 30 min without activity”, “{name} left the share after…”, “Computer given back: {name} was no longer active”.

## Where it's written

- **Station** (Windows, Mac, Linux): `server/admin/src/idle.rs` decides; `api.rs`, `share_api.rs` and `lend_api.rs` call it on every heartbeat. Nothing in Kyber, no patch.
- **Core**: `src/input/presence.rs` (what counts), `src/idle.rs` (exchange and texts), `src/session.rs`. An app returns `true` from `Platform::warns_idle`, shows `on_idle` (`visible`: the session is on screen; otherwise, warn another way with the `away` title), confirms each time through `Session::idle_warned`, tells `on_idle_end`, and calls `Session::stay` for “Stay” and for what the input chain doesn't see: its bar and menus, and everything done by someone watching without playing.
- **Bridges**: Apple `on_idle`, `on_idle_end`, `kn_session_idle_warned`, `kn_session_stay` (Swift `onIdle`, `onIdleEnd`, `idleWarned`, `stay()`); Android `warns_idle`, `onIdle`, `onIdleEnd`, `Native.sessionIdleWarned`, `Native.sessionStay`.
- **Web client**: `presence.ts` (same rules), `idle.svelte.ts`, `IdleNotice.svelte`. The duration is kept by the heartbeat Worker, which a hidden tab doesn't slow down.

- **Windows app**: `ui/desk.rs` (`ask_idle`), `session/desk.svelte.ts` (`idling`). The question sits on the session being watched, keyboard and controllers left to the computer; behind another app, a notification and the flashing taskbar button.

**Where the apps stand**: the web client and the Mac, Windows and Linux apps show the notice. The others have everything they need and will show it with their new session screen; until then they say nothing and their session is never closed.

Tests: simulated clocks in `idle.rs` (Station), `idle_tests.rs` (through the real routes), `presence.rs` and `session.rs` (core), `presence.test.ts` and `idle.test.ts` (web client). To do on real devices: [ROADMAP.en.md](../ROADMAP.en.md).
