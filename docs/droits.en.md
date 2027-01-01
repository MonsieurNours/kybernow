# Device rights

English · [Français](droits.md)

Every device added to a Station has a **role**. A **trusted device** changes everyday settings from KyberNow Link, restarts the Station, updates it and lends the computer. The others can connect, nothing more. The Station alone decides and checks: neither the app nor the relay grants a role.

This document is the shared contract of Admin, the Rust core and the Link apps (0.90 redesign, [PROPOSITIONS.md](refonte-0.90/PROPOSITIONS.md), section 2; settings: [REGLAGES.md](refonte-0.90/REGLAGES.md), both in French). Code: `server/admin/src/rights.rs` (register, migration, who is calling), `computer_api.rs` (settings), `routes.rs` (route table); `apps/core/src/computer.rs`.

## Roles

| Role | `role` | Connect | Settings | Restart, update | Lend |
|---|---|---|---|---|---|
| **By invitation** ([invitations.en.md](invitations.en.md)) | `invited` | until it expires | no | no | no |
| **Added device** | `added` | yes | no | no | no |
| **As before** (migration only) | `legacy` | yes | no | yes | yes |
| **Trusted device** | `trusted` | yes | yes | yes | yes |

- **Connect** covers everything a device's own session needs: display, sound, microphone, camera, recording its session, sharing its session's display. On top of that, the network's **PlayStation consoles** ([playstation.en.md](playstation.en.md)), except for a device added by an invitation (`403`): it has its session, not the rest of the home. The same goes for **waking another computer** on the network, which also takes a right on that one ([reveil.en.md](reveil.en.md)). And for **becoming an extra display or receiving a session** ([ecran-en-plus.en.md](ecran-en-plus.en.md)).
- The role follows the **Kyber account** that authenticates, never the identifier the device announces (`device.id`), which it chooses freely. It is also tied to that account's password: an account deleted and created again under the same name inherits nothing.
- An account typed by hand (the one from setup, or from Users) may serve several devices: its role applies to all of them, and Admin names them.
- In Admin's list, each has its own line: an account created for a device stays that device, and an identifier already taken by another account isn't shared.
- **Anything unknown is an added device**: an account missing from the register, a role from a newer version. Damaged register: set aside and replaced right away, every device is just an added device, and Admin says so. Register that can't be read for now: the same, and nothing is written over it; everything returns once it can be read.

### Who becomes trusted

- On a new Station, **the first device accepted** by the installer (installer token) or in Admin. Accepted from the tray icon, it is only added, and the next one doesn't benefit: granting this right takes Admin or the installer.
- The setup account starts as an added device.
- Later devices: in Admin (“Access”), or from a trusted device, **on the computer's network**. That device can also give up its own right. Removing someone else's right, or opening a shared account, is done in Admin.
- A device added with an invitation can't become trusted: add it with a code, and it no longer depends on the invitation.
- A device added again (reinstalled) starts over as an added device.

### Adding with a code

Without an account, on the local network only (never through the relay). Admin and the core share the computation: `server/relay/tunnel/src/pairing.rs`.

| Route | |
|---|---|
| `POST /api/pair/start` `{"device"}` | `{"id", "commit"}`: `commit` is the SHA-256 of `kn-pair/2 commit` and the Station's value (32 bytes). Nothing is shown yet |
| `POST /api/pair/start/{id}` `{"nonce"}` | the app's value (32 bytes, hexadecimal) for the Station's: `{"nonce", "expires_in"}`. Once only, within 30 seconds. Admin shows the request |
| `GET /api/pair/request/{id}` | `pending`, `refused`, `expired`, or `accepted` with the access, delivered once |
| `POST /api/pair/request` | apps from before 0.90: `426`, and `pair_old_apps` in Admin's status (`OLD_APPS_BY_CODE`) |

The code: the first 8 bytes, modulo 1,000,000, of the SHA-256 of `kn-pair/2 code` then the certificate's fingerprint (`sha256:aa:bb…`), the app's value, the Station's, the device's identifier and name, each preceded by its length on 8 bytes. Limits (`429`): per address, 10 requests a minute, 2 waiting and 6 exchanges per 5 minutes; for the whole Station, 20 exchanges per 5 minutes. An IPv6 address counts by its /64.

### With a KyberNow account

**All three** are needed: the Administer right in the token (the relay, [comptes.en.md](comptes.en.md)), Admin's decision about this device (the Station), and **this device's key**.

| Token right | Admin's decision | Role |
|---|---|---|
| without Administer | any | `added` |
| Administer | none | `legacy`: restart, update, lend, as before |
| Administer | trusted | `trusted` |
| Administer | withdrawn | `added` |

**The key** is the one every app already has ([relais-prive-et-sso.en.md](relais-prive-et-sso.en.md), 3): the app signs each token (`x-kybernow-device` header, `<public key>.<signature>` in base64, over `kn-appareil-station/1`, a line break and the token; the core takes care of it). Admin shows the device's code before granting the right: compare it with “Code of this device” in the app (App settings › Accounts). The right applies to that key only: without it, or with another one, the device is `legacy`. The key kept is the one whose code Admin showed (`key` from `GET /api/rights`, sent back with the decision; `409 key_changed` if the device has proven another one in the meantime). Reinstalled app: Admin says the key has changed, shows the new code and offers to grant the right again. This right is granted in Admin only. An older app, without a proof, can't be trusted; withdrawing what it has is always possible.

So the relay alone never opens the settings. A device blocked in Admin is no longer trusted, even once unblocked. Detaching the Station erases these decisions.

#### The key on every call

One of the computer's accounts can serve several devices, and a device announces its own name and identifier. For what must apply to one device only, the app signs each call with that same key.

1. `POST /api/device/challenge` `{"key"}` (public key, base64), with the device's account → `{"challenge","expires":600}`. The challenge is good for ten minutes, for this account and this key. Through the relay: the app's tunnel only.
2. The call carries `x-kybernow-challenge: <challenge>.<number>` and `x-kybernow-proof: <public key>.<signature>`. What is signed, one line per item: `kn-appareil-appel/1`, the use (“kn-direct/1”), the fingerprint of Admin's certificate (hexadecimal, without `:`), the challenge, the number, the method, the path with its parameters, the SHA-256 of the body.
3. A number is good only once. Two calls made at the same time may arrive out of order.

Refusals: `401 challenge` (no challenge, expired or already used: the app asks for one and makes the call again, once), `403 bad_proof`. With a KyberNow account, the key is the one that signed the token. A page of the web client has no key. In Admin: `device_key::proved`; in the core: `Console::signed_call`. Nearby devices ask for it ([ecran-en-plus.en.md](ecran-en-plus.en.md)), use “kn-proche/1”.

### Migration

The first time this version starts, each existing account gets a role, written to `device-rights.json` (data folder, readable by SYSTEM and Administrators only):

- added with an invitation that is still open: `invited`;
- the others: `legacy`. They keep what they could do, nothing more;
- when in doubt (an invitation whose account can't be found, and an account without a device): `added`.

Admin then asks which ones to keep as trusted: a notice on every page, and the list under “Access”, with nothing checked. Those left unchecked become added devices.

## What the app reads

`GET /api/stream/info` carries `access`, worked out for this device **and this path** (network or relay):

```json
"access": { "role": "trusted", "settings": true, "restart": true, "update": true, "lend": true, "trust": true, "locked": null }
```

| Field | Meaning |
|---|---|
| `settings` | read and change the computer's settings |
| `restart`, `update` | `POST /api/stream/station/restart`, `/update`; with `update`, asking for the check: `/check` |
| `lend` | act as the lending host (`/api/lend`, `/code`, `/requests/{id}`, `/take-back`) |
| `trust` | make another device trusted |
| `locked` | `"lent"` during a loan: settings can be read, not changed |
| `until` | when the invitation expires (Unix seconds), for `invited` |

Any missing field means no. The app shows its sections from these fields, not from `role`.

In the core: `Info::settings_access()` (`open`, `lent`, `not_trusted`, `invited`, `station_too_old`, with French and English text), `Info::can_restart()`, `can_update()`, `can_lend()`; `Console::computer()` and `Console::computer_call(method, path, body)`; `computer::Power::read`, `set_stay_awake`, `set_start_with_computer` (after `startup_off_warning(language)`), `proposed_duration`, `set_proposed_duration`; `SettingsError` (`kind()`, `text(language)`, `is_access()`: read `info` again and lock); `app_icon(name)`, `download_recording(name, file, progress)` (in pieces; a cut is retried for one to two minutes, then the call fails and the next one resumes there, unless the video changed or is gone, or the right is missing; the file only appears once whole).

For the bridges, the same JSON answers everywhere (`computer::bridge`): Apple `HostInfo.rights`, `ConsoleClient.computer(_:_:body:)`, `appIcon`, `downloadRecording`; Android `ComputerRights.of(info)`, `ConsoleClient.computer`, `appIcon`, `downloadRecording`. The app shows its sections according to `settings`, never to `role`.

### Across versions

| | Station from before roles | Station with roles |
|---|---|---|
| **Older app** | nothing changes | it ignores `access`; a refusal arrives as `403` with its sentence, which the app shows |
| **New app** | no `access`: no settings (“Update KyberNow Station…”), restart and update as before | follows `access` |

Going back to an older version breaks nothing, but it ignores roles: any paired device can restart the Station there. A device added meanwhile is an added device once you return.

## Routes

All under `/api/computer`, with the device's account (`Basic`, or `KyberNow <token>`), and `x-kyber-admin` on writes. A single gate (`computer_api::gate`) checks the role before every route. The settings are Admin's own, with its validation; none is kept separately. A write only gives the fields to change; an unknown field or value makes the whole write fail.

| Route | What |
|---|---|
| `GET /api/computer` | everything at once: `access`, `restart_pending`, `screen`, `sound`, `wake`, `waking`, `awake`, `idle`, `startup`, `titles`, `share`, `lend`, `recordings`, `update`. A missing section doesn't exist on this Station |
| `PUT /api/computer/screen` | `trigger` (`apps`, `all`, `off`), `on_mode_change` (`follow`, `restore`), `hdr` (`auto`, `never`), `hdr_desktop_gamma` (`2.2`, `srgb`; Windows), `width`, `height`, `refresh` |
| `POST /api/computer/screen/try` | “Try for 15 s”, in the default mode; `409 session` if someone is using the computer |
| `POST /api/computer/screen/restore` | “Turn my displays back on”; `409 session`, unless `{"force": true}` |
| `PUT /api/computer/sound` | `trigger`, `channels` (`auto`, `stereo`, `5.1`, `7.1`), `quality` (`standard`, `hd`, `studio`) |
| `PUT /api/computer/awake` | `{"session": bool}`: “Stay awake during a session”, right away: no automatic sleep; putting the computer to sleep and closing the lid remain possible. When off, the screen still stays on during the session on Windows. When lending is on, the computer stays awake regardless |
| `PUT /api/computer/idle` | `{"minutes": 0, 15, 30 or 60}`: “Inactive sessions” ([sessions-inactives.en.md](sessions-inactives.en.md)), right away, session in progress included; 0, never (the default). `GET /api/computer` also gives `choices` |
| `PUT /api/computer/away` | `{"direct": bool}`: “Direct connection away from home” ([connexion-directe.en.md](connexion-directe.en.md)), right away; off by default. `409 away_off` while “Access away from home” is off in Admin. `GET /api/computer` gives `away` (`remote_access`, `direct`), `null` without a relay |
| `PUT /api/computer/startup` | `{"with_computer": bool}`: “Start the Station with the computer”, the system's real setting (the icon's and the installer's); `null` in `GET /api/computer` when it can't be read. Turning it off requires `"confirm": true`, otherwise `409 confirm`: once shut down and turned back on, the computer can no longer be reached remotely |
| `PUT /api/computer/wake/others` | `{"enabled": bool}`: “Can wake your other computers” ([reveil.en.md](reveil.en.md)) |
| `PUT /api/computer/wake/by` | `{"computer": id}`, or `null` (Auto): “Woken by”; `404 unknown_computer` if it is not in `waking.computers` |
| `PUT`, `DELETE /api/computer/wake/computers/{id}` | introduce another of one's computers (`{"name"}`, the app does it), “{name} can be woken from here” (`{"allowed"}`); forget it. `409 full` beyond 16 |
| `GET /api/computer/apps`, `POST /api/computer/apps/refresh` | catalog: `suggestions` and `apps` (`kind`, `target`, `name`, `icon`), without executable paths |
| `GET /api/computer/apps/icon/{name}` | icon (PNG) |
| `GET /api/computer/titles` | games and apps on the home screen ([titres.en.md](titres.en.md)): `show`, `guests`, and every title, with `shown` and `favourite` for each |
| `PUT /api/computer/titles` | `show` ("Show titles on the home screen"), `guests` (`none`, `favourites`, `home`) |
| `PUT /api/computer/titles/{id}` | `{"favourite", "shown"}`; `404 unknown_title` |
| `GET /api/computer/apps/devices` | the app at the start of each device's session; `id` is specific to this list |
| `PUT /api/computer/apps/devices/{id}` | `{"launch": {"kind", "target", "close_at_end", "skip_desktop"}}` or `{"launch": null}`; from the catalog only (`400 unknown_app`) |
| `GET`, `PUT`, `DELETE /api/computer/share` | `enabled` (“Allow sharing”), `guests_speak` (current share); the share; stop it |
| `POST /api/computer/share/code` | new code |
| `POST`, `DELETE /api/computer/share/guest/{id}` | `{"role"}`; remove |
| `POST /api/computer/share/guest/{id}/{action}` | `accept`, `refuse` |
| `GET`, `PUT /api/computer/lend` | `enabled`, `steam`, `apps` (from the catalog, or already allowed), `host_name`, `duration` (a new loan's “Suggested duration”: `3600`, `7200`, `14400`, or `null` for no limit) |
| `GET /api/computer/lend/friends` | name, time slots, last game |
| `PUT /api/computer/lend/friends/{id}` | `{"slots": […]}` |
| `GET`, `PUT /api/computer/recordings` | `allowed`, `keep_days` (`7`, `30`, `90`, `0`), `folder` (empty: Videos › KyberNow; otherwise inside the home folder, `400 bad_folder`) |
| `GET`, `DELETE /api/computer/recordings/files/{name}` | play (`Range`, `?download=1`), delete. **Every `.mp4` in the chosen folder**, not only the Station's own: as in Admin |
| `GET`, `PUT /api/computer/update` | `channel` (`stable`, `beta`); install: `/api/stream/station/update` |
| `GET /api/computer/devices` | each one's name and role, `you`, `can_trust`, `can_leave`; never an account or an identifier |
| `PUT /api/computer/devices/{id}` | `{"role": "trusted"}`, or `"added"` for itself; on the network only |

**When it applies.** Displays and sound: at the next connection; a session in progress keeps its own. Kyber reads `sound.quality` and `share.enabled` when it starts: the answer says `restart_pending`. Everything else: right away. The right and the loan are checked when acting, once the whole request has arrived.

**Refusals**: `{"error": <text in the app's language>, "code"}`.

| | |
|---|---|
| `401 unauthorized`, `token_expired`, `bad_token` | account or token refused |
| `403 not_trusted` | not trusted, or no longer |
| `403 no_right` | KyberNow account without the Administer right |
| `403 network_only`, `admin_only` | do it on site, or in Admin |
| `403 relay_forbidden` | page served by the relay; or an older Station reached through the relay |
| `409 lent` | change during a loan |
| `409 session` | someone is using the computer (`device`) |
| `409 confirm` | to confirm first: the text says what it changes |
| `409 fixed` | a role that can't be changed |
| `400 bad_request`, `unknown_app`, `bad_folder`; `404 unknown_…` | value refused; no longer there |
| `408`, `413 bad_request` | body incomplete after 10 s, or larger than 256 KiB |
| `404` without `code` | the Station doesn't know this route |
| `429 locked` | too many attempts (`retry_after`) |

Admin's activity feed says who changed what (“Setting changed from {device}: Displays”).

### Not there yet

Drawn in [REGLAGES.md](refonte-0.90/REGLAGES.md), with nothing behind them today. On the computer's side, each lot adds its setting, its route here and its line in `routes.rs`.

| Setting of the computer | Where |
|---|---|
| Gamepad as seen by games | feature 5, after its study |
| The picture of each video in “Latest videos” | to be created in the Station: today, the name, date, length and size |
| Stopping a recording from the computer's icon | to be created in the icon ([SYSTEME.md](refonte-0.90/SYSTEME.md)) |

On the device's side, no right is involved: these settings are missing from the core or the apps.

| Setting of the device | Where |
|---|---|
| Frames per second (like this screen, 60, 30) | to be created in the core: today, the rate follows the resolution |
| Enlarging the picture to the screen's size | feature 10 |
| Sharpness | feature 10, with the enlarging |
| Interface sounds | sounds lot, listened to by the author before anything is wired |

### In Admin only

Accounts and users, removing a device or a right, invitations, friends' accounts (login, password, adding, suspending, removing), relay and remote Admin, port and addresses, encoder and engine, configuration file, previous version, logs, Admin's password, an app picked by its file, a recording folder on another drive. For Admin: `GET /api/rights`, `PUT /api/rights/{id}` `{"role", "key"}`, `POST /api/rights/review` `{"trusted": [id]}`; `POST /api/pair/accept/{id}` accepts `{"trust": bool}`.

## Rights table

Every Admin route is classified in `server/admin/src/routes.rs`. A route missing from the table is refused, even to Admin, and fails the tests.

| Who | Connect | Settings | Restart, update | Lend | Admin, local routes |
|---|---|---|---|---|---|
| Nobody | no | no | no | no | no |
| By invitation, added device | N T | no | no | no | no |
| As before | N T | no | N | N T | no |
| Trusted | N T | N T | N | N T | no |
| KyberNow account, Session right | N T | no | no | no | no |
| Account, Administer, no decision | N T | no | N T | N T | no |
| Account, Administer, trusted | N T | N T | N T | N T | no |
| Account, Administer, withdrawn in Admin | N T | no | no | no | no |
| A loan's friend, a share's guest | no | no | no | no | no |
| Admin's session | N | N | N | N | N |

N: local network. T: the app's tunnel through the relay, with “Away-from-home access” on. **Never the settings through a page served by the relay** (`admin_http`, `browser_tls`), except “Remote Admin”, which has its own session. A Kyber account doesn't restart the Station through the relay, even a trusted one ([relais.en.md](relais.en.md)).

**During a loan**: the borrower can reach nothing here. A trusted device reads the settings, doesn't change them, and can take the computer back. Admin stays open.

**From the computer's tray icon**, accepting a device, lending, sharing a display, restarting and updating the Station require that nobody else is at the keyboard remotely without this right: neither an added or invited device, nor a share guest who plays, nor a loan's friend. Otherwise, use Admin. Kyber says who is connected. If it doesn't answer, nobody gets in through the icon; restarting and updating remain possible. A connection given up before the picture doesn't count. Kyber knows the KyberNow account, not the device: all of that account's devices must have the right.

“Accept” and “Lend” stay in the tray icon, and the host manages guests there even when one of them has the keyboard: the icon relies on the sessions in progress when asked.

## Withdrawal

Everything goes through a single function, `cut::access` (`server/admin/src/cut.rs`): it closes the relay first, then what Admin holds (session, places, loan), then the sessions in Kyber. If Kyber doesn't answer, the rest is already closed, and it is told again until it is done. If it restarts and forgets its refusals, it hears them again for as long as the device's last token can be used (130 seconds). A short refusal never shortens a longer one. The withdrawal is decided on the account and the entry of the device in session, and closes the name its session has in Kyber.

- **A right**: every request reads the role again. The next one is refused, current token included.
- **A device, an account, an expired invitation**: its account is deleted, its session is closed in Kyber, which refuses it until it has read its accounts again (the order is renewed until then, even after Admin restarts: `pending-access.json`); it no longer reaches Kyber or the network's consoles through the relay. Displays and sound come back within 20 seconds.
- **Kyber reads its accounts again** by restarting, as soon as it serves nobody: Admin asks it first (`GET /kybernow/sessions`), because after a restart of Admin alone, only Kyber knows about the session in progress. If it stays silent, it is restarted after a minute. Started again in the meantime (computer restarted), it has already read everything: nothing more. Unreadable waiting list with no copy: it reads everything again.
- **An account deleted then created again under the same name** is no longer a removed account: it waits for its access, and Kyber refuses the old password until then.
- **A blocked KyberNow account**, accounts turned off or the Station detached: the session ends, and so do its place in a share and its loan. The same account's other devices may have to wait two minutes before reconnecting.
- **An end that was asked for** (Admin, another device taking over): the app has 20 seconds to finish, during which its authorisation through the relay is no longer renewed; then it is cut. The device keeps its access and can come back.
- **A takeover**: the app that hasn't answered within 7 seconds is closed in Kyber, without a refusal.
- **A loan that starts**: whatever the devices keep open ends, with or without a session in progress. The session has 7 seconds to finish; Kyber refuses its account until the loan ends, password included, and that refusal is then lifted at once.
- **A device that is no longer trusted**: its session goes on.
- **A device added again**: its previous access is cut the same way.
- If the disk refuses the write, the withdrawal still applies and Admin shows the error; a right being granted is not.
