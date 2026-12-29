# One computer waking another

English · [Français](reveil.md)

A sleeping computer no longer answers anyone, and the signal that wakes it never leaves its local network. When you are away, another of your computers that stayed on at home sends it for you. At home it helps too: an app on iPhone is not allowed to broadcast.

This document is the shared contract of Admin, the Rust core and the Link apps (0.90 redesign, feature 2). Texts: [link-ui.en.md](link-ui.en.md). Rights: [droits.en.md](droits.en.md). Code: `server/admin/src/wake_others.rs`, `lan.rs`; `apps/core/src/wake.rs`, `wake/others.rs`, `computer.rs`; shared: `server/relay/tunnel/src/wake.rs`.

## In short

- “Wake the computer”, as before. The signal leaves from the device, and the app asks all its other computers that are on, at the same time, to send it too. Two signals do no harm.
- **A request that was sent is not a computer that woke up.** The app says “Request sent by Studio Mac”, then waits to see the computer online again, for two minutes at most. Otherwise it says what to check.
- Two conditions: a right on the computer to wake, and a right on the one that sends.
- **The app never gives a Station a MAC address.** It names a computer the Station already knows.
- The relay does not change: the request goes through the apps' tunnel, which it cannot read.

## How two computers get to know each other

1. **Introduced.** A device **trusted by both** sees them on, on the same network (the same router fingerprint, see below). It gives each the identity of the other (the fingerprint of its Station's certificate) and its name, once, without asking anything. Admin notes it in its feed. The introduction holds as long as one of the devices that made it is still trusted: each makes it in turn. A computer not seen for 90 days is forgotten by itself.
2. **They talk directly**, on the local network. Each finds the other through its announcement (Bonjour), accepts only the expected certificate, and tells it, signed with its own certificate's key: its network cards, the network they are on, and how to recognize the devices that may connect to it. It also says what it can do for the other. Said again **on every change** (15 s), never at regular intervals: on an Apple network, connecting to a sleeping Mac is enough to wake it. Not reached: a single attempt per change, then nothing more until it speaks or comes back on the network. Each also says which statement it last received from the other: what is already known is not said again, even if the other can do nothing with it. Each statement is numbered: an older one never replaces a newer one. The card kept is the one seen at the address it speaks from, and no other (if it could not be read, it is read again the next time the computer comes back on the network): on cable and Wi-Fi at once, it wakes through the port it speaks from. A card's address is the one **in use**: the private address of a Mac on Wi-Fi, the random address of Windows, the cloned address of Linux. It sometimes changes; the Station reads it again every minute and says so. The apps also keep the factory address and send to both.

   **Limit.** A computer that has just gone to sleep stays announced on the network: about two minutes, longer for a Mac that another Apple device announces on its behalf. A change during that time is worth one connection attempt, which can wake it, once.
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
- Rights registry damaged or unreadable ([droits.en.md](droits.en.md)): no ticket and no request, for anyone, until Admin answers it.
- The ticket does not leave the device: the list of computers published to iCloud does not carry it.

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
| **{name} can be woken from here** | the computer that is on | yes (default), no, for each; “Forget”, then “Bring back” in Admin: a forgotten computer does not come back by itself |
| **Woken by** | the computer that will sleep | Auto (default), or one of those it knows. The others forget what it had told them |

“Woken by” can also be changed **while the computer sleeps**. The app keeps the choice with the cards, uses it right away to decide whom to ask, and tells the computer as soon as it sees it again. The screen says so: “This choice will be saved when {name} wakes up.” Until then the others know nothing of it: if the chosen computer does not know the sleeping one, the app asks the previous one. If “Woken by” was changed elsewhere in the meantime, the most recent choice stays, and the app's own is dropped.

**“Wake” in Admin**: for each computer that itself said, while it was on, how to wake it from here. Same limits, and the feed says so. Admin does not show whether it is online: checking could wake it. After a request, the Station watches for its return for three minutes, at the address it announces or at the last known one: after waking up, the announcement can be late.

## Routes

### Devices

`GET /api/stream/info` carries `wake_pass`, or `null` (invitation, “Watch” right only, page served by the relay, damaged rights registry, Station without a certificate). Field missing: older Station.

```json
"wake_pass": { "id": "<64 hexadecimal digits>", "ticket": "…", "by": null, "changes": 0, "computers": ["…"], "networks": ["…"] }
```

`changes`: how many times “Woken by” has changed. For a trusted device only: `computers`, those this device already introduced to it or that were forgotten, and `networks`, the fingerprint of its networks.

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
| `503 rights_unsure` | rights registry damaged or unreadable |

`POST /api/wake/computers/{id}`: “Wake” in Admin. Admin session, same answers.

### Settings (`/api/computer`, [droits.en.md](droits.en.md))

`waking` in `GET /api/computer` (`null`: this Station cannot): `id`, `others`, `by`, `last` (last request: `name`, `by`, `at`, `back_after` in seconds, `null` until the computer is back) and `computers`: `id`, `name`, `allowed`, `from_here` (it said how to wake it), `wakes_this` (it can wake this one) and `code`, why not: `not_seen`, `unreachable`, `off`, `not_allowed`, `other_network`, `other_chosen` (“Woken by” another), `card` (it could not check this one's card), `too_old`. `forgotten` (`id`, `name`): those that were forgotten; `PUT` with `"allowed": true` brings them back.

`PUT /api/computer/wake/others` `{"enabled"}`; `PUT /api/computer/wake/by` `{"computer": id or null, "changes"}` (`changes`, optional: the ticket's when the choice was made; `409 changed` if another was made since); `PUT /api/computer/wake/computers/{id}` `{"name", "allowed"}`; `DELETE` on the same.

### Between Stations

`POST /api/wake/station`: the signed statement. No account, from the local network only, never through the relay. Answer: `{"can", "code"}`; `409 outdated`: a newer one was already received.

## In the core

- `wake::run(cards, away)`: the whole wake-up. `away`: the other computers “Away from home”, each through its relay route; the core asks them at that moment, even if seen on the network a little earlier. All at once, and it returns as soon as one says “sent”; at worst 8 s at home, 16 s away from home, and 8 s more when a “Woken by” choice is waiting. Returns an `Outcome`: `sent()`, `by`, `text(language)` (while waiting), `silent(language, name)` (the computer did not come back). Off the interface thread.
- `wake::from(cards, console)`: “Try waking it”. That computer sends the request, and only that one, whatever “Woken by” says; nothing leaves from the device. 16 s at most.
- The app **keeps the cards as they are**, `pass` included, and never writes it to a log.
- The core alone remembers the computers that have just answered `info` (3 minutes) and introduces them to each other. Away from home, an app only asks the relay whether they are present: hence `away`.
- “Woken by”, computer asleep: `wake::choose(cards, by)` (keep the returned cards), `wake::choice_json` (what to show), `wake::remember(cards)` when the app starts. Saving it on return happens by itself.
- Settings: `computer::Waking::read`, `Console::set_wakes_others`, `set_woken_by`, `set_wakes`, `forget_wake_computer`.

## Between versions

| | What happens |
|---|---|
| Older app | ignores `wake_pass` and sends by itself, as before |
| Older Station on the computer that is on | the app says so (“Update KyberNow Station on {name}…”) and sends by itself |
| Up-to-date Station that is on, but not for this device | the app says so too, without mentioning an update |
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

Done: unit tests and tests through the real routers, on a simulated network (every role on both sides, over the network, the tunnel and a relay page; right removed; same range behind another router; statements altered, signed with another key, or meant for another Station, outdated, or from another card; introductions removed, forgotten, expired; two Stations that can do nothing for each other, and go quiet; limits), a real TLS link between two Stations on the loopback, and the core against fake Stations, older ones included. **No real computer has been woken this way yet.** To try: [ROADMAP.en.md](../ROADMAP.en.md).
