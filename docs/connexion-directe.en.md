# Direct connection away from home

English · [Français](connexion-directe.md)

**Written**: the relay, the Station and the tunnel (`server/relay/tunnel/src/direct`), the core (`apps/core/src/direct.rs`), Admin, and Link for Mac. The other apps have their bridges (`on_direct`, `on_direct_notice`, `set_direct`) and do not ask for it yet: they stay on the relay.

Away from the computer's network, the picture goes through the relay today ([relais.en.md](relais.en.md)). The direct connection sends it from one device to the other when their networks allow it. The relay stays there, ready to take over.

## What the person experiences

- The session opens through the relay, as today, with nothing more to wait for.
- Meanwhile, the two devices look for each other. As soon as the direct path is measured to be better, the picture moves to it, with no picture lost. A notice says so once: “Direct connection: the picture arrives {n} ms sooner.”
- If that path fails, the relay takes over. If it is impossible, nothing happens and the session stays on the relay.
- The path can be read under the computer's name and in the statistics.

## Decided

- **Off by default**, with the sentence saying that the IP address becomes visible to the other device. Admin allows it or not.
- **Guests always go through the relay**: a share, “Watch”, a friend borrowing the computer, a browser. A device added by an invitation may use it like any added device, if Admin allows it.
- **No port opened on the router** (no UPnP, no NAT-PMP), **no outside service**, no extra port on the relay.
- **Kyber is not modified**: no patch.

## The principle: the tunnel changes path, Kyber sees nothing

Kyber already talks to a tunnel. In the app, to a loopback address; on the Station, to a socket held by Admin. Only what joins these two ends changes:

```
kyclient ─ loopback ─ app tunnel ─┬─ relay ──┬─ Admin agent ─ Kyber
                                  └─ direct ─┘
```

A new channel, `kn-direct/1`, joins the two ends of the tunnel. It is QUIC, with the same `[flow][packet]` datagrams as `kn-media/1`. Both paths lead to the **same flows**: the authorisation, the socket to Kyber and the end of the session are today's. Closing a flow closes it on both.

### Why not QUIC migration inside Kyber

QUIC can change address along the way, and Kyber 0.30 allows it (quinn 0.11.9, default setting). But it has only one path at a time: when the address changes, it forgets its round trip, its send window and its packet size, and starts again cautiously, in the middle of the picture. Kyber would also have to be modified in every app.

Measured on 29 December 2026 over loopback, with simulated delays: QUIC set up like Kyber's, 60 pictures per second in datagrams, moving from a relay at 20 or 45 ms (one way) to a direct path at 7 ms.

| When moving to direct | Longest stall | Pictures lost | Packets thought lost |
|---|---|---|---|
| Kyber migrates by itself | 48 to 87 ms | 0 to 2 | 0 to 180 |
| The tunnel changes, no precaution | 19 to 25 ms | 0 to 1 | 0 to 90 |
| **The tunnel changes, packets put back in order** | **21 to 28 ms** | **0** | **0** |

At 60 pictures per second, one arrives every 17 ms: 21 to 28 ms cannot be seen. The machine was busy and there was only one kind of traffic: the step 2 bench will tell how it behaves with a real Station. With 0.2% of random losses, the measurement could not separate them: this QUIC runs out of breath even before the change. A direct path that loses more than the relay is therefore worthless, even if shorter.

## Finding each other

1. **The address seen from outside.** The app and the Station each already have a UDP socket open to the relay. The relay tells them the address and port it sees (`observed`), and again if they change. The direct channel uses the **same socket**: the opening in the router already exists.
2. **IPv6.** A second socket, with the device's public address. Nothing to ask the relay.
3. **The exchange.** The app gives its addresses to Admin (`POST /api/stream/direct`) over `admin_tls`: encrypted end to end, Admin's certificate pinned, the device's account checked. Admin answers with its own and a secret for this session. The relay carries this exchange without being able to read or change it.
4. **The probes.** Both ends send each other small packets signed with that secret, at the same time: each one opens its router to the other. A probe from an unexpected port, but correctly signed, gives one more address to try.
5. **The channel.** A pair of addresses that answers both ways gets `kn-direct/1`. The Station presents its usual identity, the one the app knows; the app proves that it holds the secret from step 3, with a proof valid for this TLS connection only.

Limits: 8 addresses per side, one probe every 50 ms per address, 3 seconds in all. Then another try after 30 seconds, 2 minutes, then every 10 minutes; at once if either address changes.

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

## Changing path

**To direct.** It must be *proven* better, not merely open:

- for 1.5 seconds, the same echoes go through both paths, end to end;
- the round trip must be at least 2 ms shorter, with no more losses;
- Kyber's packets must fit. When the direct connection is allowed, the tunnel therefore limits these packets to 1350 bytes from the start of the session, on both paths. A packet that does not fit goes through the relay.

Each end then moves what it sends to the direct path and marks the end on the relay. The other keeps the first direct packets until that mark, 60 ms at most: they are put back in order. The picture is never sent twice: a limited uplink could not carry it.

**To the relay.** Its connection stays open for the whole session.

- **Doubt**: with no news from the direct path for 100 ms (or three round trips), the end sends again through the relay whatever was not confirmed, and sends on both paths. Kyber discards the duplicates.
- **Return**: if the direct path answers again within a second, the doubt is lifted. Otherwise it is closed, and the search starts again later. After three failures in ten minutes, the session stays on the relay.
- The relay also takes over when it becomes clearly better again (10 ms, for 2 seconds).

**What is true of a failure.** A path that dies without warning is only discovered by its silence. In the same measurement, a 100 ms gap stalls the picture for about 130 ms; thanks to the resending, no picture is lost at 20 Mbit/s, two at 60 Mbit/s. Doing better would mean sending the picture twice all the time. A planned end (setting turned off, relay better) has no stall.

**The relay restarts.** The picture goes on over the direct path, whereas it stops today. The app's sign of life also goes through `kn-direct/1` until the relay is back. A KyberNow account then lasts only until its token ends (2 minutes): only the relay can renew it.

**Change of network** (Wi-Fi to 4G): the relay follows first, then the search starts again from the new address.

## Messages

| Message | Direction | Fields |
|---|---|---|
| `hello.observe` | app, Station → relay | true: wants to know its address |
| `observed` | relay → app, Station | `ip`, `port`; after `welcome`, then at each change; never on the TCP fallback |
| `open_flow`, `to: "tunnel"` | app → relay → Station | service flow: echoes through the relay and end mark; Admin answers, nothing reaches Kyber |
| `access_check` | relay → Station | `account`, or all: a right or an account has changed |
| `GET /api/stream/info`, `direct` | Station → app | `{"allowed": bool, "reason": null\|"off"\|"guest"\|"relay"}` |
| `POST /api/stream/direct` | app → Station, over `admin_tls` | `v`, `addresses`; answer: `id`, `secret`, `addresses`, `expires` |
| `DELETE /api/stream/direct` | app → Station | the session goes back to the relay |
| `direct_hello`, `direct_ready`, `direct_use` | first stream of `kn-direct/1` | the app's search and proof; ready; which way to send from now on |

Refusals of `POST /api/stream/direct`: `403 direct_off` (not allowed in Admin), `403 not_authorized` (guest, no session, token from before a change of rights), `403 relay_forbidden` (not through an app's tunnel), `409 relay` (no address to exchange), `429 too_many` (two requests within two seconds).

Settings: `[relay] direct` in `kyber-admin.toml`, `PUT /api/relay {"direct"}`, and `PUT /api/computer/away {"direct"}` for a trusted device ([droits.en.md](droits.en.md)).

### Between versions

An unknown message or field is already ignored. All three must be on 0.90:

| Missing | What happens |
|---|---|
| Relay 0.13.5, or someone's own relay not updated | no `observed`: `reason: "relay"`, the app looks for nothing |
| Station 0.13.5 | no `direct` in `info`: the app looks for nothing and the setting says why |
| App 0.13.5 | it asks for nothing, the Station sends nothing |

A relay hosted by someone can do it as soon as it is updated, on the same UDP port. If it is reached over TCP, there is no address to tell: everything goes through it.

## Security

- **Encryption**: the picture stays encrypted by Kyber end to end, as today. `kn-direct/1` adds TLS 1.3: the app checks the Station's identity, the Station checks the app's proof.
- **Who may use it**: only a device whose session is already authorised to reach Kyber (`grant_device`), including a still-open invitation. Never a guest, a friend or a browser. Admin checks again on request and at each sign of life.
- **What the channel carries**: this session's flows to Kyber, those to the PlayStation consoles the Station already allows through the relay, and Admin with the same guard. Not the rest of the network.
- **End of access**: device removed, account blocked in Admin, session ended, “Access away from home” turned off, computer lent: all already go through `revoke_where`, which closes the flow and therefore both paths, at once. If a right or an account changes on the relay, the relay warns the Station (`access_check`): the direct path closes at once and only reopens with a fresh token.
- **Silent Station**: outside a search in progress, its socket answers no one but the relay. During the search, a packet without a valid signature is dropped without an answer, and QUIC is only open to an address already proven.
- **Accepted addresses**: public only. Never a local, private, broadcast or reserved address: the app cannot make the Station write to its own network.
- **Secret**: drawn for each search, kept in memory, expiring with it. A replayed or outdated probe is refused.
- **Relay**: it learns nothing new, it already sees both addresses. If it gave a false one, the search would fail and the session would stay with it.
- **IP addresses**: exchanged only between this session's two devices, kept in memory, erased at the end. No log, no statistics, no help file: these say “IPv4” or “IPv6”. A test checks it.

## Settings and texts

Those of the mockups ([REGLAGES.md](refonte-0.90/REGLAGES.md), [SESSION.md](refonte-0.90/SESSION.md), in French).

| Where | What |
|---|---|
| Link, computer settings, Connection | path in use today: “Direct, on your network”, “Direct, over the internet”, “Via the relay” |
| | “Direct connection away from home”, off; greyed out if Admin does not allow it, with the reason |
| | “Your guests”: “They always go through the relay.” |
| Session, under the name and in the statistics | “Direct connection” or “Via the relay” |
| Session, statistics | the switch, taking effect at once; “This network doesn't allow it: the session stays on the relay.” |
| Notices, once per session each | “Direct connection: the picture arrives {n} ms sooner.”; “The session goes through the relay, without interruption.” |
| Admin, access away from home | “Direct connection”, under “Access away from home” |

- **{n}** is measured: the median picture latency over the 2 seconds before, minus that of the 2 seconds after. Below 1 ms, the notice stays silent and only the path line changes.
- The notice waits for another notice to end, and never appears during the first pictures.
- No notice for a search or a failure: the session is fine, there is nothing to say.
- In the core, `RouteTransport` gains `direct_away` (“Direct connection”, code 3 of the bridges). `direct` remains the local network: automatic bitrate, PyroWave and the Auto profile still tell “at home” from “away from home”.

## PlayStation consoles

A game reached through a Station takes the direct connection too: its packets already go through the same tunnel flows. The authorisation remains that of the consoles (`grant_console`), separate from Kyber's: one can end without the other, and a device added by an invitation still has no access to them. The channel closes when neither is left. Opening the console session, over TCP, stays on the relay.

## Web client

**Away from home, it stays on the relay.** On the computer's network, it already reaches it without one. A page can neither share the tunnel's socket nor send the probes. WebTransport, which Kyber can serve, needs a Station reachable from the internet, so an open port. That leaves WebRTC, which can cross routers: it would have to be added to the Station next to Kyber, for a second picture path. To be studied separately, not in 0.90.

## What is not in it

- Kyber's TCP control (`kyber_tcp`): through the relay. Picture, sound, keyboard, mouse and controllers take the direct path.
- Returning to the local network mid-session, when coming home: at the next connection.

## Bench

Two levels, the same cases:

1. **In the tests** (`server/relay/tunnel`): a NAT simulated in memory (same port or one port per destination; filter that is open, per address, per address and port), delays, losses, UDP blocked. Fast, run at each change.
2. **In the Linux VM**: network namespaces, real NAT rules and `netem`, local relay, real test Station.

| Case | Expected |
|---|---|
| Two ordinary routers; double NAT; IPv6 only | direct |
| One port per destination on one side, then both | relay, or direct if the filter allows it; relay |
| UDP blocked on one side; relay 0.13.5; Station 0.13.5; app 0.13.5 | relay, as today |
| Losses of 0.5 and 2%, 20 ms jitter | no going back and forth |
| Direct path cut, then restored | relay without ending the session, then direct |
| Wi-Fi to 4G; relay restarted | session kept |
| Device removed, account blocked, switches turned off, in a direct session | direct closed in under a second |

Measured: share of successes per case, time before direct, round trip and picture latency before and after, longest stall, pictures lost, amount sent twice, processor at both ends.

### Measured on the simulated network (29 December 2026)

`cargo test --test direct` in `server/relay`: the real relay, the Station's agent and the apps' tunnel, 60 pictures per second (12 Mbit/s), a 48 ms round trip through the relay and 14 directly.

| Case | Path | Longest stall | Pictures lost |
|---|---|---|---|
| Two ordinary routers, double NAT, IPv6 only, phone to an open router | direct in 2 s | 20 to 36 ms | 0 |
| Phone to a strict router, two phones, longer direct path, lossy direct path | relay | today's | 0 |
| Direct path cut dead | relay, then direct again | 118 to 142 ms | 0 |
| Intended return to the relay | relay | 37 ms | 0 |
| Relay restarted in a direct session | direct | 19 ms | 0 |
| Change of network | relay, then direct | 870 ms | 49 |
| Access removed | none | closed in 12 ms | |

On a change of network, the picture waits for the relay to find the device at its new address, as today: the direct path changes nothing there.

## Steps

Three PRs to `refonte-0.90`, each usable alone and with nothing visible before the last:

1. **Relay and Station**: `observed`, service flow, agent, authorisation in Admin, simulated NAT.
2. **Core**: search, measurement, moving and returning, path announced, VM bench.
3. **Texts, settings, display**: French and English catalogues, bridges for every app, complete use in Link for Mac.
