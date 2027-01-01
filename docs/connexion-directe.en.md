# Direct connection away from home

English · [Français](connexion-directe.md)

**Written** (29 December 2026): the relay, the Station and the tunnel (`server/relay/tunnel/src/direct`), the core (`apps/core/src/direct.rs`) and Admin. The apps have their bridges; their switch comes next, Link for Mac first. **Tested** in simulated Linux networks, with Kyber's real transport ([Measured on 29 December 2026](#measured-on-29-december-2026)). **Not yet tested** with a real Station, real routers or a mobile network: until it is, the setting stays off by default.

Away from the computer's network, the picture goes through the relay ([relais.en.md](relais.en.md)). The direct connection sends it from one device to the other when their networks allow it. The relay stays there, ready to take over.

**The rule above all others: never a session less smooth than with the relay alone. When in doubt, stay on the relay.**

## What the person experiences

- The session opens through the relay, as today, with nothing more to wait for.
- Meanwhile, the two devices look for each other. As soon as the direct path is measured to be better, the picture moves to it, with no picture lost. A notice says so once: “Direct connection: the picture arrives {n} ms sooner.”
- If that path weakens or fails, the relay takes over. If it is impossible, nothing happens and the session stays on the relay.
- The path can be read under the computer's name and in the statistics.

## Decided

- **Off by default on both sides**: in Link and in Admin. A trusted device turns both on in one go from Link, with a single sentence saying that the device's IP address **and** the computer's become visible to each other.
- **Always through the relay**: a share, “Watch”, a friend borrowing the computer, a browser.
- **May use it**, if Admin allows it: an added device, including one added by an invitation, and PlayStation games reached through the Station.
- **No port opened on the router** (no UPnP, no NAT-PMP), **no outside service**, no extra port on the relay.
- **Kyber is not modified.**
- **PyroWave stays on the relay** in 0.90: its bitrates leave no margin. Chosen during a session, it brings the picture back to the relay.
- **The picture is never sent twice**, hence a short stall when the path dies at once.

## The principle: the tunnel changes path, Kyber sees nothing

Kyber already talks to a tunnel. In the app, to a loopback address; on the Station, to a socket held by Admin. Only what joins these two ends changes:

```
kyclient ─ loopback ─ app tunnel ─┬─ relay ──┬─ Admin agent ─ Kyber
                                  └─ direct ─┘
```

A new channel, `kn-direct/1`, joins the two ends of the tunnel. It is QUIC. Its datagrams are like those of `kn-media/1`, with two more fields: `[flow][epoch][number][packet]`. The epoch is used to put packets back in order at the change, the number to count losses. Both paths lead to the same socket to Kyber.

### Why not QUIC migration inside Kyber

QUIC can change address along the way, and Kyber 0.30 allows it (quinn 0.11.9, default setting). But it has only one path at a time: when the address changes, it forgets its round trip, its send window and its packet size, and starts again cautiously, in the middle of the picture (a 48 to 87 ms stall in a first test). Kyber would also have to be modified in every app.

## Finding each other

1. **Agreement first.** Admin allows it, the app has it on: before that, neither gives nor looks for an address.
2. **The address seen from outside.** The app and the Station each already have a UDP socket open to the relay. The relay tells them the address and port it sees (`observed`), and again if they change. The direct channel uses the **same socket**: the opening in the router already exists.
3. **IPv6.** A second socket, with the device's **temporary** address. If the system has none, or if it belongs to a VPN: no IPv6.
4. **The exchange.** The app gives its addresses to Admin (`POST /api/stream/direct`) over `admin_tls`: encrypted end to end, Admin's certificate pinned, account checked. Admin answers with its own and a secret for this search. The relay carries this exchange without being able to read or change it.
5. **The probes.** Both ends send each other small signed packets, at the same time: each one opens its router to the other. A correctly signed probe from an unexpected port gives one more address to try, if it passes the same filter.
6. **The channel.** An address that answered a challenge gets `kn-direct/1`. The Station presents its usual identity, which the app checks against the 26-character identifier it kept; the app proves that it holds the secret, for this TLS connection only.

### Limits, held by the Station

| What | At most |
|---|---|
| Addresses per side, learned ones included | 8 |
| Probes to an address that does not answer | 5, further and further apart, then dropped |
| Searches at the same time | one per Station |
| Between two searches | 30 seconds |
| Searches per hour | 20, of which 10 per account and 6 per device |
| Length of a search | 3 seconds |

A requested IPv4 address must be the one the relay sees for this app. The app itself tries again after 30 seconds, 2 minutes, then every 10 minutes, and as soon as its network changes, within these limits.

### Which networks

| Networks | Direct? |
|---|---|
| IPv6 on both sides | yes, if both routers let in the answer to a packet that went out |
| Ordinary routers in IPv4 | yes |
| Double NAT (router behind a router, carrier) | yes, if each layer keeps the same port for every destination |
| Phone NAT, one port per destination | often in IPv6; in IPv4, only if the other router accepts an unexpected port |
| Two NATs with one port per destination | no: relay |
| UDP blocked (company, hotel) | no: relay, over TCP if needed |

No guessing of ports: it is slow, unreliable, and looks like a scan. The bench will count the share of successes per kind of network; this document gives no figure before that.

## What Kyber handles badly: losses and networks that are too small

This is what drives the rules for changing path. When a packet is lost, Kyber slows down (Cubic congestion control). The picture then waits in its send queue, which holds 8 MiB, more than 3 seconds at 20 Mbit/s. **The symptom is delay: 4 to 7 seconds at worst, sound included**, from 0.05% of losses at a 48 ms round trip. A network smaller than the picture does the same. **It also happens through the relay alone.**

Measured in simulation on 29 December 2026, with Kyber's versions of quinn, picture repair and automatic bitrate. The fix is separate, in the Station alone: a queue limited to about 100 ms, skipping whole pictures, and a floor below which Cubic does not go. At 0.05% of losses, the delay goes from 4.5 s to 29 ms. Another congestion control (BBR) was ruled out: it takes the room of the line's other uses.

**That fix comes before the change of path**: returning to the relay depends on it. The bench will be run again with it. The rules that follow remain:

- **the direct path must be clean**: we do not move to it if it loses, we leave it as soon as it loses more than the relay;
- **we leave early**: a few losses are enough to slow Kyber down, and that is paid for on the longer path.

[`tools/bascule`](../tools/bascule/src/main.rs) measures what Kyber's QUIC sees when the path changes. In it, a return to the relay after ten seconds without loss loses no picture; its queue, with neither repair nor automatic bitrate, shows broken pictures where a real session falls behind.

## Changing path

### To direct: prove it

1. **Echoes**, for a second and a half, through both paths, at the **real size** of the picture's packets. The round trip must be at least 2 ms shorter, with **no loss** on the direct path.
2. **A short load**, in four 200 ms steps, up to **half** the picture's current bitrate. It comes on top of the picture, which goes on through the relay: going up to the full bitrate would need an uplink twice as large. It stops at the first step that loses a packet, or that makes either path's round trip 10 ms longer: we then stay on the relay. When nothing is lost, a step that only made the round trip longer is done once more (two in all): a hiccup of the device goes away, a full line does not. The last packets have 250 ms to arrive before they count as lost; past 60 ms, the step was longer. A network that throttles UDP shows here, or during the trial that follows.
3. **The move.** Each end now sends on the direct path and marks the end on the relay. The other keeps the first direct packets until that mark, then hands them over in order, spread over 20 to 52 ms: this queue always has an end, otherwise a large picture would stay late in it for the whole session. The wait follows the measured gap between the two paths, plus half and 60 ms, limited in time (300 ms) and in memory (2 MiB).
4. **On trial**, the first five seconds of moving picture: any loss, or a round trip that grows by 10 ms (or by a quarter of what the direct path gains, if that is more) without the relay's doing the same, and the relay takes over. If both grow, it is the device or the line they share: going back would not help.

With a Station that knows the direct connection, the tunnel limits Kyber's packets to 1350 bytes from the start of the session, **even when it is off**: it can be turned on during the session, and Kyber only looks for its size at the start. The relay then carries up to 6% more packets for the same picture; from 20 to 300 Mbit/s, on the local loop, everything arrives and the delay does not change measurably (`banc_direct tailles`). **A packet that no longer fits makes the session leave the direct path entirely**: never a picture split between the two paths. On the direct path, QUIC does not search for a size: 1408 bytes, enough for such a packet, or no direct connection. Its search took packets overtaking each other for a path that is too narrow, and refused the picture's.

### To the relay

Its connection stays open for the whole session.

- **Intended**: setting turned off, PyroWave, relay better by 10 ms for 2 seconds. The picture waits for the difference between the two paths: 47 to 71 ms measured for a relay at 45 ms. It is short, it is not “without a stall”.
- **It loses**: three packets lost in ten seconds, unless the relay was losing as many just before. A packet is lost once 60 ms have been spent receiving others, at least 32 of them: if the device freezes, what it has not read yet is not lost. Each beat also says how many packets were sent: if the large ones stop going through and the small ones do not, it shows in about a tenth of a second.
- **It goes silent**: an expected beat stays unanswered for a round trip and 100 ms, **while the relay answers**. Silence alone says nothing: on a still screen, beats are one second apart. Nor is a single lost beat a silence: on a still screen, it is sent again right away, and the second one decides. Everything then moves to the relay at once, and the channel closes: the app will look for another. What was lost is not sent again: the last pictures build on others, lost too, and Kyber repairs.
- **Both go silent** (a phone's Wi-Fi pausing): this is not a failure. Nothing changes and nothing is counted.

After a return, the automatic bitrate is told that the path has changed (`new_path()`), so that it does not mistake the longer round trip for a busy network.

To go back to direct, everything must be proven again. Left during its first seconds, it is not tried again for 2 minutes, then 10: a path that is too narrow would still be. After three failures in ten minutes, the session stays on the relay.

**What a failure costs**, from the last picture received. Simulated network, relay at 24 ms one way, picture at 12 Mbit/s, three tries: a 150 to 151 ms stall, 7 pictures lost, then Kyber repairs. The last three pictures used to be sent again; in the VM, with Kyber's real transport, it changed nothing visible:

| Direct path cut, 24 seconds | Pictures shown |
|---|---|
| Three pictures sent again | 98.3%, 98.3%, 98.8% |
| Nothing sent again | 98.7%, 98.8%, and 95.0% while the VM froze eight times |

Doing better would mean sending the picture twice all the time, which is ruled out.

**Beats**: one every 30 ms while the picture moves, one per second when the screen is still, so as not to wake a phone's radio.

### The relay stops

- **It restarts**: the picture goes on over the direct path, whereas it stops today. Only the app's sign of life goes through `kn-direct/1` until it is back. The Station does not answer `relay` to an app that is already direct, and an app that read it anyway would stay direct: leaving would take it back to a missing relay. `off`, `lent` and `guest` always cut it.
- **A device of the Station** (Kyber account): the Station alone decides, the session goes on.
- **A KyberNow account**: only the relay renews its token. The session ends exactly when the last one expires, with no tolerance: 2 minutes at most. A direct device's authorisation is shortened as soon as the relay is missing; through the relay, only after 25 seconds, so that a short outage costs nothing.
- **A game on a console**: it ends if the relay is missing for more than 30 seconds, as today.
- A removed flow does not survive for all that: it falls with its authorisation.

**Change of network** (Wi-Fi to 4G): the relay follows first, then the search starts again from the new address.

## Messages

| Message | Direction | Fields |
|---|---|---|
| `hello.observe` | app, Station → relay | true: wants to know its address |
| `observed` | relay → app, Station | `ip`, `port`; after `welcome`, then at each change; never on the TCP fallback |
| `open_flow`, `to: "tunnel"` | app → relay → Station | service flow: echoes and end mark, **signed** (secret, direction, counter); accepted only for an authorised client with a search or a channel in progress |
| `access_check` | relay → Station | `account` (or all), `at` (the relay's time): a right, a device or an account has changed |
| `GET /api/stream/info`, `prepare`, signs of life through the relay (session, console), `direct` | Station → app | `{"allowed": bool, "reason": null\|"off"\|"guest"\|"lent"\|"relay"}` |
| `POST /api/stream/direct` | app → Station, over `admin_tls`, **signed by the device's key** ([droits.en.md](droits.en.md), “The key on every call”, use `kn-direct/1`) | `v`, `addresses`; answer: `id`, `secret`, `addresses`, `expires` |
| `flow_accept`, `flow_ready`, `direct` | Station → relay → app | this flow may take the direct connection; absent: it stays on the relay |
| `DELETE /api/stream/direct` | app → Station | the session goes back to the relay |
| `direct_hello`, `direct_ready` | first stream of `kn-direct/1` | the app's search and proof; ready |
| `direct_load`, `direct_loaded` | the same | `step` (1 to 4, in order), `kbps` (the picture's bitrate); answer: `step`, `sent` (packets sent) |
| `direct_use` | the same, after the four steps | `hold_ms`: the picture takes the direct path; how long its first packets wait at most |

Refusals of `POST /api/stream/direct`: `403 direct_off` (not allowed in Admin), `403 not_authorized` (guest, no session in progress, token from before a change of rights), `403 relay_forbidden` (not through an app's tunnel), `401 challenge` and `403 bad_proof` (key), `409 relay` (no address to exchange), `429 too_many` (one search every 30 seconds). The app reads `direct.allowed` before giving its addresses, and does not give them when it is not allowed; the Station only reads them once access has been checked.

Settings: `[relay] direct` in `kyber-admin.toml`, `PUT /api/relay {"direct"}`, and `PUT /api/computer/away {"direct"}` for a trusted device ([droits.en.md](droits.en.md)).

### Between versions

An unknown message or field is already ignored. All three must be on 0.90:

| Missing | What happens |
|---|---|
| Relay 0.13.5, or someone's own relay not updated | no `observed`: `reason: "relay"`, the app looks for nothing |
| Station 0.13.5 | no `direct`: the app looks for nothing and the setting says why |
| App 0.13.5 | it asks for nothing, the Station sends nothing |

A relay hosted by someone can do it as soon as it is updated, on the same UDP port. If it is reached over TCP, there is no address to tell: everything goes through it.

## Security

- **Encryption**: the picture stays encrypted by Kyber end to end, as today. `kn-direct/1` adds TLS 1.3, with fixed roles and ALPN, and no session resumption.
- **Who may use it**: a request that came over `admin_tls`, from the client whose session (or console game) is in progress, with its account, and never a guest, a friend borrowing the computer or a browser. This is checked on request and at each sign of life.
- **Only these take it**: the flows of a device's session, and those of consoles. A guest, playing or watching, someone borrowing the computer, a browser, an extra display and a transfer between devices keep their usual path, even next to a direct session. The Station says so flow by flow, and drops whatever would arrive otherwise. If a relay does not pass on what it says, the app does not search; and a flow that is not allowed, received over the direct path, takes it back to the relay: the picture does not freeze.
- **A channel belongs to an authorisation**, and falls with it: it closes as soon as neither a device's session nor a console is left. A single function cuts everything an access kept open: device removed or blocked, right lost, account deleted, invitation expired, session ended, start of a loan, “Access away from home” turned off, relay changed, Station detached. In under a second.
- **A loan that starts** closes every direct channel, and none opens during the loan. A game on a console does not belong to the computer being lent: it goes on through the relay, without stopping.
- **An invitation**: its expiry closes the channel right on time. A device it added reaches no console, by any path.
- **A right that changes on the relay**: the Station closes this account's direct path and refuses, for direct, any token issued before the time given by `access_check` (at most one minute ahead; forgotten if the relay changes). Through the relay, today's rule does not change: the session may last about another 3 minutes 30 (token, clock tolerance, authorisation).
- **What the channel carries**: this session's flows to Kyber, and those to the consoles and ports the Station already allows this device, checked again on opening and at each removal. The numbers are those of the flows it accepted for this client: any other number is dropped. To Admin, the session's sign of life and the end of the direct path, nothing more.
- **Silent Station**: outside a search, its socket listens only to the relay; during one, only to proven addresses. The rest is dropped before QUIC, without an answer.
- **Allowed addresses**: a single function, the same on both sides, for a given address as for a learned one. It unfolds disguised forms, accepts only ordinary public ranges, and refuses the networks of its own interfaces, its own outside address and ports below 1024.
- **Probes**: signed over the version, the search, the direction, a counter and a challenge. An answer is never larger than the request. Only the answer to a challenge proves an address.
- **Memory**: everything that waits or is kept for resending is limited in bytes; a channel that exceeds it closes.
- **The relay**: it already sees both addresses. It can neither read the exchange nor sign a message of the channel. It could give a false address: at worst, the search fails, or the packets, still encrypted, keep going through it while the path is shown as “direct”. So you choose your relay as you choose whom to trust with your connections. **The agreement does not carry over to another relay**: changing it turns the setting off.
- **IP addresses**: exchanged only between this session's two devices, kept in memory, erased at the end. No log, no Admin feed, no statistics, no help file, blocking included: these say “IPv4” or “IPv6”. A test checks it.

## Settings and texts

Those of the mockups ([REGLAGES.md](refonte-0.90/REGLAGES.md), [SESSION.md](refonte-0.90/SESSION.md), in French), except the sentence about the address, to be completed.

| Where | What |
|---|---|
| Link, computer settings, Connection | path in use today: “Direct, on your network”, “Direct, over the internet”, “Via the relay” |
| | “Direct connection away from home”, off. “The picture takes the shortest path. In return, this device and the computer can see each other's IP address.” Not allowed in Admin: greyed out, with the reason, except for a trusted device |
| | “Your guests”: “They always go through the relay.” |
| Session, under the name and in the statistics | “Direct connection” or “Via the relay” |
| Session, statistics | the switch, taking effect at once; “This network doesn't allow it: the session stays on the relay.” |
| Notices, once per session each | “Direct connection: the picture arrives {n} ms sooner.”; “The session goes through the relay.” |
| Admin, access away from home | “Direct connection”, under “Access away from home”, off. “The picture takes the shortest path. In return, the devices you added, even with an invitation, can see this computer's IP address.” |

- **{n}** is measured: the median picture latency before the move, minus the one after. Below 1 ms, no notice: only the path line changes.
- “The session goes through the relay, **without interruption**” (mockup) becomes “The session goes through the relay.”: there is a short stall.
- The notice waits for another notice to end, and never appears during the first pictures. No notice for a search or a failure.
- In the core, `RouteTransport` gains `direct_away` (“Direct connection”, code 3 of the bridges). `direct` remains the local network: automatic bitrate, PyroWave and the Auto profile still tell “at home” from “away from home”.

## Web client

**Away from home, it stays on the relay.** On the computer's network, it already reaches it without one. A page can neither share the tunnel's socket nor send the probes. WebTransport, which Kyber can serve, needs a Station reachable from the internet, so an open port. That leaves WebRTC, which can cross routers: it would have to be added to the Station next to Kyber, for a second picture path. To be studied separately, not in 0.90.

## What is not in it

- Kyber's TCP control (`kyber_tcp`) and the opening of a console session, over TCP: through the relay. Picture, sound, keyboard, mouse and controllers take the direct path.
- Returning to the local network mid-session, when coming home: at the next connection.

## Bench

1. **Measuring program** ([`tools/bascule`](../tools/bascule/src/main.rs), quinn 0.11.9 and quinn-proto 0.11.18, like Kyber): what Kyber's QUIC sees when the path changes. It **does not simulate** QUIC inside QUIC, error correction, recovery after a loss, automatic bitrate, sound, controls or jitter. It ran on a busy Mac: the stalls are orders of magnitude.
2. **Network simulated in memory** (`server/relay/tests/direct.rs`): the real relay, the agent and the tunnel, behind routers of all kinds. Fast, run at each change.
3. **Linux VM** (`server/relay/tests/banc-reseaux.sh`): network namespaces, real NAT rules, `netem`, then the **real Kyber**.

### Measured on 29 December 2026

In a Linux VM, through real NAT rules, 24 ms one way through the relay, 7 ms from one router to the other. First with a test picture:

| Case | Result |
|---|---|
| Ordinary routers, double NAT, IPv6 only | direct: from 24 to 6 ms, no picture lost on the move |
| Phone facing a strict router, two phones, UDP blocked | relay |
| Jittery network (8 ms) | direct: from 31 to 13 ms |
| Direct path cut | 164 to 169 ms stall, then direct again |
| Relay gone for six seconds | the picture goes on; 0 picture lost, then 9 in a second test |
| Wi-Fi to 4G | 152 ms stall, then direct from the new network |

Then with **Kyber's real transport** (`tools/retard-reseau/reel`, its limited queue), picture at 20 Mbit/s, 30 seconds per test, the move included:

| Case | Relay alone, median delay | With direct | Stalls over 100 ms, relay then direct |
|---|---|---|---|
| Healthy network | 28.7 ms | 7.6 ms | 0, 0 |
| Distant relay (90 ms), five runs | 94 to 95 ms | 7.3 to 7.8 ms | 2 in four runs, 7 in five |
| 0.05% of losses on the direct path | 26.5 ms | 25.6 ms | 0, 0 |
| 0.5% of losses on the direct path | 31.0 ms | 26.9 ms | 0, 0 |
| Sudden cut | 25.8 ms | 24.8 ms | 0, 1 |
| Direct path at three quarters of the picture's bitrate (16 seconds) | 28.6 ms | 27.0 ms | 2, 1; left after 124 ms and 8 lost packets |
| Wi-Fi silent for 200 ms, ten times | 30.2 ms | 8.4 ms | 8, 8 |

At **60 Mbit/s**, the bench showed two faults in the tunnel, fixed since:

| At 60 Mbit/s, healthy network | Before | After |
|---|---|---|
| Through the relay: stalls per minute | 9 to 15 in four runs | none in six runs, 12 in the seventh |
| Through the relay: packets dropped by the device | 43 to 97 | none |
| Direct: median delay | 36 to 37 ms | 10 to 12 ms, no stall, in three runs |
| The same Kyber without the tunnel, on the direct path | | 10 to 11 ms |

- The app and the Station left their sockets the room the system gives: a large picture overflowed it. The tunnel asks for 4 MiB for what it receives, and the log says what it got. Sending keeps the system's room: with more, the picture would fall behind in it on a line that is too narrow. Linux's cap (`net.core.rmem_max`, 208 KiB) is enough here.
- The queue of the move to the direct path never emptied under a large picture.

**What this does not tell**: one of the seven fixed runs through the relay still stalled, with no packet dropped. The likely cause is the VM itself: a witness later saw it freeze as a whole, 50 to 170 ms, at the same instant in the app, the Station and the relay (`COMPTEURS=1`). It was not there during that run. Still to be tried: a real Station, real routers, a mobile network, a TV, and a phone's battery.

### Networks and versions

| Case | Expected |
|---|---|
| Two ordinary routers; double NAT; IPv6 only | direct |
| One port per destination on one side, then both | relay, or direct if the filter allows it; relay |
| UDP blocked on one side; relay, Station or app 0.13.5 | relay, as today |
| Relay restarted; Wi-Fi to 4G | session kept |

### Smoothness, with the real Kyber, a limited uplink, at 20 and 60 Mbit/s, three tries

| Case | Expected |
|---|---|
| Ten minutes of direct at 0.05, 0.1 and 0.5% of losses, then a cut | direct left early; time before a stable picture and bitrate after 10 s, compared with the relay alone |
| Direct path shorter, but throttled below the picture's bitrate | no move, or return in under 2 s |
| Relay at 90 ms (one way), both ways | no picture lost on an intended move |
| Wi-Fi pausing for 100 to 300 ms on both paths, ten times | no failure counted |
| Packet size reduced along the way, including IPv6 and VPN | full return to the relay |
| Still screen, sleep then wake | battery, first picture, session kept |
| Sound and controllers at each move | gaps, offset from the picture, button delay |
| Processor on a TV and a TV box, 60 Mbit/s | no more than through the relay |

### Access

| Case | Expected |
|---|---|
| Each refused address range and form, given or learned | never a packet to it |
| Requests one after another, silent addresses | packets sent counted, within the limits |
| Removal, blocking, loan, expired invitation, switches, end by Admin, detachment, relay changed, with the relay present then silent | channel closed in under a second |
| Token from before a change of rights; relay stopped | refused; end exactly at expiry |
| Another client's flow, unknown number, console not accepted, each Admin route through the channel | refused |
| Probe replayed, from another search or in the other direction; unsigned mark | no effect |
| Unknown packets, with and without a search | no answer |
| Browser, guest, friend borrowing | refused |
| Logs, feed, statistics, help file, blocking included | no address |

## Steps

1. **Access**, a small separate PR, useful to the relay as of today: a single cutting function, one key per device, several authorisations per client. Shared with the extra display and sending.
2. **Relay and Station**: `observed`, service flow, agent, authorisation in Admin, simulated network.
3. **Core**: search, proof, moving and returning, automatic bitrate told, VM bench with the real Kyber.
4. **Texts, settings, display**: French and English catalogues, bridges for every app, complete use in Link for Mac.
