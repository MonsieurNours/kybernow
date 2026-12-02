# Private relay, SSO and switching accounts

English · [Français](relais-prive-et-sso.md)

Scoping. Status: **validated by the author on 02/12/2026**; parts 1 and 2 coded on 02/12/2026 (relay: `src/accounts/sso.rs`, `web/sso_pages.rs`, migration 12); part 3: relay, tunnel and Admin coded on 02/12/2026 (`tunnel/src/device.rs`, `src/approval.rs`, `src/gestion.rs`), core and apps to follow; after feedback from a hotel owner who hosts his own relay (shared reception computers, used to Parsec). Interface rules will move to [link-ui.en.md](link-ui.en.md) once validated; accounts stay described in [comptes.en.md](comptes.en.md).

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
only = false                                 # true: no more password for these domains
```

  `.env`: `SSO_NAME`, `SSO_ISSUER`, `SSO_CLIENT_ID`, `SSO_DOMAINS`, `SSO_ONLY`; the secret in `config/sso_secret` (not a compose secret: a relay updated without that file would no longer start). Return address to declare at the provider: `https://<relay>/compte/sso/retour`.
- **Exchange**: authorization code with PKCE (S256), `state` and `nonce`; discovery through `/.well-known/openid-configuration` and keys through its `jwks_uri` (kept for an hour, read again for an unknown key); ID token checked (RS256 or ES256 signature with ring, already in the relay for passkeys; `iss`, `aud`, `exp`, `nonce`). The relay made no HTTPS call until now: a small client (hyper, tokio-rustls, webpki-roots authorities), limited to the configured provider, 10 s at most.
- **The account**: one external identity (`iss`, `sub`) per account, new table (migration 12). First sign-in: the token's address must be verified (`email_verified`; Entra ID, which doesn't state it, only with `domains` set: without them, the administrator of another directory could give themselves any address) and within `domains`; an account with the same address is linked, otherwise a verified account is created, without a password (“Forgot your password?” gives it one, unless `only`). Neither SMTP nor sign-up needed.
- **Two-factor authentication**: the provider's counts; the session opens in full, as with a passkey.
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

## Proposed order

1. Relay check (core, `/v1/health`, every app) and “Switch account”: low risk, useful right away.
2. OIDC SSO (relay only).
3. Approved devices (relay, tunnel, core, every app, Admin): the biggest piece, with a new version of the tunnel protocol.

## Settled questions (02/12/2026)

1. The `/gestion` page without accounts: protected by the manager's password; with accounts, by the accounts in `managers`.
2. Stations wait for approval like apps: a truly private relay.
