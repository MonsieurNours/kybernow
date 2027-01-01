# The KyberNow relay: sharing and connecting away from home

English · [Français](relais.md)

The relay carries KyberNow over the internet when the device is not on the computer's network. It does two things:

- **Sharing away from home** (KyberNow Share, [kybernow-share.en.md](kybernow-share.en.md)): the guest types the same six-digit code, opens the link or scans the QR code, wherever they are. The host **accepts each guest** who comes from the internet. On the same network nothing changes: no approval needed.
- **Connecting to your own computer away from home**: your paired devices open the computer through the relay when they cannot find it on the network. Admin setting “Access away from home”, **off at first**.

This document is the common contract of the relay, Admin, the Rust core, the Link apps and the web client: the names it gives are final. The visible texts are in [link-ui.en.md](link-ui.en.md) (“Sharing” section, “Away from home”).

## In short

- The public relay is `share.kybernow.app`, at the author's home. **A single public port, 443, over TCP and UDP** (the router forwards it to the machine's 8443). A relay address without a port means 443, and links never write `:443`; a relay installed elsewhere can carry its port (`relay.example.org:9443`). It is open to every Station, with no bitrate cap. Anyone can install their own (Docker image, [server/relay/README.en.md](../server/relay/README.en.md)); the Station picks its relay in Admin.
- The relay does not see what the apps exchange with the Station: they talk to Admin over TLS **end to end** (Admin's certificate pinned), and to Kyber with its fingerprint. It sees addresses, bitrates and share codes. The **browser** too, since 0.11.8: it opens the Station at `https://<id>.station.share.kybernow.app`, whose certificate and key are on the Station, and the relay passes TLS through without decrypting it (“Browser encrypted end to end”, below). With an older Station or relay, the browser goes through `https://<id>.share.kybernow.app`, which the relay decrypts to forward it.
- Kyber is not modified. The apps do not have to change kyclient: the core opens a tunnel and gives kyclient an address on the device's loopback (`127.0.0.1:L`, over TCP and UDP on the same number).
- Cost: one more round trip through the relay (close to nothing when the relay sits in the same house as the computer, 5 to 20 ms within France otherwise), under half a millisecond of processing, about thirty bytes per packet.

## The pieces

| Piece | Where | Role |
|---|---|---|
| Relay server | `server/relay` (Linux, Docker) | Receives Stations and devices, forwards the flows, reserves codes, serves the web page and the browser |
| Tunnel | `server/relay/tunnel` (crate `kybernow-tunnel`) | Messages, frames, Station identifier, QUIC and TLS transports, UDP flows; shared by the relay, Admin and the core |
| Station agent | Admin (`relay.rs`) | Holds the connection to the relay, serves in its own process what arrives through the relay, reaches Kyber through the local network address |
| Apps' tunnel | core (`apps/core/src/relay.rs`) | Opens the tunnel to a Station, exposes Admin and Kyber on the loopback |

## The tunnel

### Connections

Each end (the Station, an app) opens to the relay, on its port (443 for the public relay):

| Connection | Transport | ALPN | Content |
|---|---|---|---|
| Control | QUIC (UDP) | `kn-ctl/1` | The messages (first bidirectional stream), then one bidirectional QUIC stream per relayed TCP connection |
| Picture | QUIC (UDP) | `kn-media/1` | The relayed UDP packets, as QUIC datagrams |
| Fallback | TLS 1.3 over TCP | `kn-tcp/1` | Everything at once, multiplexed with yamux, when UDP does not get through |

- Name presented (SNI): the relay's name (`share.kybernow.app`). The relay presents its certificate; the apps and the Station check it against the web's usual authorities (`webpki-roots`), or by its fingerprint when the relay's address carries one (a relay installed at home, self-signed certificate): `relay.example.org:9443#sha256:ab:cd:…` (SHA-256 of the certificate, same form as Admin's fingerprint; the name is then not checked).
- QUIC: initial MTU 1280 bytes, discovery up to 1472. Keep-alive every 10 s for the Station, 5 s for an app; cut after 30 s without news.
- `kn-ctl/1` keeps the usual congestion control (Cubic). `kn-media/1` has a **permissive** controller: a very large window, no pacing, losses ignored; the datagram send queue is bounded (the oldest are dropped). Rate is controlled inside, end to end: Kyber's QUIC connection, and the app's automatic bitrate ([debit-automatique.en.md](debit-automatique.en.md)), which sees the round trip and losses through the tunnel.
- Order: `kn-ctl/1` first; `kn-media/1` after the `welcome` answer. If QUIC does not answer within 3 s, the end switches to the `kn-tcp/1` fallback, and retries QUIC every 5 minutes. The fallback shows (“Via the relay (TCP)”): fine for watching, less so for playing.

### Who is who

- **Station**: an Ed25519 key created by Admin on first use (`<data folder>/relay/station.key`, a folder protected like the rest of the data), and a self-signed certificate, presented as a **client certificate** on all three connections. **Station identifier**: the first 16 bytes of the SHA-256 of its public key (SPKI, DER), in lowercase base32 without padding (RFC 4648 alphabet `a-z2-7`), i.e. 26 characters, usable as a DNS label (`<id>.share.kybernow.app`). A reinstall that keeps the data keeps the identifier; a clean reinstall gives a new one.
- **App**: no certificate. It draws a **token** (32 random bytes, hexadecimal) for each tunnel and keeps it across reconnections. **Client identifier**: the first 10 bytes of the SHA-256 of `kn-client/1` followed by the token, in lowercase base32 (16 characters). The relay computes it and gives it to the Station: the same client keeps the same identifier after a reconnection, and nobody can take someone else's without their token. A new connection with the same identifier replaces the old one.
- **Browser**: the relay gives a random identifier to each TCP connection (16 characters).

### Frames and messages

A frame: a 4-byte length (big-endian, 65,536 at most), then a UTF-8 JSON object whose `t` field gives the type. An unknown type is ignored, so is an unknown field: we add without breaking. `hello.v` gives the protocol version (1); the relay answers with its own in `welcome.v`, or `error {code: "version"}` and closes.

The connecting end opens the first bidirectional stream of `kn-ctl/1` (or the first yamux stream): that is the message stream. `req` is a number chosen by the requester and returned in the answer.

| Message | Direction | Fields |
|---|---|---|
| `hello` | Station → relay | `v`, `role: "station"`, `version` (Admin), `admin_fp` (Admin's fingerprint), `sig` (the Station's signature over `admin_fp`, below), `codes` (codes to keep, after a reconnection); since 0.11.8: `browser_tls` (true: the Station serves `browser_tls` streams) and `tls_ready` (true: it holds a valid certificate for `<id>.<tls_zone>`) |
| `hello` | app → relay | `v`, `role: "client"`, `station` (identifier, or absent for a connection used only for `status`), `token`; since 0.11.11: `device` (`{key, sig, name}`: the device's Ed25519 key, signature over `kn-appareil/1`, the relay's host and the token, separated by newlines; for a relay with approved devices, [relais-prive-et-sso.en.md](relais-prive-et-sso.en.md), 3), `share_code` (a share's guest: the code that let it in) |
| `welcome` | relay → end | `v`, `id` (the Station's identifier, or the client's), `relay` (relay version); for an app: `online` (is the Station there); for the Station: `codes` (those from `hello` the relay kept; the others must be reserved again) |
| `error` | relay → end | `req` (when it is an answer), `code`: `version`, `bad_request`, `unknown_station`, `too_many`, `banned`, `replaced`, `no_code`, `not_bound`, `no_accounts`, `enroll_refused`, `approval_pending`, `approval_denied` (relay with approved devices; `message`: the device code); optional `message` (logs, never shown as is) After a refusal at the start (`hello`), the relay keeps the connection until the end has read it and hangs up, 2 s at most. |
| `reserve` | Station → relay | `req`, `preferred` (wanted code, optional) |
| `reserved` | relay → Station | `req`, `code` (the wanted code if free, otherwise another) |
| `release` | Station → relay | `code` |
| `open_flow` | app → relay | `req`, `key` (the app's flow number, stable while its listening point lives), and `holder`: whose flow this is (“A flow says whose it is”); 0.90: `to: "tunnel"`, to the Station's tunnel itself (echoes and marks of the direct connection), outside the count of four flows |
| `flow_open` | relay → Station | `flow`, `client`, `key`, `ip` (the client's public address), and `holder` as the app wrote it |
| `flow_accept` / `flow_refuse` | Station → relay | `flow`, and `direct` if this flow may take the direct connection; `reason` for a refusal |
| `flow_ready` / `flow_refused` | relay → app | `req`, `flow`, `direct` as the Station said it; `reason` for a refusal |
| `flow_close` | both ways | `flow` (the receiver's flow number) |
| `client_gone` | relay → Station | `client` (no connection left from that client) |
| `station` | relay → app | `online` (the Station leaves or comes back) |
| `stats` | relay → app | `rtt_station_ms` (relay ↔ Station round trip), every 5 s |
| `status` | app → relay | `req`, `stations` (identifiers, 16 at most) |
| `presence` | relay → app | `req`, `online` (one boolean per identifier) |
| `ping` / `pong` | both ways | `n`; keep-alive and measurement over the TCP fallback |
| `attach_request` / `attach_code` | Station → relay / relay → Station | KyberNow accounts: attach code (docs/comptes.en.md, “Attaching and devices on the relay”) |
| `attach_status`, `detach` | Station → relay | Where attaching stands; detached in Admin |
| `tls_zone` | relay → Station | `zone` (`station.share.kybernow.app`), right after `welcome`: the relay passes the TLS of names `<id>.<zone>` through to the Station (0.11.8; never sent by an older relay, nor with passthrough off) |
| `admin_status` | Station → relay | `admin_lan`, `remote_admin` (docs/comptes.en.md, “Admin from KyberNow Share”) and, since 0.11.8, `tls_ready`; on each change |
| `admin_status`, `screen` field | Station → relay | 0.90, the screen in a browser: `open` (`ready`, otherwise `off`, `suspended`, `no_certificate`, `no_key`), `state` (`free`, `busy`, `lent`), `since`, `until`, `accounts` (the accounts that have a key; the relay only tells each person whether they have one); never who is using it. Absent: a Station that doesn't open its screen in a browser |
| `screen_renew` / `screen_renewed` | Station → relay / answer | 0.90: `sessions` (`id`, `account`, `browser`), every 30 s; answer: for each `id`, a “continue” screen token, or nothing (the session ends; `why` is `signed_out` when the relay session is what ended). The token carries the end time of the rights that have one (`ends`). `error` (`other`, `too_many`, `no_accounts`): no answer, to ask again. 64 sessions at most per request |
| `screen_check` | relay → Station | 0.90: the answer for an ongoing session would change (`account`, or all): ask again right away |
| `screen_opened` | Station → relay | 0.90: a screen session opens (`id`, `account`, `browser`), for the log |
| `people` / `people_list` | Station → relay / answer | 0.90: who has a screen right on this computer (`account`, `name`, empty for an account without a name), to give a key to someone who has never come; 150 at most. `partial`: others have access without being named (a team the owner isn't in, or more than 300 people to read). Two people whose names read the same, accents and letters from other alphabets included, each get their mark (“Ana · 8IGY”), which the computer's and the team's pages show too. 6 per minute; `screen_renew` and `screen_opened`, together, 60 per minute, apart from the attaching requests |
| `observed` | relay → Station, app | 0.90, to whoever asked for it (`hello.observe`), over QUIC only: `ip`, `port`, the address the relay sees; after `welcome`, then at each change ([connexion-directe.en.md](connexion-directe.en.md)) |
| `access_check` | relay → Station | 0.90: a right, a device or an account has changed (`account`, or all; `at`: the relay's time): its direct connection closes, and only reopens with a token issued since |
| `attached` / `detached` | relay → Station | Attached (relay, account, owner, keys); detached in the console |
| `enroll` | Station → relay | KyberNow accounts, batch 5: enrollment (silent installation) with an organization token; answer `attached` (with `req`) or `error` `enroll_refused` (reason in `message`) / `no_accounts` (docs/comptes.en.md, “People, rights and organizations” and “Installers”) |

**Signature**: `sig` is the Ed25519 signature, by the Station's key, of the text `kybernow-relay/1 admin_fp ` followed by `admin_fp`, in base64. The public key is the client certificate's: the relay hands it back (`station_key`, SPKI DER, base64) with the code, and any device that knows the Station's identifier checks that the key matches it and that the signature holds.

### Relayed TCP connections

- The app opens a bidirectional stream on `kn-ctl/1` (after `welcome`), writes a frame `{"t":"open","service":"admin_tls"|"kyber_tcp"}`, then its bytes.
- The relay opens a stream on the Station's connection and first writes the **header**, a frame only the relay writes (an app cannot forge it): `{"t":"stream","v":1,"kind":…,"client":"<id>","ip":"<public address>","host":null|"<requested name>"}`. Then it copies both ways; closing one side closes the other (half-close), a reset resets both.
- `kind`: `admin_tls` (an app to Admin, TLS end to end), `browser_tls` (a browser, or the certificate authority, to Admin: TLS as is from the first byte, `host` = the presented name; only to a Station that announced it, “Browser encrypted end to end”), `admin_http` (a browser, decrypted by the relay, plain HTTP/1.1 inside the tunnel, `host` = the requested name), `kyber_tcp` (kyclient to Kyber: HTTPS control, WebSocket).
- Station absent: the relay resets the app's stream.

### Relayed UDP packets

- Opening: the app sends `open_flow {req, key}`; the relay passes `flow_open` to the Station; Admin accepts (authorised client, see “Admin's guard”) or refuses; the app receives `flow_ready {req, flow}` or `flow_refused`. Each end has its own flow numbers; the relay translates them.
- **A flow says whose it is** (0.90). One app can hold two accesses at once: its session, and an extra display of that computer. Admin gives it a name with each access (`holder` in the answer to `prepare`, and in `kyber` for an extra display, a share or a loan); the app writes it in `open_flow` and when opening `kyber_tcp`, and the relay passes it on in `flow_open` and in the `stream` header.
  - It is only valid for that relay client, and does not change when Admin restarts. The relay learns nothing from it: neither account nor device. At most 64 letters, digits, `-` or `_`, otherwise `bad_request`.
  - A named holder that has lost its access: the flow is refused, never given to another. When an access is removed, only its flows close.
  - Without a name (an older app, Station or relay): the flow stays with its previous holder, otherwise it goes to the latest.
- Datagram on `kn-media/1`: `[flow number, QUIC variable-length integer][UDP packet]`.
- **Size rule**: a packet that does not fit in a datagram (`max_datagram_size`) goes, if it is 1200 bytes or less, into a backup unidirectional stream of `kn-media/1` (one packet per stream, same form); larger, it is dropped (Kyber's MTU discovery comes back down on its own). At most 64 backup packets wait to leave on a connection (2 s each); beyond that, the packet is lost, as with UDP.
- The `kn-media/1` connection starts with a unidirectional stream opened by the connecting end, a frame `{"t":"media"}` (Station, recognised by its certificate) or `{"t":"media","token":"…"}` (app).
- On the Station side, the agent holds for each flow a UDP socket to Kyber, kept for 25 s after a cut: a client that comes back with the same identifier and the same `key` gets the same socket, and Kyber sees no new connection.

### TCP fallback (`kn-tcp/1`)

TLS 1.3 over TCP (the same port), ALPN `kn-tcp/1`, client certificate for the Station; yamux on top (the connecting end is the yamux client). First stream: the messages (as on `kn-ctl/1`). Second stream, opened by the connecting end after `welcome`: the datagrams, a `{"t":"media"…}` frame as above then records `[length of the rest, 2 bytes big-endian][flow number][UDP packet]`. Other streams: the relayed TCP connections, as over QUIC. A Station on the fallback and an app on QUIC (or the reverse) talk normally.

### Reconnection

- The Station is connected to the relay only when a share is open or “Access away from home” is on. Attempts after 1, 2, 4, 8, 16 then 30 s (±20%). At each reconnection: `hello` with the current codes; the relay keeps a departed Station's codes for 120 s.
- QUIC follows address changes (Wi-Fi to 4G) without reconnecting.
- One connection per Station: the last one wins, the old one receives `error {code: "replaced"}`.

## The relay on the web

On TCP, the relay looks at the start of each TLS connection:

- ALPN `kn-tcp/1`: the tunnel's fallback;
- name `share.kybernow.app`: its pages;
- name `<id>.station.share.kybernow.app`: the browser to Station `<id>`, **without decrypting** (TLS passes as is to the Station, “Browser encrypted end to end”);
- name `<id>.share.kybernow.app`: the browser to Station `<id>`, decrypted by the relay (Stations and links from before 0.11.8);
- any other name: connection closed.

| Address | Answer |
|---|---|
| `GET /` | KyberNow Share presentation and code entry (French or English depending on the browser, or `?lang=fr` / `?lang=en`); the form sends `/j?code=…` |
| `GET /j/{code}` | Redirects (302) to `https://<id>.share.kybernow.app/link/?join=<code>` (with `:<port>` when the relay's announced public port is not 443); unknown code, or Station absent: a page that says so |
| `GET /v1/codes/{code}` | `200 {"station":"<id>","station_key":"<SPKI base64>","admin_fp":"sha256:…","sig":"<base64>","online":true}`; `online:false`: Station gone for less than 120 s, the other fields empty; `404 {"error":"unknown_code"}`; `400 {"error":"bad_request"}`; `429 {"error":"too_many","retry_after":<s>}` with `Retry-After` |
| `GET /privacy` | What the relay sees and keeps (French or English) |
| `GET /assets/<file>?v=<version>` | The page's stylesheet, fonts, logo and favicon, embedded in the binary; kept for a year (`immutable`, the address carries the version); unknown file: the “not found” page |
| `GET /v1/health` | `200 {"ok":true,"version":"…"}`; the iPhone and iPad apps call it before opening the tunnel (wakes the cellular radio) |
| `POST /v1/journal`, `GET /v1/journal/{id}`, `GET /v1/journal/{id}/state`, `DELETE /v1/journal/{id}`, `GET /journal/{id}` | Dropping an encrypted log, and its page (“Dropping a log”) |
| `https://<id>.share…/*` | HTTP/1.1 proxy to the Station's Admin (WebSocket included); Station absent: “computer unreachable” page (503) |

The relay's public pages have no cookie, no audience measurement and no script (except the home page, for the six boxes of the code, and a log's page, see “Dropping a log”), and load nothing from another site: content policy `default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'`. They never write the relay's address (relative paths): the same page serves on the relay's listening port and on its public port (`https://share.kybernow.app`, without a port at 443). Details: [server/relay/README.en.md](../server/relay/README.en.md#the-pages).

Proxy: `Host` passed as is, `X-Forwarded-For` and `Forwarded` removed (the browser's address travels in the stream header), `Domain=` removed from every `Set-Cookie`. One origin per Station: one Station's code never reads another's cookies.

Codes: the relay **reserves codes**, unique across all the Stations connected to it. Four codes at most per Station: the share's, the loan's and the invitations' (two at most). The relay's logs never contain a code.

## Browser encrypted end to end (0.11.8)

Decided with the author on 27/11/2026 (audit, STWIN-17). Up to 0.11.7, the browser (“Remote Admin”, the guests' web client) goes through `https://<id>.share.kybernow.app`: the relay presents its `*.share.kybernow.app` wildcard certificate, decrypts, and forwards plain HTTP inside the tunnel (`admin_http`). It can therefore read everything, Admin's session cookie included. Since 0.11.8, the relay **passes TLS through by the presented name** (SNI) all the way to the Station, which holds its own key and its own certificate.

### The name: a zone the relay's certificate does not cover

- The browser opens the Station at **`https://<id>.<tls_zone>`**, `tls_zone` being `station.<relay domain>`: `https://<id>.station.share.kybernow.app` for the public relay.
- Why not `<id>.share.kybernow.app`: the relay keeps its `*.share.kybernow.app` wildcard certificate for 0.11.7 Stations; it is valid for all those names, and a relay holding it could get in the middle without the browser noticing anything. A wildcard certificate only covers one label: `*.share.kybernow.app` is not valid for `<id>.station.share.kybernow.app`. The relay holds **no key valid** for the new zone, and never asks for a certificate for it.
- DNS: the `*.share.kybernow.app` wildcard already answers for `<id>.station.share.kybernow.app` (RFC 4592, as long as `station.share.kybernow.app` has no record of its own); an explicit `*.station.share.kybernow.app` to the same machine is clearer (deployment, below).
- The relay only announces the zone (`tls_zone` message, right after `welcome`) if its public port is 443 (the certificate authority only validates on 443) and `tls_zone` is not empty in its configuration (`tls_zone = ""` turns the passthrough off).

### The Station's certificate: ACME, TLS-ALPN-01 challenge, relayed as is

- Admin draws an ECDSA P-256 key that **never leaves the Station** (`<data>/relay/tls/cert.pem`, key and chain together, restricted to SYSTEM and Administrators on Windows, to its own account on Mac and Linux), a new one for each certificate,, and asks Let's Encrypt for a certificate for `<id>.<tls_zone>` (ACME, RFC 8555), with its own ACME account (`<data>/relay/tls/account.key`). `KYBERNOW_ACME_DIRECTORY` replaces the directory (tests, Let's Encrypt “staging”).
- **TLS-ALPN-01** challenge (RFC 8737): the authority opens a TLS connection to `<id>.<tls_zone>:443` with the `acme-tls/1` ALPN. The relay passes it through like a browser's (`browser_tls` stream); Admin answers with the challenge certificate (critical `acmeIdentifier` extension: the SHA-256 of the key authorization). The relay needs to know nothing about ACME, and cannot answer in the Station's place: it does not know the key of the Station's ACME account.
- Why not HTTP-01: it would need port 80, which the public relay does not open, and the relay would serve the answer itself. Why not DNS-01: the relay would have to write into DNS for each Station, with its API token.
- When: agent joined with `tls_zone`, and a need from the browser: “Remote Admin” on, or a share, a loan code or an invitation open. Renewal when less than a third of the validity remains. The certificate request (CSR) has no distinguished name, the name is only in subjectAltName: up to 0.12.7, rcgen put the CN “rcgen self signed cert” there and Let's Encrypt refused finalization (`rejectedIdentifier`, feedback of 17/12/2026). Failure: new attempt after 5 min, 15 min, 1 h, 4 h, then every 24 h, or after the authority's `Retry-After`. One attempt at a time.
- Admin keeps the serial numbers of the certificates it obtained (`<data>/relay/tls/issued.json`) and tells the relay `tls_ready` (in `hello` and `admin_status`) when it holds a valid certificate for the current name.

### What the relay does

- Over TCP, it reads the `ClientHello` without answering. Name `<id>.<tls_zone>`: if Station `<id>` is connected and announced `browser_tls`, it opens a `browser_tls` stream to it (header as for `admin_http`, `host` = the name) and copies the bytes as they are, `ClientHello` included, both ways, cut after 5 minutes without a byte (like `admin_tls`). Otherwise (Station away, or older than 0.11.8), it closes: it has no certificate to show a page with.
- Links: when the Station is connected with `tls_ready`, `/j/<code>`, “Open Admin” (`/compte/admin`) and the console lead to `https://<id>.<tls_zone>`; otherwise to `https://<id>.share.kybernow.app`, as before. `/compte/ouvrir-admin` accepts both as this Station's `retour`.
- `<id>.share.kybernow.app` is still served as before (`admin_http`), for 0.11.7 Stations and links already handed out.

### What Admin does

- A `browser_tls` stream: TLS with the Station's key (ALPN `http/1.1`, or `acme-tls/1` during a challenge only), then the same HTTP as `admin_http`, with the route `Via { kind: browser_tls }`: same guard, same rules for guests and for “Remote Admin”. No valid certificate: connection closed.
- **No going back**: as soon as the Station has held an end-to-end certificate with this relay (`[relay] e2e = "<relay>"` in `kyber-admin.toml`), “Remote Admin” no longer goes through `admin_http`: the start, the return and the sessions are refused there (`403 {"code":"remote_admin_e2e"}`), and remote sessions already opened through `admin_http` are closed at that moment. A relay that would stop announcing `tls_zone` (rolled back, or wanting to see) therefore does not reopen the decrypted path. Changing relay clears that mark; turning “Remote Admin” on again on site does too (the host's explicit consent, if their relay really no longer passes TLS through).
- Guests (web client, `/link/`) go through both names: the relay picks the encrypted path as soon as it is ready.
- **Watching the public logs**: once a day, as long as the Station has an end-to-end certificate, Admin asks `crt.sh` for the certificates issued for its name (Certificate Transparency: every authority browsers trust must publish what it issues). A serial number the Station did not obtain itself: a warning line in the feed, `remote_tls.foreign` in `GET /api/relay`, and “Remote Admin” suspended until the host turns it on again on site. `crt.sh` unreachable: nothing changes, try again the next day.
- `GET /api/relay` gains `remote_tls`: `{"state":"off"|"pending"|"ready"|"error"|"unsupported"|"lost","name":"<id>.station.share.kybernow.app"|null,"until":<Unix seconds>|null,"reason":null|"<text>","foreign":false}`. `unsupported`: relay older than 0.11.8, or passthrough off; `lost`: the relay no longer announces the zone although the Station has already been end to end with it (“Remote Admin” suspended).

### Compatibility

| Station | Relay | Browser |
|---|---|---|
| 0.11.7 | 0.11.7 or 0.11.8 | `<id>.share…`, decrypted by the relay, as before (the Station does not announce `browser_tls`: the relay never sends it a `browser_tls` stream, and closes `<id>.station…`) |
| 0.11.8 | 0.11.7 | `<id>.share…`, as before (no `tls_zone` message: no certificate requested, “Remote Admin” works as in 0.11.7) |
| 0.11.8 | 0.11.8 | `<id>.station…`, end to end as soon as the certificate is there; `<id>.share…` meanwhile, and for guests holding an old link |

The added fields (`browser_tls`, `tls_ready`) and the `tls_zone` message are ignored by versions that do not know them.

### What the relay still sees, and what it can still do

- It sees the presented name (so the Station's identifier), addresses, volumes and times, nothing of the content any more.
- To pass itself off as the Station, the domain's operator would have to get another certificate issued for `<id>.station…` (they hold the DNS, they can): that certificate would be published in the Certificate Transparency logs, the Station would see it and suspend “Remote Admin”. Browsers do not allow pinning a certificate: this is the best guarantee possible for a site opened in a browser.
- **Account tokens**: it is still the relay that signs the `via: "relay"` token (after the account's passkey, which it checks). End to end, it is no longer enough: the Station also asks for its remote Admin key, which it checks itself (“Remote Admin key”); a compromised relay can no longer open Admin on its own.
- The Certificate Transparency logs are public: every Station that got a certificate appears there, under its identifier (already present in its share links). The relay's `/privacy` page says so.

### Remote Admin key: the proof the relay cannot make (STWIN-17)

Implemented on 27/11/2026 (phase 2b of the audit), for Station 0.11.8: `server/admin/src/remote_keys.rs`, WebAuthn verification shared with the relay (`kybernow_tunnel::webauthn`).

**The problem.** End to end, the relay no longer sees Admin, but it alone signs the `via: "relay"` token that opens a remote session. A compromised relay (its signing key stolen, or its operator) could forge one: it would ask the Station for the start like a browser (`/api/login/kybernow/start`, through the encrypted path), sign a token for that `nonce`, and the session would open.

**The choice: a passkey registered on site with the Station.** The Station itself keeps the public key of passkeys created **for its end-to-end name** (`rp.id` = `<id>.station.share.kybernow.app`) and asks for one of them at every remote opening, **on top of** the relay's token. Both proofs remain needed: the token says the account and its rights (removed in the console, they no longer count); the key says it is the host, and the relay cannot produce it:

- the private key never leaves the host's authenticator (phone, computer, synced keychain);
- the public key reaches the Station during the **adding**, over a connection encrypted end to end all the way to it, authorised by a one-time code drawn **on site** (Admin opened on the network, never through the relay) and passed in the address fragment;
- what the authenticator signs carries the origin (`https://<id>.station…`) and the name's hash: a signature made for another site (the relay, `share.kybernow.app`) does not count, and the relay has no certificate for that name (getting one issued shows in the public logs, which the Station watches every day).

Set aside: the account's passkey, checked by the Station (its public key would come from the relay, which could hand over its own); a secret set on site in the browser (a cookie can't be set on the end-to-end name from the network, is wiped with the browser's data and doesn't follow the host from one device to another, whereas a passkey syncs); a confirmation on the computer (the host is away, nobody to confirm).

**Since 0.90** ([ouvrir-dans-le-navigateur.en.md](ouvrir-dans-le-navigateur.en.md), “The keys”), for these keys as for the screen ones:

- `POST /api/relay/keys {password, account?, usage?}`: Admin asks for its password again, and refuses (`409 at_a_distance`) while someone holds the keyboard remotely. `account`: who it is for; `usage`: `admin` (default) or `screen`, which needs an account.
- An added key only works once **confirmed**: `POST /api/relay/keys/{id}/confirm`, on site. The Station draws a six-digit code, shown on the device adding the key (`code` in the answer) and in Admin (`screen.keys[].code`), along with the person. Without confirmation, it is forgotten after 24 hours. A key identifier already known is refused (`403 invalid`).
- A key linked to an account opens Admin for that account only. An earlier key, without an account, keeps its role; `PUT /api/relay/keys/{id}/account {password, account}` links it.
- `GET /api/relay/people`, on site only (`403 network_only`): who a key can be added for, the owner and the people with a screen right, even if they never came; `partial`: the list may be incomplete.
- Detaching the computer makes the Admin keys, linked or not, unusable until a new link, on site (`detached` in `remote_keys`; `person`: whose key it is).
- One WebAuthn identifier per account for the screen: two people each have their own passkey on the same phone. Admin keeps the Station's, so a key still works after going back to the previous version; a phone that already holds one says so.
- Keys to confirm, screen keys and links to an account are in `<data>/relay/screen.json`; `remote-keys.json` keeps its shape.
- `POST /api/relay/screen/resume {password, certificates}` resumes a suspended opening, for the unknown certificates the page showed (`screen.certificates`); another one since: `409 changed`. `POST /api/relay/screen/block {account, browser, blocked, whole?}` blocks a browser, or the whole account (`whole`).

**Adding (on site).**

| Route | Content |
|---|---|
| `POST /api/relay/keys` | Admin session, on the network only (`403 network_only` through the relay, even with a remote session); `409 not_ready` without an end-to-end certificate. → `{"url":"https://<name>/api/login/key/add#code=<code>","expires":600}`: a 128-bit code, once, 10 minutes. The interface shows this link as a QR code (“Add a key”) |
| `GET /api/login/key/add` | The adding page, served by the Station **end to end only** (`browser_tls`, `Host` = its name); it removes the code from the address |
| `POST /api/login/key/add/options` | `{code}` → the options for `navigator.credentials.create()`: `rp.id` = the name, user “Admin · {computer}” (one identifier for the whole Station: adding again on the same authenticator replaces the key), ES256, Ed25519, RS256, user verification required, `residentKey: preferred`, no attestation, existing keys excluded |
| `POST /api/login/key/add` | `{code, client_data, attestation}` (base64url) → `{"ok":true,"name":"iPhone"}`; the key's name comes from the browser that adds it (iPhone, iPad, Android, Mac, Windows, Linux, Chromebook, otherwise “Browser”). Refusals: `410 expired`, `403 invalid`, `409 full` (10 keys), `403 wrong_path` |
| `DELETE /api/relay/keys/{id}` | Removes a key (Admin session, wherever it comes from: removing gives nothing away) → the relay view |
| `GET /api/relay` | `remote_keys: [{"id","name","added","used","current"}]` (`current`: valid for the current end-to-end name; a key added for another relay no longer works) |

**Remote opening (end to end).** The return of “Open Admin” (`/api/login/kybernow`, over `browser_tls`) checks the relay's token as before (Administer right, `via: "relay"`, `jti` = the browser's `nonce`, single use), then **does not** open the session: it returns the “Confirm with your key” page and sets `__Host-kyber_admin_key` (`Secure`, `HttpOnly`, `SameSite=Strict`, 2 minutes). `POST /api/login/key/options` → `{rpId, challenge, allowCredentials, userVerification: "required"}` (32-byte challenge drawn by the Station); `POST /api/login/key {id, client_data, authenticator, signature, user}` → the Station checks the origin, challenge, name, flags (user presence and verification), signature and counter, then opens the remote session (`__Host-kyber_admin_session`), writes the feed and tells the relay (`admin_opened`) as before. Without a key for that name: `403`, “No remote Admin key on this computer. Add one on site…”. An opening works once; 16 additions and 16 openings in progress at most.

**Relay guard.** `/api/login/key` and `/api/login/key/options`: like the “Open Admin” return (“Remote Admin” on, path allowed). `/api/login/key/add*`: end to end only, switch on or not (the host can add their key before turning it on). `/api/relay/keys*`: never through the relay without a remote session, and adding never through the relay at all.

**Pages.** Small pages served by Admin, in its language: an inline script, allowed by its hash only (`script-src 'sha256-…'`), requests to the Station only (`connect-src 'self'`), nothing from elsewhere.

**Compatibility.**

| Station | Relay | Remote opening |
|---|---|---|
| 0.11.7 | all | as before (relay token alone) |
| 0.11.8 | 0.11.7 (no end-to-end zone) | decrypted path, token alone: the relay already sees the whole session, a key would protect nothing there; Admin says so under the switch |
| 0.11.8 | 0.11.8 | end to end: token **and** key. A host who had “Remote Admin” on in 0.11.7 adds a key on site before using it from afar; the refusal page tells them |

The relay has nothing to change for the proof: it signs the same token, and its “Open {computer}'s Admin?” page announces the step when the return is end to end (“Then the computer will ask for its remote Admin key, added on site: the relay can't open Admin in your place.”).

**What is left to the relay.** Refusing to carry (denial of service), removing rights, seeing names, addresses and volumes. On the decrypted path (older Station or relay), everything, as before. Getting a fake certificate issued for a Station's name would let it sit in the middle of a session the host opened themselves: the public logs show it, and the Station then suspends “Remote Admin” (“What the relay still sees”).

### Deployment on the public relay (for the author to do)

1. DNS (Gandi): add `*.station.share` (A and AAAA, like `*.share`) to the same address. Check: `dig +short abc.station.share.kybernow.app`. If the `kybernow.app` zone has CAA records, they must allow `letsencrypt.org`.
2. Relay image 0.11.8 (`ghcr.io/monsieurnours/kybernow-relay`): nothing to set, `tls_zone` defaults to `station.share.kybernow.app`. lego and the wildcard certificate do not change (they still serve 0.11.7 Stations).
3. Check: `/v1/health` (version 0.11.8); a 0.11.8 Station with “Remote Admin” gets its certificate in under a minute (`GET /api/relay`: `remote_tls.state = "ready"`); `https://<id>.station.share.kybernow.app` opens, and the certificate the browser shows is the Station's (issued for that name alone, not `*.share`).
4. Let's Encrypt limits: 50 new certificates per week for `kybernow.app` (renewals do not count). Beyond that, Stations wait and retry (the browser uses the old name meanwhile). When the number of Stations gets close: ask Let's Encrypt for an increase (“Rate Limit Adjustment” form), or add `station.share.kybernow.app` to the Public Suffix List (each Station then becomes its own domain for limits and cookies; never add `share.kybernow.app`, which carries the accounts' passkeys).
5. Rollback: `KN_RELAY_TLS_ZONE=off` (or `tls_zone = ""`); Stations that had been end to end suspend “Remote Admin” (state `lost`) until the host turns it on again on site.

## Admin

### Settings

| Route | Content |
|---|---|
| `GET /api/relay` | `{"server":"share.kybernow.app","remote_access":false,"id":"<identifier>","state":"off"|"connecting"|"joined"|"unreachable","reason":null|"<text>","transport":null|"quic"|"tcp","locked_until":null|<Unix seconds>,"sessions":[{"device":"<name>","since":<Unix seconds>}]}` |
| `PUT /api/relay` | `{"server":"…","remote_access":true}` (each field optional) → same answer |

Admin session only, never through the relay. Empty `server`: no relay (neither sharing away from home nor access). `state`: `off` (nothing needs the relay: no open share and access off), `connecting`, `joined`, `unreachable` with `reason` (in Admin's language). Default: `share.kybernow.app` (port 443), access off. The installer keeps the data's `relay\` folder (same identifier after an update or a reinstall that keeps the data).

### `info`

`GET /api/stream/info` adds `"relay":{"server":"share.kybernow.app","id":"<identifier>","remote_access":true}` when a relay is set (absent otherwise, and for an earlier Station). The app keeps it for each computer.

### Sharing

- **Share view** (`open`, `GET /api/share`, `code`, the host's heartbeat, local routes):
  - `relay`: `null` (no relay) or `{"state":"connecting"|"joined"|"unreachable"}` (`connecting`: the agent is connecting or the code is not reserved yet; `unreachable`: the connection failed);
  - relay reached: `link` also carries `&relay=<relay>&sid=<identifier>`, and `web` becomes `https://share.kybernow.app/j/<code>` (the relay keeps its port when it is not 443: `https://relay.example.org:9443/j/<code>`, `&relay=relay.example.org%3A9443`); `web_local` always keeps the address on the network (`https://<address>:<port>/link/?join=<code>`);
  - `guests[]` gains `pending` (true for a request not yet accepted) and `via` (`"lan"` or `"relay"`). A request is a spectator, `since` is the time of the request; it takes no place until accepted.
- **Codes**: with the relay reached, Admin no longer draws the code itself: it asks `reserve` (“New code”: `reserve` then `release` of the old one). Relay unreachable: code drawn by Admin, offered to the relay on connection (replaced only if taken). The code always works on the network, without approval.
- **Joining through the relay**: `POST /api/share/join` (same body) → `202 {"pending":true,"guest":"<id>","secret":"<secret>","expires":120}`. No host name yet: it is given only after approval. Refusals on top of the share's: `409 {"error":"pending_full"}` (three pending requests at most), `403 {"error":"refused"}` (device refused less than 10 minutes ago).
- **Waiting**: `POST /api/share/wait`, header `x-kybernow-guest: <secret>`, `{"guest":"<id>"}`, answer held for 25 s at most: `202 {"pending":true}` (still waiting, call again), `200` (the answer of `join` on the network, with `"relay":true`), `403 {"error":"refused"}`, `410 {"error":"expired"}` (no answer within 120 s), `410 {"error":"stopped"}` (the share stopped while waiting: “This share has stopped.”). `POST /api/share/leave` cancels a request.
- **Accept, decline**: `POST /api/share/guest/{id}/accept`, `POST /api/share/guest/{id}/refuse` (host), and `/api/local/share/guest/{id}/accept|refuse` (the PC) → the share view. Places are counted on acceptance: `409 {"error":"full"}` if all four are taken.
- The answer of `join` and `wait` carries `"relay":true` through the relay, and so does `GET /api/session`: the web client then takes the picture over WebSocket (reason `relay`), never WebTransport.
- Browser cookie through the relay: `__Host-kybernow_guest` (`Secure`, `Path=/`, `SameSite=Strict`, `HttpOnly`, no `Domain`); through the relay, Admin reads only this name (`kybernow_guest` only on the network): another Station's page, on a sibling origin, can set a `kybernow_guest` for all of `share.kybernow.app`, never a `__Host-` cookie.

### Activity feed

“{device} is in a session away from home” when a session through the relay starts; “Access away from home blocked for 10 min for {address} after too many attempts.” when an address is blocked; “Access away from home blocked for 10 min after too many attempts.” when all access is blocked ([link-ui.en.md](link-ui.en.md)).

## Admin's guard by route

Admin considers “local” what comes from the loopback (`/api/local/*`, `local_or_admin`). The relay must never pass for local:

- The agent **serves itself** what arrives through the relay, inside Admin's process (`admin_tls`: TLS on Admin's certificate, then HTTP; `browser_tls`: TLS on the Station's certificate for `<id>.<tls_zone>`, then HTTP; `admin_http`: HTTP), never by reconnecting over TCP to `127.0.0.1`. The peer address is the one given by the stream header, **forced outside the loopback and private addresses**, and the request carries the route (`Via::Relay {kind, client}`).
- A separate `Router`, `relay_guard`, only opens:
  - to a **guest**, when a share is open: `/api/share/join|wait|beat|quality|leave`, `/link/*`, `/assets/*`, a reduced `GET /api/session`, Admin's proxy to Kyber (`kyber_proxy`) with an accepted guest's cookie (WebSocket only, never `/kymux/start_mux`);
  - to a **paired device** (Basic account), only when “Access away from home” is on: `/api/stream/*` (except `/api/stream/station/*`) and the host routes `/api/share*`; to a **trusted device**, `/api/computer/*`, through `admin_tls` only ([droits.en.md](droits.en.md)); access off: `403 {"error":…,"code":"remote_access_off"}`;
  - to an **invited device**, when an invitation is open and “Access away from home” is on: `POST /api/pair/invite` (the invitation's code and password, [invitations.en.md](invitations.en.md)); `POST /api/share/join` also passes when an invitation is open (it answers `"invite": true`);
  - **never** through the relay: restarting and updating the Station (`/api/stream/station/restart`, `/api/stream/station/update`, `/api/stream/station/check`: a heavy action, done on site or in Admin), except to a KyberNow account with the Administer right ([comptes.en.md](comptes.en.md)); `/api/login`, `/api/setup`, `/api/password`, `/api/web/ticket`, `/api/pair*` (except `/api/pair/invite`), `/api/pairing`, `/api/invites*`, `/api/local/*`, configuration, accounts, logs, service, display, sound, Admin's update, devices, apps, `/api/events`, Admin's interface. Pairing by code happens on the network only; an invitation adds a device from afar.
  - **except “Remote Admin”** (docs/comptes.en.md, “Admin from KyberNow Share”): a browser (`browser_tls`, or `admin_http` as long as the Station has never been end to end with this relay: “Browser encrypted end to end”) with a session opened by `/api/login/kybernow` thanks to a `via: "relay"` token (passkey), cookie `__Host-kyber_admin_session`, switch on: all of Admin, the guard turning that cookie back into the session cookie. That sign-in's start and return (`GET /api/login/kybernow/start`, `GET /api/login/kybernow`) also pass, switch on. “Remote Admin” can't be turned on through the relay (`PUT /api/relay`, `403 network_only`). End to end, the session only opens after the remote Admin key (`/api/login/key*`, “Remote Admin key”); a key can't be added through the relay (`POST /api/relay/keys`, `403 network_only`).
- **Blocking**: 10 Basic account failures through the relay from the same address (a /64 in IPv6) within 10 minutes block **that address** for 10 minutes (`429 {"code":"locked"}`); the owner, from elsewhere, still gets through. Safeguard: 100 failures within 10 minutes, all addresses together, block all of the devices' access through the relay for 10 minutes (`locked_until` of `GET /api/relay`). Each block puts a line in the feed.
- **Kyber**: the agent reaches Kyber only for an authorised client (an accepted guest, while it keeps sending signs of life; a paired device after `prepare`, for 30 s renewed by the heartbeat), and always **from and to the computer's local network address**, never through the loopback (patch 0019 keeps `/kybernow/*` for the loopback). Kyber listens on all addresses.
- Admin authorises a **relay client** (its identifier): the one that made the successful `wait`, `beat` or `prepare`/`heartbeat`. A client that reconnects keeps its identifier. It can hold several authorisations, one per device or guest: each flow belongs to the one that opened it (the latest when it opens), and closes with it.

### Station details

What Admin does on top of the above, without changing any of it (`server/admin/src/relay.rs`, `share.rs`, `share_api.rs`):

- **Settings**: `[relay]` in `kyber-admin.toml`, `server` absent = the public relay, empty = no relay; `PUT /api/relay` rereads the address in its normal form, without a port for 443 (`https://share.kybernow.app/` and `share.kybernow.app:443` become `share.kybernow.app`) and answers `400 {"error": <text>}` if it cannot be read. `/api/local/state` (the icon) also gives `relay`: `server`, `remote_access`, `state`, `reason`. `reason` is the tunnel agent's text, in French; a relay that refuses for good (banned, version): `unreachable` with « refusé par le relais ».
- **Share view**: `relay.state` is `joined` only once the share's code is reserved at the relay; connecting, or a code not reserved yet, is `connecting`; a failure is `unreachable`. Admin starts connecting as soon as a share opens (without waiting for the next second) and keeps the agent connected for 5 minutes after the last share, so the next one is ready at once. A reservation that fails is retried every 10 s; once the share stops, its code is given back to the relay (the agent stays connected if access is on).
- **Joining**: through the relay, a guest already in that joins again gets in at once (`200`) if it proves it, as on the network: its secret (`x-kybernow-guest`), its browser's `__Host-kybernow_guest` cookie, or the same relay client (the one holding its authorization to Kyber); otherwise it is a new request, and the guest keeps its place (the device identifier, chosen by the device, proves nothing); a `beat` before the answer gives `202 {"pending":true}`; `wait` for an unknown request (wrong secret, left more than a minute ago): `404 {"error":"unknown_guest"}`. The 10-minute block after a refusal targets the device (`device`), or the address if it gives none. A request removed by the host (`DELETE …/guest/{id}`) counts as a refusal, without the block.
- **Reduced `GET /api/session`**: `{"configured", "authenticated": false, "relay": true, "version"}`.
- **Guard**: with the share closed, `join`, the pages and the proxy to Kyber answer `404`; `beat`, `wait` and `leave` go through (“stopped” for a minute). Through the relay, the proxy to Kyber relays `/session/login`, `/kymux/start_ws`, `/ws`, `/websocket/*`… but refuses `/kymux/start_mux`: that is what keeps the browser's picture on WebSocket. A refused relay request carries `{"error": <text>, "code": "relay_forbidden"}`; Admin's session cookie is removed from every relay request before the guard.
- **Forced address**: a local or private address given by the relay (a client behind the same router as the relay) becomes `100::1` (IPv6 “discard” block); per-address limits (`join`) count it as one.
- **Blocking**: it only covers the devices' routes (Basic account): a guest is not blocked by it. It counts by the address the relay gives (a local or private address becomes `100::1`, counted as one). An attempt in progress counts in advance: when failures plus attempts in progress would reach the limit, a new attempt waits (`429 locked`, `retry_after` 1); simultaneous requests therefore never go over it. A success does not clear the failures. A KyberNow account token signed by the relay but refused only for its dates (`not_yet_valid`, `expired`: the Station's clock is off) does not count as a failure; when the Station's clock is behind beyond the tolerance (60 s), Admin says so in the log and in the feed, at most every 10 minutes: “This PC's clock is about {minutes} min behind the relay…” (most often a wrong time zone, the displayed time staying right; feedback of 17/12/2026).
- **Kyber**: an authorization lasts 30 s, renewed by `wait`, `beat`, `prepare` and the host's heartbeat; it falls when the guest leaves, is removed, goes silent, when the share stops, when the device's session ends or, for devices, as soon as “Access away from home” is turned off, and then closes its UDP flows and TCP connections to Kyber.
- **Feed**: also « {prénom} demande à rejoindre (hors de chez vous) », « {prénom} : demande refusée », « Accès hors de chez vous activé » and « … coupé ».
- `KYBERNOW_RELAY_TCP=1` forces the agent's TCP fallback (testing).

## Links

- Apps: `kybernow://join?host=<address>&port=<Admin port>&fp=<Admin fingerprint>&code=<6 digits>&relay=<relay>&sid=<identifier>` (with `relay` and `sid` when the relay is reached; the relay keeps its possible `#sha256:…`, encoded). The app tries the network first (`host`, `port`), then the relay to `sid`, Admin pinned on `fp`.
- Browser: `https://share.kybernow.app/j/<code>`, which redirects to `https://<id>.share.kybernow.app/link/?join=<code>`. No universal link on iPhone for now: the page offers “Open in the app”.
- QR code: the apps' link.

## Joining with a code

1. The app asks `GET /v1/codes/{code}` from the default relay and from the relays of the computers it knows (`info.relay.server`): which Station the code belongs to, with the Admin fingerprint it signed (`sig`, checked). An unknown code is asked again once, one second later: the Station takes a few moments to reserve its own.
2. The code only goes to that Station, pinned on `admin_fp`. On the network first, among the computers the app sees there and its own: it answers within 1.5 s, the guest joins. Otherwise, tunnel to `station`, `POST /api/share/join` end to end.
   With no answer from a relay (no Internet, `KYBERNOW_RELAY=off`), or if none knows the code: it only goes to the computers already added to the app, pinned on the kept fingerprint. The link and the QR code name their Station and work without a relay.
3. “Waiting for the host to accept…”: `POST /api/share/wait` until `200`, `403` or `410`. “Cancel”: `leave`.
4. An ordinary guest session, through the relay: Admin through the tunnel, kyclient on `127.0.0.1:L` (the answer's `kyber.port` replaced by L).

## Connecting to your computer, away from home

- `Route::Auto`: the app asks `info` directly (1.5 s); on a network failure, it goes through the relay (`info.relay` kept). **Fingerprint changed: never a switch** to the relay (the fingerprint error stays).
- Host session through the relay: `prepare`, `heartbeat`, `end`, `foreground` with Admin through the tunnel; kyclient on `127.0.0.1:L` for `prepare`'s `kyber_port`. Through the relay, Admin's and Kyber's fingerprints are mandatory: never trust on first use.
- Presence on the home screen: `status` to the relay; a computer reachable only through the relay is “Away from home”.
- During a session, it stays on the relay until the end.

## Core and apps

- `apps/core/src/relay.rs` (its own tokio runtime, two threads): `relay::Tunnel::open(&RelayRoute {server, station, admin_fp})`, `admin_addr()`, `kyber_addr(port)`, `stats()`; one tunnel per (relay, Station), closed after 30 s unused; `lookup(&relay, code)`, `presence`. Sharing: `share::join_anywhere`, `share::join_link`, `share::wait`, `share::cancel` ([apps/core/README.en.md](../apps/core/README.en.md), “Relay” section).
- `SessionParams::route`: `Route::Direct`, `Route::Relay(RelayRoute)`, `Route::Auto(Option<RelayRoute>)`; `Console::with_relay(Option<RelayRoute>)`.
- Indicator: `Platform::on_route(&RouteInfo {transport: direct|relay|relay_tcp|direct_away, relay, rtt_client, rtt_station})`; “Via the relay” chip, “Path” line in the statistics, `route` in “Last session”.
- Addresses: without a port, it is 443; the normal form leaves it out (`share.kybernow.app`) and keeps another port (`relay.example.org:9443`): `relay::normalize`, `RelayInfo::route`, `parse_link`, `kn_relay_normalize`. The tunnel crate: `RelayAddr::web_authority()` for web addresses and links, `authority()` (always with the port) to connect. `join_anywhere` always asks the public relay, `https://share.kybernow.app/v1/codes/{code}`, as well as those of the known computers.
- Typed refusals, never recognised by their text: `RelayError::AccessOff` (Admin through the relay, 403 `remote_access_off`), `RelayError::StationOffline` (computer absent from the relay), `RelayError::Unreachable`; bridge codes 32, 31, 30; in a session, `Platform::on_relay_error(error, text)` (C `on_relay_error`, JNI `onRelayError`) with link-ui's text and the computer's name; `kn_relay_error_text(code, name)`, `Native.relayErrorText`. A waiting guest when the host stops sharing: `wait` answers `{"error":"stopped"}`, `ShareError::Stopped` (“This share has stopped.”, code 28).
- `KYBERNOW_RELAY=force` (always through the relay, to try it at home) or `off`.
- Waits: the core waits on its runtime through `relay::block_on`; called from a thread of another tokio executor (a Tauri `async` command in the Windows app), it waits from a separate thread: `Runtime::block_on` used to panic there (“Cannot start a runtime from within a runtime”, Auto profile test of a computer reached through the relay, reported on 02/12/2026).
- Listening points: always on `127.0.0.1`, never `0.0.0.0`; TCP bound on port 0, then UDP on the same number (try again if taken). iPhone, iPad, Apple TV: no “Local Network” permission for the loopback; the sockets are recreated on coming back to the foreground (port changed: the session restarts).
- Bridges: `kn_relay_*`, `kn_share_wait`; JNI `Native.relay*`, `Native.shareWait`.

## PlayStation consoles

A Station forwards the play of a PlayStation console on its network (contract: [playstation.en.md](playstation.en.md)). Admin alone: Kyber plays no part.

- **The consoles seen**: Admin looks for the consoles on its network (`SRCH` broadcast, ports 9302 and 987, and directly to the ones already seen, every 30 s, and on request: `GET /api/consoles` searches again when the last search is more than 10 s old, one second at most) and keeps their ID (`host-id`), name, model, state and network address. `GET /api/consoles` → `{"consoles":[{"host_id":"C0151B2DAE08","name":"PS5 de Matthieu","model":"ps5"|"ps4","state":"ready"|"standby","seen":<Unix seconds>}]}` (never the address; a console silent for 5 minutes is no longer listed); for a paired device (Basic account), directly or through the relay (“Access away from home” on), like `info`. A Station from before consoles answers `404`.
- **The flows**: `open_flow`, `flow_open` and relayed TCP connections carry `"to":"console","host_id":"<id>","port":<port>` instead of going to Kyber. A TCP connection to a console opens with the `console_tcp` service (`{"t":"open","service":"console_tcp","to":"console","host_id":…,"port":…}`); the relay writes the header `{"t":"stream","v":1,"kind":"console_tcp",…,"to":"console","host_id":…,"port":…}`. The relay forwards these fields without deciding anything; a `to: "console"` without an ID or a port is refused (`bad_request`), never taken for Kyber. Admin only reaches the address it found itself for that ID, from the computer's local network address, and only these ports: TCP 9295 (session, control channel, pairing) and 997 (PS4); UDP 9295 (pairing's `SRC3`/`SRC2` search), 9296 (Takion), 9302 and 987 (state, wake); these lists are written once, in the tunnel crate (`kybernow_tunnel::console`: `TCP_PORTS`, `UDP_PORTS`, `allowed`), which the relay, Admin and the core share. Unknown ID or other port: refused (`console_unknown`, `port_forbidden`); a client without a heartbeat: `not_authorized`. Never an address given by the app: the Station is not an open proxy.
- **Authorisation**: that of a paired device away from home, renewed by its heartbeat (`POST /api/consoles/beat`, 30 s; the app sends it every 10 s) during state, wake and play; the answer is that of `GET /api/consoles`. It only covers consoles: it does not open Kyber, and the end of a Kyber session does not close a console's flows. “Access away from home” off: flows and connections to consoles closed at once. Device removed or account blocked: the same, for it. Neither a device added by an invitation nor a KyberNow Share guest gets it. On the network, the heartbeat authorises nothing (there are no flows).
- **Packets**: unchanged (one UDP packet per datagram; the console sends packets of at most 1,200 bytes, asked for by the app). The socket to the console is kept 25 s after a drop, as towards Kyber.
- **Relay version**: a relay from before consoles cuts `console_tcp` (unknown service) and forwards `open_flow` without `to`: Admin sees a flow to Kyber, refused to a client that did not `prepare`. The public relay must therefore be up to date.
- **Core**: `relay::Tunnel::console_addr(host_id, port)` (TCP and UDP on `127.0.0.1:L`, like `kyber_addr`); a single UDP flow per console port (answers go to the app socket that spoke last: search and wake take a new one at each try), freed after 15 s of silence, to stay under the relay's four flows per client; `playstation`'s discovery, wake, pairing, session and Takion take an `Endpoint` (address and ports, `playstation::endpoint`): through the relay, the loopback and the tunnel's ports, Takion MTU at 1,200. `playstation::remote::Remote::open(&admin_console_through_the_relay, host_id)`: the heartbeat, then the four ports (9302, 987, 9295, 9296), and the heartbeat every 10 s while it lives. Apple bridges: `kn_console_consoles`, `kn_ps_remote_open` (code 40: the Station does not see the console), `kn_ps_remote_address`, `kn_ps_remote_state`, `kn_ps_remote_route`, `kn_ps_search_at`; the other `kn_ps_*` take `kn_ps_remote_address`'s address like an IPv4 address.
- **Stations**: Windows and Mac (the same Admin, `server/admin`).
- **Tried** on 3 Nov 2026, on the Mac's loopback (the core tests' fake relay, which forwards the ports like a Station) to the author's real PS5 Pro: “standby” state read through the tunnel, wake, session (the `Host` header carries `127.0.0.1`, the console accepts it), control channel, 1080p H.265 stream with the 1,200-byte MTU, 300 pictures without loss. Not tried yet: the real relay (`share.kybernow.app`) with a real Admin on a Windows or Mac Station, and the Mac app away from home.

## Dropping a log

Status: contract of 27/11/2026, decided by the author; implemented in relay 0.11.8 (`server/relay/src/journal.rs`, the page and its script `assets/journal.js`); the apps implement it in phase 2b of the audit, against the format, routes and test vectors below. On-screen texts and steps: [link-ui.en.md](link-ui.en.md), “App settings › About”.

A TV (Apple TV, Android TV, LG), Link OS, the Steam Deck in Game mode and the Linux app in the living room have no share sheet: “Send the log” goes through the relay and a QR code there. **The relay never reads the log**: it is encrypted on the device with a key that only leaves the device in the QR code, after `#` in the address, a part the phone's browser never sends to the server.

1. **On the device**: the log (text, 2 MiB at most once compressed, see link-ui) is gzip-compressed, then encrypted with AES-256-GCM using a key drawn at random for this drop (32 bytes) and a 12-byte nonce. The drop: `KNJ1` (4 bytes), the nonce, then the ciphertext and its 16-byte tag.
2. **Drop**: `POST /v1/journal` on the relay of the device's KyberNow account, otherwise the public relay, body `application/octet-stream`, with no account or token. Answer `201 {"id":"<identifier>","owner":"<token>","expires_in":3600}`: identifier and token of 128 bits each, in base64url (22 characters). Refusals: `413 {"error":"too_large"}`; `429 {"error":"too_many","retry_after":<s>}` with `Retry-After`; `503 {"error":"full"}`; an older relay answers `404` (the app says it needs updating).
3. **QR code**: `https://<relay>/journal/<id>#k=<key>`, the key in base64url (43 characters).
4. **On the phone**: `GET /journal/<id>` returns the page (in the browser's language). Its script reads the key from the address, requests `GET /v1/journal/<id>`, decrypts (WebCrypto), decompresses (`DecompressionStream`), then offers “Save” (file `kybernow-journal.txt`) and “Share” (Web Share, when the browser can share a file). The key appears in no request.
5. **Single use**: the relay deletes the drop as soon as it has sent it whole; afterwards, and after one hour, `GET /v1/journal/<id>` answers `404 {"error":"gone"}` and the page says so.
6. **Followed by the device**: `GET /v1/journal/<id>/state` with the `x-kn-owner: <token>` header returns `{"state":"waiting"}` or `{"state":"opened"}` (`404` once expired); the QR code screen reads it again every 2 s. `DELETE /v1/journal/<id>` with the same header removes a drop not yet opened (“Done”).

What the relay keeps: drops in memory only, never on disk, one hour at most; their size and time. Its logs contain neither a drop's identifier nor its token (like codes); the key, it never sees. Limits: 2 MiB and 64 bytes per drop, 6 drops per hour per address (a /64 in IPv6), 256 MiB in all (beyond that, `503`). The log page is the relay's only page with a script: `script-src 'self'` and `connect-src 'self'` are added, for it alone, to the content policy above; the script is embedded in the binary, like the stylesheets, and loads nothing from another site. The privacy page (`/privacy`) describes this drop.

### Relay details

What the relay does on top, without changing anything above:

- **Encryption**: AES-256-GCM with no associated data; a key and a nonce drawn at random for every drop (never one key for two drops).
- **More refusals**: `400 {"error":"bad_request"}` (under 32 bytes, or without the `KNJ1` mark), `408 {"error":"timeout"}` (body not arrived within 60 s), `405 {"error":"method_not_allowed"}`. A `Content-Length` over the limit is refused (`413`) before the body leaves: the app checks the size before sending. Every attempt counts towards the 6 per hour, except a `503`.
- **Ceiling**: 4,096 drops kept at once at most (opened ones count until they expire); beyond that, `503 full`, as beyond 256 MiB.
- **Single use**: “sent whole” means the last byte handed to the connection. An interrupted download (the phone loses the network) leaves the drop, which the phone can ask for again within the hour.
- **Wrong token or unknown drop**: `404 {"error":"gone"}` for `state` as for `DELETE` (the relay does not say which). `DELETE` of an already opened drop also clears its state (`204`).
- **The page's line**: the script reads, in the first 4 KiB of the decrypted log, `Appareil : …` (or `Device: …`) and `Journal écrit le …` (or `Log written on …`), like the Android log header; a missing line is left out. The size is the decompressed text's. The apps write these two lines at the start of the log.
- **The page**: the key leaves the displayed address and the history as soon as the page opens (`history.replaceState`); reloading the page asks to scan again. It needs WebCrypto and `DecompressionStream` (Safari 16.4, Chrome 80, Firefox 113); otherwise, “This log couldn't be opened”. A single request, to this relay, without cookies.
- **Metrics**: `relay_journals_total{result}` (`stored`, `opened`, `too_large`, `bad`, `too_many`, `full`), `relay_journals_waiting`, `relay_journal_bytes`.

### KNJ1 test vectors

For an app to check its encryption without a relay. Another library's compression gives other bytes than these (gzip header, level): test the encryption on the given input, and the compression by a round trip.

| | Value |
|---|---|
| Key (hex) | `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f` |
| Key in the QR code (`#k=`) | `AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8` |
| Nonce (hex) | `a0a1a2a3a4a5a6a7a8a9aaab` |
| Plain log (UTF-8, 98 bytes, four lines ended by `\n`) | `KyberNow Link 0.11.8` · `Appareil : Essai KNJ1` · `Journal écrit le 2026-11-27 12:00:00.000 UTC` · `Bonjour.` |
| Input: the gzipped log (hex, 115 bytes) | `1f8b08000000000002fff3ae4c4a2df2cb2f57f0c9cccb5630d03334d4b3e0722c28482c4acdcc51b052702d2e4ecc54f0f6f332e4f2ca2f2dca4bcc5138bc32b928b344212755c1c8c0c84cd7d050d7c85cc1d0c8cac00088f40c0c0c1442439cb99cf2f3b2801af4b800b1b88fb162000000` |
| Output: the `KNJ1` drop (hex, 147 bytes) | `4b4e4a31a0a1a2a3a4a5a6a7a8a9aaabf993742d45cb02bf609a747d4b30ed2cbb830ee05b7b893aacde15b2ab189573fe5e0fd3e5ef9f6cefce74e527344fadb7edb57a8622d0516c944092f54839820d94362b1182b1213c223754581e9c6d05576a740d0b597a66813296bd8e0fd7133db759f01c0f816a6306e13d075c4a2450614699bf3b2059e75ad4459d934d121ce0` |
| Line shown by the page (in French) | `Essai KNJ1 · 98 o · 2026-11-27 12:00:00.000 UTC` |

Checked by `journal::tests::vecteur_d_essai_knj1` (ring's AES-GCM, both ways), by `tests/journal.rs` (the drop end to end on a loopback relay) and by the page's script, decrypted under Node with WebCrypto.

## Trust

- **The relay** is checked by its certificate (web authorities, or pinned fingerprint).
- **Typed code**: the relay gives Admin's fingerprint. A lying relay could get in the middle; that is the price of a six-digit code. The host sees and accepts each guest.
- **Link and QR code**: `fp` and `sid` come from the Station; the exchange is end to end, the relay cannot get in the middle.
- **Paired devices**: fingerprints pinned at pairing (on the network). Through the relay, never trust on first use, except the invitation: with a typed code the fingerprint comes from the relay (as for a share), hence the extra password; with its link or QR code it comes from the Station ([invitations.en.md](invitations.en.md)).
- **Browser**: since 0.11.8, encrypted end to end to the Station (`<id>.station.share.kybernow.app`, the Station's certificate and key); the relay can only pass itself off as the Station by getting another certificate issued, which the public logs show and the Station watches (“Browser encrypted end to end”). With an older Station or relay, the relay decrypts (real `*.share.kybernow.app` certificate). The apps stay encrypted end to end.
- **“Remote Admin” and KyberNow accounts**: it is the relay that signs KyberNow account tokens (Session, Administer rights…, and the `via: "relay"` token that opens Admin remotely). It no longer reads the Admin session opened remotely (0.11.8, end to end), and that token alone no longer opens it: the Station also asks for its remote Admin key, added on site (“Remote Admin key”). Whoever controls the relay keeps a hand on the accounts' rights (devices' session tokens, restart and update through the Administer right) and, on the decrypted path (older Station or relay), on “Remote Admin”: a personal relay is only as safe as it is well kept. Without “Remote Admin” or accounts, the relay only carries encrypted streams.
- The public relay is in France; its technical logs hold no IP address, email address or code; they are limited in size (30 MB) and start afresh at each update. Privacy page on the relay (`/privacy`).

## Relay limits and protections

- Code lookup: 10 per minute and 60 per hour per address, 30 per minute per /24 (IPv4) or /48 (IPv6), 600 per minute overall. Admin keeps its 10 `join` attempts per minute per real address.
- QUIC: 16 connections per address, 60 handshakes per minute per address, 4096 overall; beyond a threshold, the relay asks for address validation (Retry).
- TCP: 32 connections per address; TLS and HTTP headers within 10 s, 16 KiB of headers at most.
- 4 Stations per address, 20 Station connections per minute per address, one connection per Station (the last wins), 8 clients per Station, at most 2 of them from the same address (a /64 in IPv6), 4 UDP flows per client. A Station's identifier is in all its links: so that it is not enough to block it, a client with no flow or relayed connection for 30 s is sent away (its seat is freed), and at a full Station the client idle for the longest gives its seat to the newcomer; if all are busy, the newcomer gets `error {code: "too_many"}`. A Station never keeps more than 4 codes, reconnection after reconnection.
- At most 1024 messages waiting for an end: an end that does not read what the relay sends it (`pong`, `presence`…) is disconnected. TCP fallback: at most 64 MiB waiting per connection (yamux window).
- No bitrate cap. The relay only forwards to connected Stations, and Admin only lets authorised clients through. Ban list reloaded live; optional global cap, off by default; Prometheus metrics and a bitrate alert.

## Installing a relay at home

A Linux machine with Docker, a domain name whose DNS zone accepts an API token (Gandi by default, for the wildcard certificate), one port open over TCP **and** UDP, 443 preferably. The browser encrypted end to end needs public port 443 and `*.station.<domain>` leading to the relay (the `*.<domain>` wildcard usually suffices); on another port, the relay does not announce it and the browser goes through `<id>.<domain>`, decrypted, as before. The relay listens on a port of the machine (`RELAY_LISTEN`, 8443 by default) and announces the public port the router forwards to it (`RELAY_PUBLIC_PORT`); the step by step is in [server/relay/README.en.md](../server/relay/README.en.md), “Ports and the router”. The relay image is published with every version (`ghcr.io/monsieurnours/kybernow-relay`, by `.github/workflows/relay-image.yml`); the compose's `updater` service pulls it every night, and with it the compose file, `update.sh` and `lego.sh` when they were never edited (“Updating” in the relay's README). In each Station's Admin: “Away from home › Relay” = the address with its public port, `relay.example.org` for 443, `relay.example.org:9443` for another one.
