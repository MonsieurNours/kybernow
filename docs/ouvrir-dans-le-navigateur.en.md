# Open in the browser, from the relay

English · [Français](ouvrir-dans-le-navigateur.md)

In “Your computers” and in the relay's management, “Open in the browser” leads to the computer's web client (`/link/`), served by its Station, in a new tab.

## The principle

Opening takes **two proofs**, given to the Station, which decides alone:

1. **a screen token** from the relay: which account, which rights on this computer, now;
2. **this person's key for this computer**: a passkey added from Admin on site, checked by the Station.

The account alone opens nothing, and neither does the key alone. What this opens is a **screen session**, never Admin.

## Who opens what

| Who | What the relay shows | What it opens |
|---|---|---|
| Owner | Open in the browser | the desktop |
| Owner or Administrator of the team, two-step verification done in this session | Open in the browser | the desktop |
| “Open the desktop” | Open in the browser | the desktop |
| “Watch” only | Watch in the browser | the screen, as a spectator, through sharing, as in the apps |
| “Join your shares” only | Join in the browser | a guest seat; with no sharing open, the page waits for it |
| “Borrow to play” only | what exists today | left for later |
| “Manage” only | Open Admin, as today | not the screen |
| No right | “You have no access”, and who can open it | nothing |
| Relay management, with an account | the same as that account | nothing more |
| Relay management, with the manager's password | no button | nothing: there is no account |
| Relay without accounts | no button | nothing: sharing and lending codes are enough |
| Guest with a code, friend with a loan | unchanged | unchanged |

The strongest right wins. In the management pages, a computer this account has no right on has no button, and no more information than today.

**New device: coming later.** The sentence saying what the key protects will be written with that decision.

## The keys

- **One key per person**: linked to an account as soon as it is added. It works for nobody else.
- **One use**: “screen only”, or “Admin and screen”. A screen key never opens Admin, even with an account that manages. The same key opens, watches and joins.
- **Adding it**: in Admin opened on site, for you or for anyone with a right on this computer, even if they never came: Admin asks the relay for the list. Admin asks for its password again, and refuses while someone holds the keyboard remotely (the icon's rule, [droits.en.md](droits.en.md)).
- **The adding link** (or its QR code) works once and lasts 10 minutes. It opens **from anywhere** during that time, so the person can open it on their phone. An added key is therefore useless until the host has **confirmed** it in Admin, on site, where they see who it is for, the device and the time. A short code, drawn by the Station, shows on the device that just added it and in Admin: the host confirms the right one. Never confirmed, it is forgotten after 24 hours. Adding never replaces a key already known.
- **Keys already added**: they keep Admin as today. For the screen, each is first linked to an account, on site.
- **Where they are kept**: screen keys, keys to confirm and the link between a key and an account have their own file, `relay/screen.json`. The Admin keys' file keeps its shape. A missing link is confirmed again on site: when in doubt, the key doesn't open the screen. Detaching the computer removes the screen keys, and makes the Admin ones, linked to an account or not, unusable until a new link, on site.
- **On the phone**: one identifier per account and per use for the screen, apart from Admin's. Two people, or two uses, never replace each other. Admin keeps the Station's identifier, the same as before, so its keys still work after going back to the previous version; a phone that already has one says so instead of replacing it.
- **Removing a key**, from anywhere, closes the sessions it opened.
- Ten Admin keys at most, as today; twenty screen keys, five per account.
- **No new switch**: without a key, nothing opens. “Access away from home” and “Accept KyberNow accounts” must be on. “Remote Admin” can stay off.

**The key is never remembered**: the browser asks for it each time you open, and again after 30 minutes without touching anything. Reloading the tab doesn't ask for it again. On a shared computer, the phone's passkey (QR code) leaves nothing behind.

## From the relay to the session

| | Where | What happens |
|---|---|---|
| 1 | relay, `POST /compte/ecran` | A form, with its token. Full session, right on this computer, Station connected and capable. Otherwise, a page says why |
| 2 | relay, intermediate page | It leads to the Station, as for “Open Admin”: the browser leaves the relay with a navigation of its own, and the relay's content policy isn't widened |
| 3 | Station, `/api/login/ecran/start` | Through the end-to-end name only. The Station gives the browser a signed `nonce`, in a cookie, and sends it back to the relay |
| 4 | relay, `/compte/ouvrir-ecran` | The return address must be exactly this Station's (`<id>.<tls_zone>`). The relay only goes there if this browser comes from step 1; otherwise it asks |
| 5 | Station, `/api/login/ecran` | The token arrives in the fragment; the page removes it from the address and sends it in the body. The Station checks everything, then asks for the key |
| 6 | Station, the key | Challenge drawn by the Station; origin, name, presence, signature, counter; the key is this account's, confirmed, and for this use |
| 7 | Station | The screen session opens. This browser's Admin session, if it had one, closes, and the other way round |
| 8 | `/link/`, tab | The web client, in the account's name. If someone is using the computer: their name, and “Open anyway”. To open and extend, the Station itself presents Kyber with the current two-minute token: what the page sends doesn't get there |

**The screen token** is another token than the apps' and Admin's: it has its own signature. No other route, in any version of the Station, can read it, and the screen route reads nothing else. It carries the Station, the account, the browser, the screen rights only (open, watch, join), its purpose (“open” or “continue”) and the `nonce`. It works once and lasts two minutes.

**The `nonce`** takes no room in the Station: the cookie carries its value, its expiry and the Station's signature, which checks them on return. A departure without a follow-up leaves nothing. The token only works once: the Station remembers the ones it accepted until they expire.

**The browser** has an identifier of its own, drawn by the relay in a `__Host-` cookie, and different for each account that uses it. It is what Admin shows and what the host blocks: blocking a browser blocks neither the others nor the apps. From the same list, the host also blocks the whole account, even if it only came through a browser. It names, it proves nothing; once erased, it is a new browser.

**The screen session** has its cookie, `__Host-kybernow_ecran`: `Secure`, `HttpOnly`, `SameSite=Strict`, in the Station's memory only. Its routes read only that cookie. The relay guard opens nothing but the page, its files, `/api/ecran/*` and the passage to Kyber. All the rest of Admin answers `403`.

**What is never written**: no token, key or cookie in a log, in an address sent to a server or in a referrer (`no-referrer`). The `nonce` does go through the relay's address: it names this departure, and is useless without this browser's signed cookie. In this mode, the web client neither reads nor writes anything in the browser's storage.

## Durations

| | |
|---|---|
| Station `nonce` | 5 min, once |
| Screen token | 2 min, once |
| Waiting for the key | 2 min |
| Kyber token | 2 min, renewed by the heartbeat |
| Check with the relay during the session | every 30 s; with no answer for 2 min, the session ends |
| Tab closed or silent | end after 60 s |
| Without touching anything | 30 min, then the key again. Only a gesture in the page puts the end back: opening, watching or reloading isn't one. A reloaded page starts from the time already spent |
| Screen session | 8 h at most, then the key again |

## What cuts access

Over their control connection, the Station asks the relay for a “continue” token for each session: every 30 seconds, in a single request, with its own limit, apart from the attachment one. The relay also warns, within a second, when the answer for a running session would no longer be the same, whatever the cause, including a command on the server. An expiry writes nothing: it is in the token, and the Station cuts on time, by itself. Time is counted from the token's issue: a clock that is off changes nothing.

**What the relay keeps**: each opening (the computer, the account, the browser, the web session that asked for it), so that a restart ends no session. An opening that can still succeed keeps its place, whatever others arrive; without a follow-up it is erased after 15 minutes, and a session after 9 hours. If the database doesn't answer, the relay gives an error, never “nothing”: “nothing” ends the session.

| Change | Effect |
|---|---|
| Right removed, team or group left | the session ends, within about a second |
| Right expired | the session ends on time |
| “Open the desktop” becomes “Watch” | the session ends; the key reopens it, to watch |
| Account suspended or deleted, password changed | the session ends |
| Relay session that opened the screen closed, expired or replaced by signing in again, SSO included | the session ends; the page says to sign in again then reopen, never “you no longer have access” |
| Key removed, browser or account blocked in Admin, accounts turned off, “Access away from home” turned off, computer detached | the session ends at once, without the relay |
| Unknown certificate in the public logs, or relay that no longer passes TLS through | all screens end and opening is **suspended**, even if “Remote Admin” is off. It resumes on site, in Admin, apart from “Remote Admin”. Admin shows the unknown certificates' numbers, and resuming accepts only those: another one found meanwhile, and nothing resumes |

**Ending means cutting**:

- each open desktop has its own name in Kyber: cutting it touches neither the app nor another browser of the same account;
- giving the desktop back also cuts, even if the screen session stays: its connections close, its name no longer works, the next one gets a new name. The same goes when the right changes, when the page moves to a seat in a share, and when Admin asks for the end without the page answering within 10 seconds;
- the Station closes the page's connections itself, without waiting for Kyber;
- Kyber closes the session and refuses its last token until it expires; if it doesn't answer, the Station tries again until it is done;
- a spectator or guest seat is given back; the displays and the sound come back.

## “Open anyway”

Only for those who can open the desktop, as in the apps, where the last to arrive takes the place. After the key, the Station gives the name and asks for confirmation: “{name}'s session will stop right away.” The agreement holds for **that** session: if someone else took the place meanwhile, the page says so and asks again. Reopening after a cut asks nothing: the desktop you just lost isn't “someone”.

A **loan in progress** can't be cut from here: “Lent until 18:00”. It can't be watched either, as in the apps ([comptes.en.md](comptes.en.md), “Watch”): the page says why, and gives its controls back once the computer is given back. Free or in use, “Watch” and “Join” never cut anyone.

## What the relay sees

- **As today for the apps**: which account opens which computer, when, from where, how much data.
- **In addition**: whether the computer can be opened this way, which accounts have a key, and whether it is free, in use or lent, since when and until when. In memory, while the Station is connected; shown only to those with a right on it. It only tells each person whether they have a key, never who has one. It says “**In use**”: the name can only be read after the key, on the Station's page.
- **Not in what goes through it**: the picture, the keys typed and the name of who is using it are encrypted between the browser and the Station; the key stays with the person.
- **The limit**: alone, without the person using their key, the relay opens nothing. But a browser trusts certificate authorities, and the Station's address depends on the relay's domain. A certificate the Station didn't ask for is published in the public logs: the Station sees it, cuts and suspends, but **after the fact**. A KyberNow Link app checks the computer's fingerprint and doesn't depend on those authorities.
- Account and team log: “Screen opened”, without an address beyond seven days. Admin's feed: who, and “through the browser”.

## The Station's page

It lives on `https://<id>.<tls_zone>`, with the Station's certificate: another origin than the relay. The zone can be under the relay's domain, or on another domain: nothing here depends on either.

- The `nonce` cookie is `SameSite=Lax`: coming back from the relay is a navigation. The session's is `Strict`, set by a call from the page itself.
- Writes and WebSockets require an `Origin` exactly equal to its own, and `Sec-Fetch-Site: same-origin` when the browser says it.
- Content policy on `/link/`, read from the real engine before being enforced: the page's scripts and WebAssembly, the heartbeat `Worker` (`blob:`), the page's pictures and sounds, connections to it alone, no inline style. `frame-ancestors 'none'`. Guests benefit too.
- Opened with `noopener`.

End-to-end encryption and the Station's certificate don't change. The path decrypted by the relay (`<id>.<relay>`) is **never** used for these openings.

**The certificate** is requested as soon as someone adds a screen key, then as long as there is one, even with “Remote Admin” off. A certificate that is still good is always reused; a refused request waits, as today, before the next one. Adding or removing keys restarts nothing, and a given name gets no more than three certificates in seven days, to stay within the authority's limits.

## Too many attempts

- Relay: 10 openings in 15 minutes per account and per network: the same account, from another network, still opens. The page says when to try again. Leaving without the screen opening doesn't count.
- Station: an opening accepts five key attempts; 10 failures in 10 minutes block **the address**, for 10 minutes, for the screen only. **Never the account**: its other browsers, its apps and its network stay open. Three pending openings per account and 16 in all; the oldest gives up its place.
- A token refused for its time doesn't count as an attempt.

## In the page

- With “Open the desktop”, the computer opens as soon as the key is given. With “Watch” only, the screen shows. Leaving goes back to a small page: the computer's state, “Open the computer”, “Watch” or “Join”, and “Leave”, which ends the session.
- It signals to the Station even away from the picture, with how long the person hasn't touched anything. Two minutes before the key is asked for again, it warns over the picture.
- A finished session says why, with “Use my key” when a key is enough, and “Your computers”.
- The page keeps nothing. The account, however, stays signed in on the relay: on a shared computer, the page reminds you to sign out too. Settings last until the tab is closed. The Station's aren't there, nor are recording, sharing and lending, which stay with the host.

## When it doesn't work

A button is never dead: the computer's page, on the relay, says why in its place, to those with a screen right. The “Your computers” list leads to that page.

| Situation | What the page says |
|---|---|
| Off or asleep | Offline. “Wake” will come with its own feature |
| Earlier Station | Update the Station to open it here. No departure |
| No certificate yet | It is being prepared, try again in a moment |
| Lent | It will open once given back |
| No key for this account, even if someone else has one, or not confirmed yet | Add or confirm a key on site, in Admin; meanwhile, open it with KyberNow Link |
| “Access away from home” off, or accounts off | To be turned on in Admin, on the computer |
| Suspended | To be checked in Admin, on the computer |
| Relay without end-to-end passage (another port than 443, passage off) | This relay doesn't allow it; open it with KyberNow Link |
| Computer's clock off by more than 60 s | Set its time. Also said in Admin's feed, as for the apps |
| Key refused, too late, too many attempts | Said on the Station's page, with “Start again” |
| The Station disappears on the way | The relay's page, “Offline”, with “Try again” |
| Browser without passkeys, or that can't read the picture | Said before cutting anyone off |

## Compatibility

| Station | Relay | |
|---|---|---|
| 0.13.5 | new | no button: “Update the Station”. Nothing is sent to it |
| new | 0.13.5 | nothing shows; the departure answers that this relay doesn't allow it |
| new | new | this document |

The Station announces the capability in its control connection; new fields and messages are ignored by earlier versions. Guests, loans and apps don't change. An app keeps its account's rights at the icon near the clock: opening a browser doesn't reduce them. Relay: tables added, without changing the database version, so an older relay can reopen it.

**The list of people, in Admin.** To add a key, Admin, on site only, asks the relay who has a screen right on this computer: neither “Borrow” only, nor “Manage” only. The list names only people its owner already knows: those given access in their own name, and the members of the teams and families they belong to. Access given to another team doesn't say who is in it: Admin only says that other people have access. An account without a name shows as “No name”, never its address. Two people with the same name each get a short mark, the same as on the computer's page on the relay. A 0.13.5 relay doesn't know this request and doesn't answer: after 5 seconds at most, Admin offers the owner and the people who already came to this computer. Someone who never came isn't there, and can't get a key before the relay is updated, or before they first come. The same goes if the relay can't be reached. Admin says the list may be incomplete. Nothing is opened to anyone: the list is for choosing, and the key is always confirmed on site.

## In the code

- **Station** (`server/admin/src/screen.rs`, `screen_keys.rs`, `remote_keys.rs`): screen token, keys, departure, return, session, guard, cuts, certificate, suspension.
- **Relay** (`server/relay/src/accounts/screens.rs`, `accounts/web/screen_pages.rs`): states, pages, browser identifier, screen token, checks during the session. The button is in “Your computers”, on the computer's page, in teams, and in the management pages, where it goes through an account page (`GET /compte/ecran`).
- **Web client** (`server/web/src/link/screen.svelte.ts`, `FromRelay.svelte`, `lib/kept.ts`): the address `/link/?ecran` tells the page to keep nothing, before it reads anything. The Station leads there, and sends back there a browser opening `/link/` with a screen session. For ten minutes after the end, it still serves it the page, to say why the session ended; nothing else.
- **Admin** (`server/web/src/admin/Keys.svelte`): who a key is for and what it opens, the ones to confirm, the browsers and blocking them.

## Tests

- **All routes** of the Station, one by one, with a screen token, with a screen session, then with both and an Admin session: only the ones described here answer.
- **Rights table**: each line of “Who opens what”, with and without a key, with another account's key, an unconfirmed key, a screen key for Admin, an unlinked Admin key.
- **Token**: another Station, another browser, another purpose, replayed, expired, clock off; an app or Admin token presented to the screen.
- **Keys**: two accounts and two uses on the same phone; file read by the previous version, then by the new one.
- **Cuts**: each line of the table, during a session, with and without the relay's notice, a silent Kyber included; the same account's app stays open; delay measured.
- **“Open anyway”**: the occupant changes between the question and the agreement.
- **Page**: frame, another origin, zone under the relay's domain and on another one, cookies, nothing in storage or logs (the test reads the files).
- **Failures**: each line of the table, in a real Chrome, with a local relay, a fake Station then the real Admin.
- **A real Kyber**: opening, extending, giving the desktop back, reopening (`avec_un_vrai_kyber`, run by hand). With the picture, mouse, keyboard and reloading, in Chrome, from a local relay: `server/relay/tests/repetition/image.mjs`, by hand too.
- **A certificate** given by a test authority through the relay, then the whole path in Chrome: `.github/workflows/relais-repetition.yml`.
- **Compatibility**: real 0.13.5 Station and relay, both ways.
- **Bench**: the screens already drawn for “Your computers”, the management pages and the web client.
- By hand before release: a phone as the key of a shared computer, Safari, Firefox, a certificate from a real authority.
