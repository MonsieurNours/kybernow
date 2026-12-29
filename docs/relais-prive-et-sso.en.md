# Private relay, SSO and switching accounts

English · [Français](relais-prive-et-sso.md)

Scoping. Status: **validated by the author on 02/12/2026**; parts 1 and 2 coded on 02/12/2026 (relay: `src/accounts/sso.rs`, `web/sso_pages.rs`, migration 12); part 3: relay, tunnel and Admin coded on 02/12/2026 (`tunnel/src/device.rs`, `src/approval.rs`, `src/gestion.rs`), core and apps to follow; part 6 (SSO and accounts, feedback of 03/12) decided on 08/12/2026 and coded in the relay on 08/12/2026 (migration 13); after feedback from a hotel owner who hosts his own relay (shared reception computers, used to Parsec). Interface rules will move to [link-ui.en.md](link-ui.en.md) once validated; accounts stay described in [comptes.en.md](comptes.en.md).

## The author's decisions (02/12/2026)

| Topic | Decision |
|---|---|
| Third-party sign-in | **OIDC SSO set per relay** (Entra ID, Google Workspace, Keycloak, Authentik…): “Sign in with {provider}” on the relay's pages. Nothing on share.kybernow.app (no consumer Google or Apple: the App Store would require Sign in with Apple) |
| “Another relay…” | Apps **reach the relay first** and say what it is, like the installers (“Relay reached”), then the usual sign-in |
| Relay without accounts | **Approved devices** mode: each new device waits for the relay manager's approval |
| Shared computer | **“Switch account”** on the home screen and in the icon menu; no “Shared computer” setting |

## 1. “Another relay…” checked

Today the app only reads the address, then opens the sign-in page; a relay without accounts, or down, is only found out afterwards. From now on, every app (Mac, iPhone, iPad, Apple TV, Windows, Android, Android TV, Linux, LG) does as the Station installers do.

- **The core**: `account::probe(relay) -> RelayProbe { version, accounts, approval, sso }`, through `GET /v1/health`, which now reports `accounts` (true or false), `approval` (approved devices) and `sso` (the providers' names). An older relay doesn't report them: `accounts` is then read through `GET /v1/keys`, as the installers do. Fingerprint of a self-signed relay: as for the core's other calls.
- **The field** “Relay” checks while typing (450 ms after the last key, like the installer):

| State | Text | “Continue” |
|---|---|---|
| checking | “Checking…” | disabled |
| accounts | “Relay reached · version {version} · accounts on” | enabled: usual sign-in |
| no accounts | “Relay reached · version {version} · no accounts” and the help “This relay has no KyberNow accounts. Your computers use it through their Station (Admin › Away from home).” | disabled; with approved devices: “Request access” (section 3) |
| silent | “The relay doesn't answer.” | disabled |
| something else | “This isn't a KyberNow relay.” | disabled |
| address | “Unreadable relay address.” | disabled |

- The TV code (Apple TV, Android TV, LG, Linux in living-room mode) goes through the same check before showing its code.
- 0.11.10's `erreur=sans_comptes` return stays, for an older app and for a relay that turns its accounts off in the meantime.

## 2. OIDC SSO per relay

A relay's manager plugs in their company's identity provider. Its sign-in pages offer “Sign in with {provider}” above the form; apps have nothing new to do (sign-in already happens in the system browser).

- **Settings** (`relay.toml`, one block per provider; with docker compose, one provider through `.env`):

```toml
[[accounts.sso]]
name = "Hôtel Les Lignes"                    # the button: “Sign in with Hôtel Les Lignes”
issuer = "https://login.microsoftonline.com/<tenant>/v2.0"
client_id = "…"
client_secret_file = "/config/sso_secret"
domains = ["leslignes.fr"]                   # accepted addresses; empty: all
only = false                                 # true: no more password for these domains; a single
                                             # provider with `only`: /compte/connexion goes straight to it
                                             # (?motdepasse=1: the full page, for accounts outside the domains)
strict = true                                # false: skips the domain check — any address verified
                                             # by the provider is accepted (SSO_STRICT=off)
```

  `.env`: `SSO_NAME`, `SSO_ISSUER`, `SSO_CLIENT_ID`, `SSO_DOMAINS`, `SSO_ONLY`, `SSO_STRICT` (true by default; at `off`, any address verified by the provider is accepted, even outside `domains`, which then only serve `only` and Entra ID, whose directory is trusted only within these domains); the secret in `config/sso_secret` (not a compose secret: a relay updated without that file would no longer start). Return address to declare at the provider: `https://<relay>/compte/sso/retour`.
- **Exchange**: authorization code with PKCE (S256), `state` and `nonce`; discovery through `/.well-known/openid-configuration` and keys through its `jwks_uri` (kept for an hour, read again for an unknown key); ID token checked (RS256 or ES256 signature with ring, already in the relay for passkeys; `iss`, `aud`, `exp`, `nonce`). The relay made no HTTPS call until now: a small client (hyper, tokio-rustls, webpki-roots authorities), limited to the configured provider, 10 s at most.
- **The account**: one external identity (`iss`, `sub`) per account, new table (migration 12). First sign-in: the token's address must be verified (`email_verified`; Entra ID, which doesn't state it, only with `domains` set: without them, the administrator of another directory could give themselves any address) and within `domains`; an account with the same address is linked, otherwise a verified account is created, without a password (“Forgot your password?” gives it one, unless `only`). Neither SMTP nor sign-up needed.
- **Two-factor authentication**: the provider's counts; the session opens in full, as with a passkey. Since 08/12, it is the **session** that counts as two-factor authentication, not the account (section 6).
- **Switching accounts** (section 4): the app asks the provider for `prompt=select_account`, so as not to silently resume the previous person.
- **Out of scope**: automatic membership of organisations (provider groups), SAML, third-party sign-in on share.kybernow.app.

## 3. Approved devices (private relay)

A relay, with or without accounts, can require each new device to be accepted by its manager before going through it. Off by default; `[access] approval = true` (`RELAY_APPROVAL=on` in `.env`).

- **A device identity**: today an app shows the relay only a token drawn at random for each tunnel. Each app creates its own Ed25519 key (kept in the system's key store: Keychain, Android Keystore, Windows store, a private file on Linux), and the tunnel's `Hello` message presents it with a signature over `kn-appareil/1`, the relay's host and the tunnel token, plus the device's name. The relay derives the **device code** from it, eight characters (“KQ7M-4XPA”), the same everywhere. Stations already have a key: their code comes from it.
- **The check**: when an unknown or pending app or Station arrives, the relay refuses with a new refusal, `approval_pending` (or `approval_denied`), and records the request: code, name, kind (app or Station), version, IP address, date. Share guests (code or link, browser included) get through: the host, already accepted, lets them in.
- **The manager**:
  - on the command line: `kybernow-relay appareils` (`liste`, `accepter <code>`, `refuser <code>`, `retirer <code>`);
  - on a relay page, `/gestion`: pending requests, accepted and refused devices; protected by the manager's password (`config/gestion`, compared in constant time, 10 attempts per quarter of an hour), or, with accounts, limited to the accounts listed in `managers`. The relay's log records each new request, with the command to type (no e-mail for now).
  - Decisions are kept in `data/appareils.db` (SQLite, same backup as accounts).
- **In the apps**:
  - when connecting through this relay, the core's texts (`RelayError`): “This relay is waiting for its manager's approval for this device. Device code: {code}.”; refused: “This relay's manager refused this device.”; an app without a key: “This relay only accepts approved devices: update KyberNow Link.”;
  - “Another relay…” on a relay without accounts with approved devices: “Request access” sends the request (`POST /v1/appareils`, same signature), then the app shows the code and “Waiting for the manager's approval…”, checks every 5 s for 10 minutes, and says “Access granted.”;
  - an older app (no key) is refused in this mode; it shows its generic refusal message; “Code of this device: {code}” in the app settings (Accounts);
  - Admin of a pending Station: “Relay unreachable (waiting for the manager's approval, code {code})”.

## 4. Switching accounts

For a shared computer: going from one person to the next without quitting the app.

- **Home screen**: with an account, the account button stays (today it disappears) and shows its name; its menu: “Switch account”, “Manage account”, “Sign out”.
- **Icon menu** (Windows, Mac; Linux has none): a line “Account: {name}” with the same three actions.
- **“Switch account”**: signs out of the account (without “Sign out”'s confirmation: the action already says what it does), then right away opens sign-in on the same relay. With several accounts, you first choose which one to replace.
- **No silent resume**: the sign-in address carries `changer=1`. The relay then always shows the form, even if the browser still has the previous person's session (“You're signed in as {name}.” with “Use another account”, which closes that session in the browser); with SSO, `prompt=select_account`.

## 5. Last relay

Feedback from the same hotelier (02/12/2026): signing out at night and back in the morning without typing the relay's address again or keeping its page open.

- The app **remembers the relay of the last signed-in account**, on this device only (never synced, no secret: the address alone). It's noted at every successful sign-in, whatever the relay.
- With no account signed in, **when that relay isn't share.kybernow.app**, the main “Connect an account” button becomes **“Sign in to {relay}”** / « Se connecter à {relais} » (the address as typed, port included), on the home screen and on the account button; it opens sign-in on that relay directly (system window, or the code on a TV), without going through the relay choice again.
- “Another relay…” stays within reach as before, and the relay choice offers share.kybernow.app: a successful sign-in elsewhere replaces the remembered relay (on share.kybernow.app, the button goes back to “Connect an account”).
- With the relay's SSO and a session still open at the provider, the relay's page comes down to one button: “Sign in with {provider}”.
- Relay: a `docker-compose.yml` older than the image doesn't pass it the SSO_*, RELAY_APPROVAL and RELAY_MANAGERS settings from `.env` (the nightly update takes the image, never the compose file). The compose file carries its revision (`KN_RELAY_COMPOSE`); when it's older than the image's, the relay's log says so at startup.

## 6. SSO and accounts (feedback of 03/12, decided on 08/12/2026)

Feedback from a manager who hosts his relay with an Authentik SSO: an administrator signed in through the provider had to create a useless passkey; “Sign out” in the app then “Sign in to relay…” picked up the previous account without asking anything; a password account couldn't link to a provider identity with another address; the manager had no list of accounts. Coded in the relay on 08/12/2026 (migration 13); **never tried with a real provider** (tests with a fake provider, `web/tests/sso_comptes.rs`).

### An SSO session counts as two-factor authentication

- Two-factor authentication (Owner and Administrator rights of a family or team, the Administer right, moving a computer, the console's “Getting started”) is read on **the session**, no longer only on the account: a browser session opened by SSO counts, as does a device session (an app) approved from such a session. A session opened with a password stays as before: it needs a TOTP or a passkey.
- Outside any session (the creator of an access link, the sweep of synced settings): an account linked to a provider counts, since it signs in with it.
- “Account and security”: “Account protected” in an SSO session; the console no longer asks for a passkey.
- **Remote Admin** (a confirmation at each opening): for an account linked to a provider, “Confirm with {provider}” next to “Confirm with a passkey” (the passkey stays possible). The browser goes to the provider with `prompt=login` and `max_age=300`; on return, `auth_time` must date from the start (2 minutes of slack) and the identity be the one linked to the account; the session records the confirmation, worth **one** opening within 5 minutes: “Sign-in confirmed with {provider}.”, then “Open Admin”. A provider that doesn't ask again: “The provider didn't ask you to sign in again: start again, or confirm with a passkey.”; another identity: “This isn't the {provider} identity linked to your account.”

### Sign-out = KyberNow + SSO

- **The app signs out** (“Sign out”, “Switch account”: the core already calls `POST /v1/devices/revoke`, nothing new in the apps): the relay also closes the web session that had approved this device (system window or a TV's code; recorded on the device at approval). Its hash stays until it expires: when this browser comes back with that cookie, it is forgotten and the sign-in page shows (form, “Sign in with {provider}”), never a silent pick-up. That was the “Sign in to relay.xxx:9443” bug.
- **This browser signs in for real**: a reminder (cookie `__Host-kn_reconnexion`, one year at most) is set at every sign-out, from the app or the pages; with it, “Sign in with {provider}” sends `prompt=login` (with `select_account` for “Switch account”). It goes away at the next successful sign-in.
- **“Sign out” on the relay's pages**: the session closes; opened by SSO, the browser then goes to the provider (`end_session_endpoint` from its discovery, `id_token_hint`, `client_id`, `post_logout_redirect_uri` = `https://<relay>/compte/connexion?lang=…`), which brings it back to the sign-in page; “You're signed out of KyberNow; {provider} signs you out in turn.” A provider without `end_session_endpoint`: the sign-in page directly. The post-logout redirect address **must be declared at the provider** (Authentik: in the OAuth2/OpenID provider, with the redirect address `…/compte/sso/retour`).

### “Link to {provider}”

- “Account and security”, Security section: one row per relay provider. Not linked: “Not linked. Link your {provider} identity to sign in with it, even if its address is a different one.” and “Link to {provider}”; linked: “Linked: you can sign in with {provider}.” and “Unlink”.
- **Link**: the browser goes to the provider (`prompt=login select_account`); on return, the identity (`iss`, `sub`) is linked to the signed-in account, whatever its address (“Your account is linked to {provider}: you can sign in with it.”). An identity already linked to another account is refused: “This {provider} identity is already linked to another account.” Linking by same address at first sign-in (section 2) stays.
- **Unlink**, only if a way to sign in remains (a usable password, a passkey, or another linked provider): “Your account is no longer linked to {provider}.”; otherwise: “First add a password or a passkey: without {provider}, you couldn't sign in any more.”

### The relay's accounts, for its manager

- **`/gestion`** exists as soon as the relay has accounts or approved devices: the home page (the computers connected, those a session goes through, the pending requests), “Devices”, “Accounts”, “Teams”, “SSO” (“Test sign-in” follows the real path at the provider, without opening a session or creating an account) and “Version”. A personal computer has no name there, only the device code; a family doesn't appear. Same entry everywhere: the manager's password (`config/gestion`) or an account from `managers`.
- The list: name, address, “SSO” or “Password or passkey”, “Signed in {duration} ago” / “Signed in on {date}” / “Never signed in”, “Suspended”.
- **Suspend** (reversible): web and device sessions closed, sign-in refused (password, passkey, SSO) with “This account is suspended by this relay's manager. Ask them to turn it back on.”; computers, rights and data kept. **Turn back on** reopens it.
- **Delete…**: a confirmation page (“Delete this account?”, what goes, “Delete for good”, “Cancel”), then the same effects as the person's own “Delete account”: everything is erased, its computers are detached and told, the “Account deleted” email goes out (if the relay sends emails).
- **Give back team management** (29/12/2026), on an account whose password was reset by email and whose earlier passkey is awaited ([comptes.en.md](comptes.en.md)): the same confirmation, an email to the account, a line in the log.
- **Remove the code app** (29/12/2026), on accounts that have one: a confirmation (“First check, other than by email, that this person really asked for it.”), then the app, its recovery codes and the trusted browsers go; an email to the account, a line in the log. Password, passkeys, sessions, computers and rights don't change. It is the only way to remove it without its code or the account open: email is never enough.
- An account from `managers` changes nothing about itself here: “You can't change your own account here.” Whoever enters with the manager's password, which belongs to no account, can change them all, their own included. While its earlier passkey is awaited, a `managers` account can't enter, except with a session opened through SSO.
- **On the command line**, like `appareils`: `kybernow-relay comptes liste`, `suspendre <address>`, `reprendre <address>`, `verifier <address>` (“Give back team management”, also for a lone manager who lost their passkey), `supprimer <address> --oui`. From the command line, a deleted account's computers learn it at their next connection, and no email goes out.
- Last sign-in: recorded at each successful sign-in; for accounts from before migration 13, taken from the log.

### Texts

The French and English texts are in the table of the French version ([relais-prive-et-sso.md](relais-prive-et-sso.md), section 6, “Textes”).

### How (relay)

- Migration 13: `sessions.sso` (issuer), `sessions.id_token`, `sessions.sso_confirmed_at`; `devices.web_session`, `devices.sso` and the same on `device_codes`; table `ended_sessions` (hash, expiry); `accounts.suspended_at`, `accounts.signed_in_at` (taken from the log).
- Two-factor authentication: `Account::sso_session` (set by the browser's or device's session), read by `Store::has_two_factor`; `Store::account_at_rest` outside a session.
- SSO: `sso::Ask` (`prompt`, `max_age`), `Identity::auth_time`, `Provider::logout_url`; the exchange carries its reason (`connexion`, `confirmer`, `lier`) in its signed cookie.
- Tests: `web/tests/sso_comptes.rs` (fake provider, fake browsers); never with Authentik, Entra ID, Keycloak or Google for real.

## Proposed order

1. Relay check (core, `/v1/health`, every app) and “Switch account”: low risk, useful right away.
2. OIDC SSO (relay only).
3. Approved devices (relay, tunnel, core, every app, Admin): the biggest piece, with a new version of the tunnel protocol.

## Settled questions (02/12/2026)

1. The `/gestion` page without accounts: protected by the manager's password; with accounts, by the accounts in `managers`.
2. Stations wait for approval like apps: a truly private relay.
