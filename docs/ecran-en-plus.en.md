# A device as an extra display

English · [Français](ecran-en-plus.md)

> **Plan for feature 6, being written.** Nothing is in a published version yet. This document becomes the contract of the Station, the core and the apps as the steps land.

An iPad, a phone, a TV or another computer becomes one more display of your computer. Its own displays stay on. Finding devices and asking them is shared with sending a session: it is described here, and [envoyer.en.md](envoyer.en.md) builds on it.

## What the person goes through

| Moment | On the computer, or in the session | On the device |
|---|---|---|
| 1. Ask | “Add a display”: the devices where KyberNow Link is open, then “Left” or “Right” | the home screen |
| 2. Accept, the first time | “Request sent to iPad”, “Cancel” in the same place | “Living room PC wants to use this screen”: “Always accept”, “Accept once”, “Decline” |
| 3. The block opens | the display appears on the chosen side | placed on the right, the block starts from the device's left edge: the picture comes in through that edge |
| 4. Use it | the pointer moves from one display to the other; a window can be dragged | the picture alone; touch and pen act on this display |
| 5. Stop | “Remove” | “Right display of Living room PC” and “Stop” show at first, then with a gesture: moving the mouse; by touch, a swipe from the top edge (every touch goes to the computer) |
| 6. Back | the windows come back, each to its place | the block closes towards the same edge, then the home screen |

The device can also start: “Use this device as a display” on its home screen. It has the same rights as for opening a session: if nobody else is in a session, there is nothing to accept; **if another device is in a session, that device accepts**, with “Accept” or “Decline”, and the request says who is asking. A browser or an earlier app cannot answer: the request is then declined, never granted by default, and the device asking reads “{device} is in a session and cannot answer. Try again once the session is over.”

**The person at the computer always knows**: the Station's icon shows “iPad is a display of this computer”, with “Remove”, as long as the display is there.

**Computer locked**: no new extra display, the app says “Unlock the computer first”. If it locks meanwhile, the display stays, shows the system's lock screen and its input is cut; it comes back when unlocked. Under GNOME, the system closes every capture as it locks: the extra display goes away, and the device can ask for it again once unlocked.

### The opening, frame by frame

The block's calculation does not change ([mouvement.en.md](mouvement.en.md), “The block”): only the side it comes from is new. Display placed on the right; on the left, everything is mirrored.

| Time | Picture |
|---|---|
| 0 ms | the accepted request closes towards its button; the block slides to the left edge, the beam starts |
| 0 to 360 ms | the beam follows the steps of the connection |
| first frame | the block straddles the edge; its halves part, the picture is already sharp in the cut |
| + 690 ms | the picture fills the screen |
| end | the reverse: 640 ms, towards the same edge |

Reduced motion: a 220 ms fade, nothing moves.

## Finding a device, asking it

**The Station is the meeting point.** An open Link app introduces itself to each of its computers and waits for a request. No device opens a port or announces itself on the network, and the same exchange goes through the relay, in the apps' tunnel only: neither a page served by the relay nor the web client has access to it.

### Which device this is

A name and an identifier announced by the app prove nothing, and one account can serve several devices. **So each device proves its key with every call.**

- It is the key the app already has ([droits.en.md](droits.en.md), “With a KyberNow account”). Here it serves with every account, the computer's own ones included.
- The Station gives a challenge, valid for 10 minutes. The app signs: a context of this feature's own, the Station's fingerprint, the challenge, a number that goes up, the route and the content's hash. A call played again, or shown to another Station, is refused.
- A wait, a request, a consent and a token belong to the key **and** the account. Two devices on one account are two devices.
- The name shown is the one the Station knows. The device's code (“KQ7M-4XPA”) shows next to it **as long as no consent exists between the two**, and always when two names are identical or the account is shared. If the account is not the same, the person's name shows too: “iPad (Max, KQ7M-4XPA)”.
- Without a proven key, the device does not appear and asks for nothing.
- **The device in session** proves it too: `prepare` gives it `near_session`, which it sends back once with its key. A name, an identifier or the same account are not enough. The first proven key stays the session's until it ends, and `near_session` is no longer given afterwards. A session that has been asked to end counts until it really ends.

### Who appears

A computer can have several people's devices. Among the added devices where the app is open, each one only sees:

1. **its own**: those of the same account, a KyberNow one or the computer's. One of the computer's accounts can serve several people: each device's code shows with its name, and a device of such an account only appears once a consent is given;
2. **those it already has a consent with**.

**When nobody knows whose a device is, it is not shown**, nor counted. That is the case of a device added with a code: it has its own account, which nothing links to a person. It makes itself known in one gesture, then the consent keeps it in the list:

- on it, “Use this device as a display” or “Bring back here”;
- at the computer, the Station's icon, which shows every device that is ready.

The empty list says so: “Open KyberNow Link on the device to add, then touch ‘Use this device as a display’”.

A device that came by an invitation, a guest of a share and a friend borrowing the computer do not appear and ask for nothing. A device in a session cannot become a display.

### Consents

**The Station keeps the consents and checks them.** A consent holds for a pair of devices, one way, for one use:

| Use | Who gives it |
|---|---|
| `screen`: this device becomes a display | the device that becomes a display; and the device in session, when the request is not its own |
| `session`: the session moves to this device | the device in session, and the one receiving it |
| `live`: see the session's picture from the home screen | the device in session, separately from `session` |
| `window`: a window opens on this device | the device receiving it |

- “Always accept” records it, “Accept once” does not. Both devices see it and can remove it in their settings, and so can Admin.
- **On the device**, the app keeps for itself who it said yes to: this computer (its fingerprint) **and** this requester. It only serves not to ask again, and only if the Station keeps the consent too; the Station takes no account of it.
- Computer reinstalled, app reinstalled, account changed, device removed: the key or the fingerprint is no longer the same, the consent is erased, never carried over.
- One request at a time between two devices, 60 s to answer. After a refusal: 15 s, then 1 min, then 5 min before asking again. After a request that was cancelled or left unanswered: 5 s, then 15 s, 1 min and 5 min. A yes resets everything. “Stop asking” ends this device's requests until it is allowed again in the settings.
- **Between two different accounts, refusals, waits and “Stop asking” apply to every device of the account**, not only the one that asked.
- Each account keeps at most 16 devices present, 8 requests under way and 60 consents; beyond that its own oldest one goes, never someone else's. A “Stop asking” is never erased to make room.

### The token

Consent gives a random token, valid for 30 s and once only. It is tied to both devices (their keys), the computer, the request, the use, the side and, for a session being sent, the session running at that moment. It does not replace the device's account: both are needed. The Station reads the rights again at the exchange, then at each sign of life. For a KyberNow account these are **the last known rights**, those of the last token the device showed: 2 minutes old at most for the receiving device, which shows one at each sign of life (5 with an older relay). For the other devices of the request, those of their last call, with no time limit while the display lasts. Blocking or removing on the computer, however, cuts at once. No password travels.

### Everything stops in the same place

A single function cuts a device off: its requests, its tokens, its extra display, its live picture, its window and its handover. It is called when:

- a device is removed, blocked, or loses its right;
- an account is deleted, or KyberNow accounts are no longer accepted;
- access away from home is turned off, the relay changes, the Station is detached;
- a loan starts, or the consent is removed.

It removes the relay's authorisation, closes the session in Kyber and removes the virtual display. If Kyber does not answer, the display is removed anyway and the closing is tried again; the Kyber token is no longer renewed and dies within 2 minutes.

### The routes

| Route | Who | What |
|---|---|---|
| `POST /api/device/challenge` | the open app | a challenge to sign, shared with the direct connection |
| `POST /api/stream/near` | the open app | introduces itself (`device`, `screen`, `can`, `session`); the answer comes as soon as it differs from `tag`, 20 s at most. `list`: with the devices that are ready. `leaving`: the app goes away |
| `POST /api/stream/near/asks` | the one asking | `to`, `what`, `place` (`left`, `right`), `window`; without `to`, the device offers itself |
| `POST /api/stream/near/asks/{id}/accept`, `/refuse` | whoever must answer | its answer; `keep`: always, `never`: stop asking |
| `POST /api/stream/near/asks/{id}/stop` | the one asking, or the one receiving | cancel, remove, stop |
| `POST /api/stream/near/open`, `/beat` | the receiving device | trade the token for the picture, sign of life |
| `GET /api/stream/near/consents`, `DELETE …/{id}` | either device | see its consents (`use`, `given`, `never`, `other`), remove one |
| `GET /api/near/consents`, `DELETE …/{id}` | Admin | see every consent, remove one; `displays`: the setting below, `null` if the computer cannot |
| `PUT /api/near/settings` | Admin | `{"displays": false}`: “Devices as displays” turned off. Nothing offers it any more, neither the apps nor the icon; what was open closes; consents stay. On by default |

The answer of `near`:

| Field | Meaning |
|---|---|
| `tag` | to send back with the next call |
| `ask` | the request received: `id`, `what`, `place`, `from` (`id`, `name`, and `code` and `person` when the name is not enough; `null`: the person at the computer), `adds` (another device wants to become a display during my session), `known` (the Station already keeps this consent), `expires_in` |
| `asked` | its own requests: `state` (`waiting`, `accepted`, `open`, `ended`), `end`, and `ticket` for the receiving device |
| `receiving` | the requests whose picture it receives |
| `watched` | for the device in session: who is watching live, or getting ready to take over |
| `leaving` | requests received that are about to end: a session is starting, the device says so and closes |
| `extra` | the extra display in place: `display` (its number at Kyber), `place` |
| `devices` | with `list`: `id`, `name`, `code`, `kind`, `can`, `busy` |

- `what`: `screen` (become a display), `session` (receive the session), `bring` (hand the session to the one asking), `live` (watch it from the home screen), `window` (one window).
- `end`: `refused`, `expired`, `cancelled`, `gone`, `left`, `failed`, `stopped`, `session` (a session started).
- Sign of life (`/beat`): `token`, `expires`, `end`; `wait`: suspended, ask again.
- Refusals: `{"error", "code"}`, with `not_there`, `unable`, `busy`, `too_soon`, `never`, `cannot_answer`, `unknown`, `no_session`, `lent`, `locked` (the computer is locked), `at_a_distance`; and the key's own, `challenge` and `bad_proof` ([droits.en.md](droits.en.md)).
- An unknown word, either way, is left aside.

The person at the computer has the same gestures in the Station's icon. Whoever holds the keyboard from afar does not use it in their place: during a session, asking through the icon follows the “at the computer” rule of the other settings ([droits.en.md](droits.en.md)); “Remove” is always possible. The routes: `POST /api/local/near`, `POST /api/local/near/asks`, `DELETE /api/local/near/asks/{id}`. `GET /api/stream/info` announces `near` (`{"can": ["screen"], "during": ["screen"]}`): what this Station can do, and what also works during a session open on it (`during`, without `screen` on Windows and Linux). “Add a display” only shows in a session when `during` says so. Absent or `null`, the app shows nothing.

## Picture and input

- The device gets a virtual display at its own size and refresh rate, and only that one: the Kyber token carries this display and a name of this request's own (`kn-near-…`), without clipboard or gamepads.
- **Touch, pen and mouse do not leave this display.** A guest's role is not enough: it bounds positions, not relative moves, nor a click made where the pointer happens to be. A `kynput` patch refuses them: a button only goes through if the last position came from this device, on its display. Positions are checked.
- **The keyboard only goes through when the active window is on this display.** `kynput` reads the active window again twenty times a second, and releases whatever was held if that changes; system shortcuts do not go through. On a system where the active window's place cannot be known, such as Linux under Wayland: keyboard off.
- **Locked computer**: no command from the extra display goes through. On Windows, `kynput` reads the state of the session and the active desktop; an administrator request counts as locked, even when Windows leaves it on the ordinary desktop. The state is read again before each press (key, text, button, wheel, pen contact), repeats included: 0.1 to 0.2 ms in the median in a virtual machine. On Linux, `kynput` asks logind once a second, and closes everything if it gets no answer. GNOME and KDE say so; **Sway and Hyprland do not always**: there, what the device sends goes to the lock screen, never to a window.
- Latency and sharpness: a picture of its own, at the device's resolution, without going through another session's.
- Sound stays where it is: Kyber refuses it to an extra display, whatever the app asks.
- One extra display at a time to begin with, four virtual displays in all with the session's.

## What each system allows

| Station | The display | Windows at the end |
|---|---|---|
| Mac | yes: `CGVirtualDisplay`, the Mac's displays are kept | put back in place, through the accessibility permission the Station already has |
| Windows | yes, **outside a session**: SudoVDA. It is then its first display, and the two known defects of later displays do not affect it | put back in place |
| Linux, GNOME and KDE | yes, **outside a session**: the display agent keeps the others, which slide together when it is on the left | they come back to the remaining displays; **the desktop picks the place**, a program may not do so under Wayland |
| Linux, Sway and Hyprland | yes, **outside a session** | by workspace, chosen by the compositor |

**On Windows and Linux, the extra display is for use at the computer.** During a session, “Add a display” only shows with a Mac Station. A session that starts takes the displays: the extra display gives notice, then leaves, and the windows come back.

Tried under GNOME (29/12/2026, virtual machine, with no picture sent to a device): the display takes its place on the right, then on the left, the computer's own stays on, and its place comes back afterwards. GNOME closes the capture of the other displays at every change: the agent takes it up again, and it gives pictures during the extra display. During these trials (several displays added and removed per minute), GNOME Shell 46 crashed once, in its own drawing code: to be watched. To check before announcing it: the same under KDE, and a SudoVDA display next to real ones. A system that cannot do it does not announce the feature.

Then tried end to end (01/01/2027, same virtual machine, a test client on the local network, encoding on the processor): display in place in 90 to 270 ms, first picture 0.3 to 0.6 s after the request, about 55 pictures per second when the content moves, none lost. A click and a move land where they should, on the left and on the right, edges included. A session that opens, an app cut off, Admin killed or stopped: the display goes away and the previous layout comes back (23 s at most for an app cut off). When a display arrives, GNOME may take up the layout of an earlier session, the computer's displays off: the agent remembers the one before and puts it back, rotation included. KWin 5.27, tried without a desktop, does tell logind that it locks.

On Windows 11 (01/01/2027, ARM virtual machine, Kyber alone, started as the Station does): SudoVDA only exists for x64, so the device was held in the machine's own display. Clicks, wheel, text, keys and pen land where they should; nothing past the edge, nor before pointing; Windows key and Alt + Tab without effect. Administrator request, with then without the secure desktop, and locked computer: nothing goes through; after the request, everything comes back. An ordinary host session keeps all its commands. To check on an x64 PC: the SudoVDA display itself, the windows coming back, and the keyboard when the window in use is on another display.

### No window moves

When a display arrives or leaves, the system sometimes shifts windows that were not on it: one that stuck out is brought back, another changes by a few points. A trial on a real Mac showed it. **Adding or removing a display must not move any window**; the Station sees to it on Mac and on Windows, in the same way:

1. **just before** creating the display, it notes the place of every window;
2. **just after**, it follows the windows for 1.5 s, long enough for the system to finish, then puts back those it changed, including any it may have placed on the new display;
3. **on removal**, the extra display's windows come back first, each to its last place; then the same notes and the same return for the others.

**What the person moved stays where they put it**: a window that changes while a mouse button or a shortcut key is held is not put back. When in doubt, the Station touches nothing.

**What remains impossible:**

| Case | What happens |
|---|---|
| Full-screen window | left to the system: it has its own space |
| Window in another space or virtual desktop | the Station cannot see it or cannot move it; the system decides |
| App that refuses to be moved, or imposes its size | one try, then it stays where it is |
| Window that stuck out of the screen | put back if the system accepts it; otherwise it stays brought in |
| Windows: app started as administrator | moved only if the Station has the right to |
| Windows: maximised or snapped window | given back that state on the same screen, not to the point |
| The Station stops abruptly | the display goes with it and the system tidies up alone |
| Linux, under Wayland | no program can place other programs' windows: the desktop decides |

## With everything else

| With | What happens |
|---|---|
| Session of the device that asked for it | Mac Station: it goes on; in full screen, pushing the pointer against the edge moves it across |
| A session starts on another device | the extra display is removed first: the newcomer has not accepted it. “Another device” is judged by the key, not the account. When a session opens under the same account with no proven key, the virtual display stays in place, **suspended** (no picture, no input, refused by Kyber and the relay), and the session's app has 5 s to prove its key. The key of one of the request's devices gives it back, and the app resumes by itself; another key, or silence, removes it. The device says so, “A session is starting: this display is leaving.”, then closes; with no reply within 1.5 s, the Station removes it anyway |
| End of that session | the extra display stops with it if it was asked from it |
| Session with several displays | possible while a virtual display is free |
| Share | guests keep the shared display, never the extra one |
| Loan | the extra display is removed first; none during the loan |
| Recording | the main display only, as today |
| HDR | not to begin with |
| PyroWave | not to begin with: the picture follows the rules of a loan |
| Away from home | through the relay, with the same exchange; never over the direct connection, even when a session uses it alongside |
| App or Station 0.13.5 | the feature is not shown |

## Screens missing from the mockups

1. No device ready: “Open KyberNow Link on the device to add”.
2. The device declined, did not answer, or is gone.
3. The opening through an edge, left and right.
4. The link lost on the extra display: the frozen picture parts, then comes back or leaves.
5. “Add a display” in the Station's icon, for whoever is at the computer.
6. “Accepted devices” in the app settings.
7. The request received during a session: who wants to add a display.
8. The notice in the Station's icon, with “Remove”; the computer locked.

## Steps

1. This plan.
2. Discovery and request: proven key, consents, cut-off, Station and core, tests.
3. Extra display: the `kynput` patch, Mac to iPad, then Windows and Linux.
4. [Send](envoyer.en.md) the whole session, both ways.
5. Send a single window.

## What the tests check

- Every route, by every role (trusted, added, as before, invitation, guest, borrower, access removed) and by every way in (network, apps' tunnel, page served by the relay, web client).
- The key: missing, someone else's, call played again, challenge expired, another Station; two devices with the same name, the same identifier or the same account.
- The consent: other way, other use, removed by either side, erased after the app or the computer is reinstalled.
- The token: another device of the same account, another request, another use, played again, expired, right removed between consent and exchange.
- The cut-off, one test per case: device removed, blocked, right lost; account deleted; KyberNow accounts turned off; access away from home turned off, relay changed, Station detached; loan starting; consent removed. Each during a request, a token not yet used, an extra display, a live picture, a window and a handover, with a silent Kyber too.
- The icon during a session held from afar; a browser's or an earlier app's session; a shared account.
- The list: another person's device, or one nobody knows about, is not in it.
- The computer locked before, and meanwhile.
- The windows, in simulation and on test windows: shifted, grown by a few points, sticking out of the screen, placed on the new display, closed, moved by the person at the same moment.
- A display asked for during someone else's session; a click, a move and a key that would leave the extra display.
