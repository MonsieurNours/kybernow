# Continue a session on another device

English · [Français](envoyer.md)

> **Contract for feature 7, written before the code, reviewed against the code and for security.** Nothing is in a published version yet. The Station, the core and the apps follow this document; whatever changes while coding changes here in the same commit. Discovery, device keys, requests, agreements and the ticket are those of the [extra display](ecran-en-plus.en.md).

“Continue on…” moves your session to another device. “Bring back here” does the reverse. Nothing closes and nothing pauses on the computer.

Two parts, in this order: **a.** the session, both ways; **b.** “Bring back here” with the live picture. Sending a single window is not part of it (the author's choice, 2027-01-01). A part that isn't there shows nowhere: the Station doesn't announce it.

**Words**: *the old one* is the device the session leaves, *the new one* is where it goes.

## What the person sees

### Continue on…

| Moment | The old one | The new one |
|---|---|---|
| 1 | “Continue on…”, then iPad | the home screen |
| 2, the first time | “Request sent to iPad”; the session goes on | “Continue the session here?” |
| 3 | still the picture and the sound; “iPad is taking over”, “Cancel” | the block lights up, the picture gets ready |
| 4. The first picture is shown over there | the picture closes into the block, the sound fades in 20 ms | the picture opens, the sound arrives |
| 5 | “The session continues on iPad”, “Bring back here” | the resolution becomes the iPad's, with no connection screen |

### Bring back here

1. You open Link on the iPad while the session runs on the Mac. The computer's card says “In session on Mac”.
2. “Bring back here”: the first time, the Mac asks “Continue the session on iPad?”.
3. Once accepted, it is the same move, the other way round. With part b, the card already shows the live picture: one touch opens it full screen.

If the old one can't answer (a browser, a 0.13.5 app) or didn't accept, “Take back control” stays there, as today.

### The old device, frame by frame

| Time | Picture |
|---|---|
| 0 ms | first picture shown elsewhere; the sound fades |
| 0 to 640 ms | the picture closes into the block |
| 640 to 1,000 ms | the line goes out; the block keeps the last picture |
| then | “The session continues on iPad” and “Bring back here” |

Reduced motion: a 220 ms fade. A TV does the same; focus goes to “Bring back here”.

## Part a: the session

### What the Station announces

`near.can` of `GET /api/stream/info` carries `session`, and so does `near.during`. Absent: the command doesn't show. That is the case for an older Station, for the setting turned off, and for a Station where the move hasn't been proven yet.

`near.can` doesn't change during a session. What only prevents **this** session from moving is said in the answer to the request (`409`, with the text to show).

The news of `POST /api/stream/near` also carries, for a device allowed to see the old one (see “Who shows up” in the [extra display](ecran-en-plus.en.md)):

```json
"session": { "id": "<the old one>", "name": "Mac", "code": null, "kind": "laptop", "gives": true, "live": false, "sees": true }
```

`gives`: the agreement to bring it back already exists. `live`: so does the one to watch (part b). `sees`: it can be asked. The device in session doesn't see itself. **An added device that may not see it** gets `"session": { "can_ask": true }`, with no name or identifier: “Bring back here” is how two devices added by code get to know each other. Without this field, the card keeps what it shows today.

### The request

The extra display's: `what` is `session` (the old one sends, the new one accepts) or `bring` (the new one asks, the old one accepts). `bring` without `to` targets the device in session, whichever it is. The agreement kept is `receive` or `give`, for that pair, in that direction.

| State | What happens | At most |
|---|---|---|
| `waiting` | the question is shown | 60 s |
| `accepted` | the ticket waits for the new one | 30 s |
| `open` | the new one watches; the session still belongs to the old one | **10 s from opening** |
| `passed` | the session belongs to the new one; its spectator stays until its host connection has a picture | 3 s |
| `ended`, `end: "done"` | the move is over | |
| `ended`, any other `end` | nothing changed: the session still belongs to the old one | |

- **Nothing extends the 10 seconds**, not even a heartbeat.
- **A move opened then abandoned, or cancelled on either side, counts as an unanswered request**: the wait before asking again grows, for that device and for its account. A “yes” doesn't clear it; a session that really moved does. Opened then stopped with `format` counts too; before opening, it doesn't.
- **“Bring back here” says nothing about the other device before it agrees**: in the request as its author sees it, `to` and `to_name` are empty and `stops` is missing. Once it has agreed, they name the device the session leaves. The app waits without a name, or with the one its home already shows (`News::session`).
- **A session moves to one device at a time.** The ticket is only good for the session running when the request was made.
- **The format comes before opening**: once accepted, the request carries, next to its ticket, `"image": { "codec": "hevc", "yuv444": false, "hdr": false }`, with PyroWave's header when needed. The app opens nothing it couldn't read: it stops the request and offers “Take back control” (`near.take_format`).
- **The question says what will stop** (`stops`: `share`, `recording`), before the person answers.
- **Stopping says why**: `stop` accepts `"why": "format"`. Without it, it is a cancellation, on both sides and both ways.

### Watching: `POST /api/stream/near/open`

The new one exchanges its ticket. The answer is the extra display's, with:

```json
{ "near": "…", "secret": "…", "what": "session", "display": { "id": 101, "width": 2560, "height": 1440, "refresh": 120, "hdr": false },
  "take_within": 10, "from": "Mac", "image": { "codec": "hevc", "yuv444": false, "hdr": false },
  "kyber": { "port": 8080, "fingerprint": "…", "token": "…", "expires": 120, "holder": null } }
```

The Kyber token is that of a **held spectator**, under a name that belongs to this request:

- this display only, with no way to choose another;
- no sound, no input, no clipboard, no microphone;
- **the host's picture, or nothing**: never a second encoding for it, even when late or after losses. Too slow, it skips frames. One exception: a device without HDR facing an HDR session gets a picture of its own, for the time of the move;
- its losses and delays change nothing to the old one's bitrate, resolution or frame rate.

“The host's picture, or nothing” is Kyber patch 0115 (`kn_only_host` in the token): without it, a spectator that falls behind gets a picture of its own.

### Taking over: `POST /api/stream/near/take`

As soon as its first picture is **shown**, the new one calls it, signed like the others:

```json
{ "near": "…", "secret": "…", "session": { "device": {…}, "width": 2752, "height": 2064, "refresh": 120, "audio_channels": 2, "profile": "Jeu", "mode_policy": "follow", "follow": true, "hdr": false } }
```

`session` follows a **list of allowed fields**, those of the example; any other field is ignored. The new host is **the one its key designates**: the name and identifier it announces are only for display.

- **For apps only**: a web page, served by the Station or through the relay, has no access to it.
- **“Cancel” during this call** doesn't end the session: it stays open on the computer, and the old one can take it back.
- **Asked again**, it gives the same answer with a fresh token, for as long as this session lasts. With no answer, the new one asks again before concluding it failed.

**The Station moves the session in a single gesture.** Two locks, always in this order: the requests, then the current session. Whatever needs computing (names, rights, events) is ready before taking them.

1. **Before**, under these locks: the request is open and this is the right new device; the current session is the one of the request, and nobody asked it to end; no loan has started and no other session is being prepared; both devices still have their rights, and the setting is on. A single no, and **nothing changes**.
2. **The gesture**: the request becomes `passed`, and everything in the table below changes hands.
3. **After**, the locks released: rights, loan and setting are **read again**. A single no, and the new session is cut at once, like any access withdrawn. A withdrawal that came during the gesture is therefore never lost.

The answer is `prepare`'s, plus `"taken": true` and always `kyber_token`.

**A fresh start**: the moved session gets a new secret (`near_session`). The old one's proves nothing any more. At any change of session, move or takeover, **every other request tied to the previous one ends**: another move, live pictures.

The new one then opens its host connection with that token, while the first one keeps the picture. The first closes once the second has its own.

### Telling the old one, then cutting it

Always in this order:

1. The wait the old one already holds (`POST /api/stream/near`) ends at once, with `"moved": { "near": "…", "to": { "id": "…", "name": "iPad" } }`. Its heartbeat answers `"end": true` and the same `moved`.
2. The app stops by itself: it fades the sound, keeps its last picture, closes its connection and **doesn't reconnect**.
3. The Station closes what is left of the old one in Kyber once the new one has the picture of **its host connection** (`picture` in its heartbeat, which the core resets at that connection), 3 s later at most. **The old one's name is then refused there for at least 120 s**, until its last token expires. Only a new accepted `prepare`, from a device of that account, reopens it.

**Through the relay**, in this order too: no new stream to Kyber for the old one, at once; then `moved`; then its streams and its direct connection close. Its path to Admin stays open: that is how it learns what comes next, and how it can “Bring back here”.

**The old one never takes the session back on its own.** A Mac waking from sleep may not have read `moved`: the Station keeps it for its key, even across a restart, until the person opens a session. A `prepare` the app makes by itself carries `"resume": true`, and gets `409` with `moved`.

The old one can still call `POST /api/stream/end`: the session is no longer its own, so nothing is touched. The answer is that of a replaced device (`kept_for`).

### The name in Kyber

Kyber knows a name, not a device. The moved session has a name of its own, `kn-suite-…`, drawn at random for each move: cutting the old one therefore doesn't cut the new one, even under the same account.

- **Two devices using the same device account** (access shared between one's own) stay two devices: on the first move between them, the Station gives the second an identifier of its own, from its key, and keeps it. Under an account typed by hand, two devices announcing the **same identifier** can't be told apart: the move is refused (`unable`), and the session stays where it is.
- That name has no password. As long as the session bears it, `prepare` and every heartbeat give a fresh `kyber_token`, as for a KyberNow account. **The core uses it whenever it is there**, whatever the account.
- **Wherever a Kyber name decides a right, this one stands for the account and the device of the current session**: settings at the desk, removal of a single device of an account.
- Removing or blocking the device, or cutting its account, closes this name and the account's.
- **A finished name is never used again.**
- **Admin restarts**: the Station keeps the moved session's name and device on disk. The app asks for its session again through `prepare`, as today, and gets that name back. A `kn-suite-…` name nobody holds is closed.

### What changes hands

| | In the same gesture | Then |
|---|---|---|
| Virtual display | it belongs to the new one; it is neither removed nor rebuilt | it takes its size as in [“The display follows the window”](ecran-fenetre.en.md) (`resize`: `live`, `on_request`, `none`), at once if the computer can do it without rebuilding it; otherwise it keeps the old one's, and the person chooses in “Resolution” |
| Sound | the virtual output stays in place, with its channels | the old one goes silent, the new one opens it with its host connection |
| Sharing, **same personal account** | the host becomes the new one; guests and their requests stay | the new one gets `share` at the next heartbeat |
| Recording, **same personal account** | it goes on | the new one can stop it |
| Both, **another account or a shared one** | sharing stops, the recording closes and the video is kept | the question had said so; what started since stops too |
| Extra display | it only stays if the new one is one of the two in its agreement; otherwise it leaves | a device acting as a display can't receive the session (`near.is_display`) |
| Bitrate and picture settings | the old one's stay while it is there | the new one's as soon as the old one is cut |
| App or title opened | it stays open, and will close at the end of the new one's session if it was set that way | the new one opens nothing by itself: its next `prepare` calls say `title_opened` |
| Idle session | the count starts over | |
| Relay | no new stream for the old one; the new one is allowed | the old one's close after `moved` |
| Microphone, camera, clipboard, controllers | the old one's stop | the new one's follow its settings |
| Admin's log | “Mac's session continues on iPad” | |

**Several displays**: the main one moves, the others leave and their windows join it. A Station where that removal isn't proven yet declines the request for such a session, with `near.several_screens`.

**HDR**: if the new one doesn't have it, the Station turns it off right after the move; the picture restarts once. **PyroWave**: kept if the new one reads it, otherwise `near.take_format`.

**Direct connection**: never during the move, local network or relay only. Once moved, it is a session like any other.

### When it doesn't work out

| What happens | The Station | The old one | The new one |
|---|---|---|---|
| “Cancel” before the move, by either | `end: "cancelled"` | keeps the session, no notice | goes back home |
| No `take` within 10 s, or a silent new one | `end: "failed"`, the spectator is cut | `near.take_failed` | `near.take_failed_here` |
| The old one ends its session first | `end: "session"` | its ordinary ending | `near.session_gone`, then home |
| A third device or a loan takes over | it wins; `end: "session"` | today's takeover | `near.session_gone` |
| A format the new one can't read (`why: "format"`) | `end: "format"` | keeps the session, no notice | `near.take_format`, “Take back control” |
| After the move, the host connection doesn't open | the session belongs to the new one | “Bring back here” is shown | the ordinary reconnection, with its ten tries |
| After the move, the new one stops answering | the session ends like that of any app that vanished | **“Take back control”** replaces “Bring back here”: nobody is left to accept | |

## Part b: the live picture

**The live picture only shows with the agreement of the device in session**, given to that device and for that use (`live`), separately from “Bring back here”. Without it, the card keeps the last picture.

- **No eye, no picture.** Whenever someone watches, an eye and their name are in the session bar and in the Station's icon, with “Stop” (`watched` in the news). The picture only leaves once the app in session has been told: it says it can show the eye (`"eye": true` in `POST /api/stream/near`), and the Station waits for it to come back with the answer that names who is about to watch. Otherwise, it declines. **And this holds for as long as someone watches**: if the app in session closes, locks, or comes back without `eye`, the picture stops.
- **Never through the relay**: neither the request, nor the ticket exchange, nor a heartbeat. The app gives the engine no relay, and stops on mobile data or on a shared connection.
- **Never in HDR.** A device that watches asks for an SDR picture: Kyber would make a second one, for as long as it watches. `sees` and `live` are false, and an open look ends if the session switches to HDR.
- **The eye stays until Kyber confirms the closing**, not just until it is asked for, with no time limit. A session that moves in the meantime takes it along: the new device sees it too. No picture sent, no eye.
- **“Stop” holds until the end of the session**: that device can't watch this one again, even with its agreement, and even if it moves away and comes back. “Stop asking” also stops an open look.
- **“Watch live” tells nothing beyond what is already known**: it only addresses a device one can see, and its request only names it (`to`, `to_name`) once it has agreed.
- It is the same held spectator as in part a. The app stops it as soon as the card is off screen, the app is no longer in front, or after five minutes without a gesture; a gesture brings it back, if the agreement is kept. **Without a heartbeat, the Station cuts it by itself.** Two devices at most watch at once. Nothing during a loan.
- **A move ends every live picture** of the session. So does a takeover.
- **It costs the session nothing**: same encoding, and it skips frames rather than delay. Bitrate, frame rate and latency are measured with and without; if they change, the card keeps the last picture.

`near/open` answers as in part a, with `what: "live"` and no `take_within`. The heartbeat (`near/beat`) holds it. **“Bring back here” while watching**: it is the move of part a. The app keeps the last live picture in the block until its own arrives, and the live view ends when the session moves.

## Rights

- Only a device added to the computer, proving its key, can ask and receive. A device that came through an invitation, a guest and a borrower can't.
- During a loan, nothing is sent and nothing is watched. A loan that starts stops everything.
- No password goes from one device to the other. Tokens and `secret` go in no log.
- A request, a ticket, a name in Kyber and an agreement are only good for what they name: this session, these two devices, this use.
- **Setting**: “Continue on another device”, in Admin and in the computer's settings, on to start with (`sessions` of `PUT /api/near/settings`). Off, nothing offers it, and a move in progress stops.

## In the core

Apps have **neither a second session nor a second decoder** to manage. The core holds both connections and gives the app a single stream: it goes from one to the other on a keyframe.

| What the app does | API |
|---|---|
| open the move | `SessionParams::passage(host, opened)`, then `Session::start`: an ordinary host session |
| say the picture is shown | `frame_displayed`, as today; the core calls `take` |
| know how the move is going | `Platform::on_passage(step)`: `Watching`, `Taken`, `Failed(text)` |
| say what will stop | `Asked::stops`, to show under the question |
| know whether the format can be read | `Mine::readable(capabilities)`, **before** `near_open`; if not: `near_unreadable(request)`, and `near.take_format` to the person. If the format is only known once opened, the core does both itself |
| not take the session back on its own | nothing: the core marks its automatic `prepare` calls itself |
| the old one learns it has left | `Platform::on_moved(moved)`, then `Status::Ended { error: None }` |
| the home card | `News::session`; `near_ask(Some(id), What::Bring, …)` |
| the live picture (part b) | `SessionParams::live(host, opened)`, a separate session, stopped with the card; `Watch::shows_watchers` says the app shows the eye |

The core opens no sound, microphone, controller or clipboard before `Taken`. `on_moved` comes before the picture stops: the app keeps the last one. An app that doesn't implement `on_moved` shows the ordinary ending.

**An app only announces `session` in `Hello::can` if it can receive it**, and never during a session.

## Texts

Already in the catalogues, to be used as they are: `near.ask_session*`, `ask_bring*`, `ask_live*`, `moves_title`, `moves_text`, `moved_text`, `watches*`, `live_line`, `bring`; and the session's `continueOn.*`, except the sentences about a window. The choice between “The whole session” and “One window” (`continueWhat.*`) doesn't show.

| Key | French | English |
|---|---|---|
| `near.stops_share` | Le partage en cours s'arrêtera. | The current sharing will stop. |
| `near.stops_recording` | L'enregistrement en cours s'arrêtera ; la vidéo est gardée. | The current recording will stop; the video is kept. |
| `near.is_display` | {device} est déjà un écran de cet ordinateur. Retirez-le d'abord. | {device} is already a display of this computer. Remove it first. |
| `near.take_failed` | La session reste ici : {device} n'a pas affiché l'image. | The session stays here: {device} didn't show the picture. |
| `near.take_failed_here` | L'image de {computer} n'est pas arrivée. La session continue sur {from}. | {computer}'s picture didn't arrive. The session continues on {from}. |
| `near.take_format` | Cet appareil ne lit pas l'image en cours. « Reprendre la main » l'ouvrira autrement, avec une courte coupure. | This device can't read the current picture. “Take back control” will open it another way, with a short break. |
| `near.session_gone` | La session s'est terminée avant de passer ici. | The session ended before it could move here. |
| `near.several_screens` | Cette session a plusieurs écrans : elle ne peut pas encore continuer ailleurs. | This session has several displays: it can't continue elsewhere yet. |
| `near.continue_help` | Votre session passe sur un autre appareil. Rien ne se ferme sur l'ordinateur. | Your session moves to another device. Nothing closes on the computer. |
| `near.on` | En session sur {device} | In session on {device} |

## What the tests check

**Before the ending of a session changes, every path of today has its test**, and it passes unchanged afterwards:

| Path | Test today |
|---|---|
| Ordinary ending: display, sound, sharing and relay given back | **to write** |
| A replaced device that disconnects later touches nothing | **to write** |
| Takeover, whether the old one answers or not | yes |
| The app vanishes without a word | partly |
| Ending asked by Admin, idle session | yes |
| Access withdrawn or account blocked during a session | yes |
| A loan starts during a session | yes |
| Sharing open, then the host ends | **to write** |
| Recording in progress, then the host ends | **to write** |
| A 0.13.5 app ends, facing the new Station | **to write** |

Then, for the move:

- every line of the tables above, both ways;
- two devices of the same account: the old one cut, the new one kept; one of the two removed later; there and back ten times in a row;
- a spectator with no sound, input, clipboard, other display or picture of its own, whose losses change nothing for the old one;
- a spectator that sends heartbeats without ever taking over: stopped at 10 s; ten abandoned openings; two requests at once;
- an access withdrawn, a loan and a third device, each **during** `take`;
- `take` twice, its answer lost, too late, from another device, or from a web page;
- the old one coming back with its last token, or waking from sleep, on site and through a test relay;
- a move between two accounts, with sharing and a recording in progress;
- the sharing watchdog running at the same moment;
- Kyber not answering, and Admin restarting right after.

And in a virtual machine: picture, sound and display continuous on the new one, measured as in the study.
