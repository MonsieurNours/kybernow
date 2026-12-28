# One computer waking another

English · [Français](reveil.md)

A sleeping computer no longer answers anyone, and the signal that wakes it never leaves its local network. When you are away, another of your computers that stayed on at home sends it for you. At home it helps too: an app on iPhone is not allowed to broadcast.

This document is the shared contract of Admin, the Rust core and the Link apps (0.90 redesign, feature 2). Texts: [link-ui.en.md](link-ui.en.md). Rights: [droits.en.md](droits.en.md). Code: `server/admin/src/wake_others.rs`, `lan.rs`; `apps/core/src/wake.rs`, `wake/others.rs`, `computer.rs`; shared: `server/relay/tunnel/src/wake.rs`.

## In short

- “Wake the computer”, as before. The app first asks its other computers that are on; if none can, the signal leaves from the device, as before.
- **A request that was sent is not a computer that woke up.** The app says “Request sent by Studio Mac”, then waits to see the computer online again, for two minutes at most. Otherwise it says what to check.
- Two conditions: a right on the computer to wake, and a right on the one that sends.
- **The app never gives a Station a MAC address.** It names a computer the Station already knows.
- The relay does not change: the request goes through the apps' tunnel, which it cannot read.

## How two computers get to know each other

1. **Introduced.** A device **trusted by both** sees them on, with addresses in the same subnet. It gives each the identity of the other (the fingerprint of its Station's certificate) and its name, once, without asking anything. Admin notes it in its feed.
2. **They talk directly**, on the local network. Each finds the other through its announcement (Bonjour), accepts only the expected certificate, and tells it, signed with its own certificate's key: its network cards, the network they are on, and how to recognize the devices that may connect to it. It also says what it can do for the other. Said again **on every change** (15 s), never at regular intervals: on an Apple network, connecting to a sleeping Mac is enough to wake it. Not reached: three attempts, then nothing more until it speaks or changes address.
3. **It sleeps.** The other one knows all it needs.

As long as no computer has been introduced, the Station looks for nothing on the network.

## Who can wake

| On the computer that is on | On the sleeping computer | |
|---|---|---|
| added, as before, trusted, or a KyberNow account that can open the desktop | likewise | yes |
| by invitation | whatever | no: `403 not_trusted` |
| whatever | by invitation, removed, blocked, or unknown | no: `404 unknown_computer` |

**The ticket and the pass.** While awake, the computer gives each device a ticket, a secret of that device's own (`wake_pass` in `info`). From it, the app derives a pass for one Station only, the one whose certificate it has just verified. The Station recognizes the pass without being able to make it or use it elsewhere. The app keeps the ticket with the computer's cards. On its own it opens nothing: it also takes an account on the Station that is on.

- The ticket changes with the account's password. Removing the device, blocking it or changing the password applies as soon as the computer has said so again. **If it is already asleep, the device can still wake it, but not connect to it.**
- A KyberNow account that has not come back for 90 days no longer wakes: the Station cannot tell whether it kept its right.

## The same network

An address range proves nothing: 192.168.1.0/24 is that of millions of homes. Two computers are neighbours if they have **the same router**, recognized by its hardware address, and the same subnet. Each Station reads this for itself; only a fingerprint of the two goes from one Station to the other. The one that is on reads its network again when sending: moved elsewhere, it refuses (`409 other_network`). Without a known router, it refuses too.

The packet leaves three times, broadcast, from the Station's address on that network and only for the cards that are on it.

**What the app must have seen.** The cards and the ticket are learnt when the app sees the computer **on its network**. A computer always opened through the relay cannot be woken from this device.

## Limits

Per device and per computer: one request every 10 seconds; per device, 10 in 10 minutes; per computer to wake, 20; overall, 60. Beyond that: `429 too_soon`, with the wait. At most 16 introduced computers.

## Settings

In “Sleep and wake” (Link, trusted device) and in Admin, System page.

| Setting | Where | Values |
|---|---|---|
| **Can wake your other computers** | the computer that is on | yes (default), no |
| **{name} can be woken from here** | the computer that is on | yes (default), no, for each; “Forget” |
| **Woken by** | the computer that will sleep | Auto (default), or one of those it knows. The others forget what it had told them |

“Woken by” can also be changed **while the computer sleeps**. The app keeps the choice with the cards, uses it right away to decide whom to ask, and tells the computer as soon as it sees it again. The screen says so: “This choice will be saved when {name} wakes up.” Until then the others know nothing of it: if the chosen computer does not know the sleeping one, the app asks the previous one.

**“Wake” in Admin**: for each computer that itself said, while it was on, how to wake it from here. Same limits, and the feed says so. Admin does not show whether it is online: checking could wake it. After a request, the Station watches for its return for three minutes.

## Routes

### Devices

`GET /api/stream/info` carries `wake_pass`, or `null` (invitation, “Watch” right only, page served by the relay, Station without a certificate):

```json
"wake_pass": { "id": "<64 hexadecimal digits>", "ticket": "…", "by": null, "computers": ["…"] }
```

`computers` (those it already knows): for a trusted device only.

`POST /api/wake` `{"id", "pass"}`, to the Station that is on, over the network or through the apps' tunnel. Any other field makes it refuse the request.

| Answer | |
|---|---|
| `200 {"sent": true, "by", "name"}` | sent, nothing more |
| `400 bad_request` | unreadable request |
| `403 not_trusted`, `no_right` | no right here |
| `403 off`, `not_allowed` | off in the settings, for all or for this one |
| `404 unknown_computer` | unknown, or pass refused: the same answer |
| `409 other_network` | not on the same network right now |
| `429 too_soon` | `retry_after` |
| `503 failed` | nothing was sent |

`POST /api/wake/computers/{id}`: “Wake” in Admin. Admin session, same answers.

### Settings (`/api/computer`, [droits.en.md](droits.en.md))

`waking` in `GET /api/computer` (`null`: this Station cannot): `id`, `others`, `by`, `last` (last request: `name`, `by`, `at`, `back_after` in seconds, `null` until the computer is back) and `computers`: `id`, `name`, `allowed`, `from_here` (it said how to wake it), `wakes_this` (it can wake this one) and `code`, why not: `not_seen`, `unreachable`, `off`, `not_allowed`, `other_network`, `other_chosen` (“Woken by” another), `too_old`.

`PUT /api/computer/wake/others` `{"enabled"}`; `PUT /api/computer/wake/by` `{"computer": id or null}`; `PUT /api/computer/wake/computers/{id}` `{"name", "allowed"}`; `DELETE` on the same.

### Between Stations

`POST /api/wake/station`: the signed statement. No account, from the local network only, never through the relay. Answer: `{"can", "code"}`.

## In the core

- `wake::run(cards, away)`: the whole wake-up. `away`: the other computers “Away from home”, each through its relay route; the core asks them at that moment. Returns an `Outcome`: `sent()`, `by`, `text(language)` (while waiting), `silent(language, name)` (the computer did not come back). Off the interface thread.
- The app **keeps the cards as they are**, `pass` included, and never writes it to a log.
- The core alone remembers the computers that have just answered `info` (3 minutes) and introduces them to each other. Away from home, an app only asks the relay whether they are present: hence `away`.
- “Woken by”, computer asleep: `wake::choose(cards, by)` (keep the returned cards), `wake::choice_json` (what to show), `wake::remember(cards)` when the app starts. Saving it on return happens by itself.
- Settings: `computer::Waking::read`, `Console::set_wakes_others`, `set_woken_by`, `set_wakes`, `forget_wake_computer`.

## Between versions

| | What happens |
|---|---|
| Older app | ignores `wake_pass` and sends by itself, as before |
| Older Station on the computer that is on | the app says so (“Update KyberNow Station on {name}…”) and sends by itself |
| Older Station on the sleeping computer | no ticket: the app says so and sends by itself |
| Relay, whatever its version | nothing changes for it |

## Where it works

| | Sends for another | Can be woken |
|---|---|---|
| Station on Windows, Mac, Linux | yes | yes, if the system and the card allow it |
| Link apps: Mac, iPhone, iPad, Apple TV, Windows, Android, Linux, Raspberry Pi, LG | they ask | |
| Web client | no: it is served by a computer that is on and knows only that one | |

For a computer to wake up: asleep rather than switched off, preferably on a cable, wake over the network allowed (Admin, System page).

## Tests

Done: unit tests and tests through the real routers, on a simulated network (every role on both sides, over the network, the tunnel and a relay page; right removed; same range behind another router; statements altered, signed with another key, or meant for another Station; limits), a real TLS link between two Stations on the loopback, and the core against fake Stations, older ones included. **No real computer has been woken this way yet.** To try: [ROADMAP.en.md](../ROADMAP.en.md).
