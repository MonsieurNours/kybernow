# The KyberNow relay

English · [Français](README.md)

The relay carries KyberNow over the internet when your device is not on the computer's network: sharing your screen with someone who is elsewhere, or reaching your own computer from a hotel or a train. The contract (tunnel, Admin routes, links, trust) is in [docs/relais.en.md](../../docs/relais.en.md).

The public relay, `share.kybernow.app`, is open to every Station. You can also install your own: a Linux machine with Docker, a domain name, and a single open port, **over TCP and UDP** (443 preferably, see “Ports and the router”).

| File | Contents |
|---|---|
| `src/` | The relay server (`kybernow-relay`): QUIC and TCP connections, Stations and clients, codes, web pages (`pages.rs`, `assets.rs`), accounts (`accounts/`), browser proxy, metrics |
| `assets/` | What the pages embed: stylesheet (`relais.css`, written by hand), Archivo and Martian Mono fonts reduced to Latin, and the copies of the 0.90 brand (`brand/v3`): tokens, pictograms, block, logo and page texts (`textes/`) |
| `tunnel/` | The tunnel crate (`kybernow-tunnel`), shared with Admin and the apps' core |
| `Dockerfile` | The image: built with Rust 1.89, then the binary alone on distroless, without root |
| `docker-compose.yml` | The relay, lego, which obtains and renews the certificate (or copies the one you already have), and updater, the nightly update |
| `update.sh` | What updater runs: the new image, then the compose files never edited (“Updating”) |
| `compose.sha256`, `compose-empreintes.sh` | The digest of each published version of the compose file, `update.sh` and `lego.sh`, carried by the image; the script that rewrites it from the repository's history (to run again after any change to one of them; `cargo test` checks it) |
| `lego.sh` | What lego runs: certificate obtained, then renewed every 12 hours when needed; with `RELAY_CERT_DIR`, certificate copied from another tool |
| `.env.example`, `relay.toml.example` | The settings to copy |

## Installing a relay at home

### 1. What you need

- A Linux machine that stays on, with Docker and `docker compose`.
- A domain name whose DNS zone can be managed through an API (the certificate covers `*.relay.example.org`, which requires a DNS proof): Gandi by default, or any other host supported by lego (Infomaniak, OVH, Cloudflare…, step 4). Or a certificate you already have, handled by another tool (“A certificate you already have”).
- One port open from outside to this machine, **over TCP and UDP**: 443 preferably, otherwise one of your choice. UDP carries the picture; without it, the relay falls back to TCP (fine for watching, less so for playing).

### 2. DNS

Two records pointing to your public IPv4 address:

| Name | Type | Value |
|---|---|---|
| `relay.example.org` | A | your public address |
| `*.relay.example.org` | A | the same address |

Only add an AAAA if the machine really is reachable over IPv6 on the public port. The wildcard name is for the browser: each computer gets its own address, `https://<identifier>.relay.example.org` (with `:<port>` if the public port is not 443).

On public port 443, the browser also goes **end to end** through `https://<identifier>.station.relay.example.org`: the relay passes TLS through as is, and each computer (KyberNow 0.11.8 or later) gets its own certificate from Let's Encrypt, without the relay ever seeing its key ([docs/relais.en.md](../../docs/relais.en.md), “Browser encrypted end to end”). The `*.relay.example.org` wildcard already answers for it; a `*.station.relay.example.org` record to the same address is clearer. If the zone has CAA records, they must allow `letsencrypt.org`.

### 3. Ports and the router

Three ports follow one another, over TCP **and** UDP:

- **the listening port** of the relay on the machine: `RELAY_LISTEN` in `.env`, `0.0.0.0:8443` by default. The image runs without root: it stays above 1024;
- **the public port**, the one devices reach from the internet: `RELAY_PUBLIC_PORT`, the listening port by default. The relay writes it in its links (`/j/<code>` sends to `https://<identifier>.<name>[:port]/link/…`); at 443, addresses carry no port;
- **the router** links the two: it forwards the public port to the machine's listening port.

| Router | `.env` | Address given to Admin | Links |
|---|---|---|---|
| 443 outside → 8443 on the machine (the public relay) | `RELAY_PUBLIC_PORT=443` | `relay.example.org` | `https://relay.example.org/j/123456` |
| 9443 outside → 9443 on the machine | `RELAY_LISTEN=0.0.0.0:9443` | `relay.example.org:9443` | `https://relay.example.org:9443/j/123456` |
| 8443 outside → 8443 on the machine | nothing | `relay.example.org:8443` | `https://relay.example.org:8443/j/123456` |

443 is the simplest for those who share: nothing to remember, and networks that only let the web out let it through. A relay address without a port means 443, in Admin as in the apps.

If devices at home cannot reach the relay by its name (the router does not loop back to the local network), have your local DNS (Pi-hole, the router) give the machine's local address for `relay.example.org` and `*.relay.example.org`; they then reach the listening port directly, which must therefore be the same as the public port, or the router must translate it for them too.

### 4. Access to the DNS host

```sh
mkdir -p ~/kybernow-relay/secrets/dns ~/kybernow-relay/certs ~/kybernow-relay/config
cd ~/kybernow-relay
chmod 700 secrets
touch secrets/gandi_pat secrets/smtp_password   # empty when unused
chmod 600 secrets/gandi_pat
chmod 644 secrets/smtp_password                 # the accounts' SMTP password
```

**Gandi**: in your account, create a personal access token limited to your domain, allowed to manage its technical configuration. Note its expiry date: the certificate stops renewing after it. Write it, alone on one line, in `secrets/gandi_pat`, nowhere else.

**Another host** supported by lego ([the list](https://go-acme.github.io/lego/dns/)): put its code in `.env`, and each variable its page asks for in a file of `secrets/dns` bearing its name, the value alone on one line. For example at Infomaniak, with an API token with the “domain” scope:

```sh
nano secrets/dns/INFOMANIAK_ACCESS_TOKEN   # the token alone
chmod 600 secrets/dns/*
nano .env                                  # LEGO_DNS=infomaniak (once .env exists, step 5)
```

If lego doesn't see the challenge record (a DNS cache, a CNAME on the name), have it ask the host's DNS servers: `LEGO_DNS_OPTS` in `.env` passes options to lego, separated by spaces. At Infomaniak: `LEGO_DNS_OPTS=--dns.resolvers nsany1.infomaniak.com:53 --dns.resolvers nsany2.infomaniak.com:53 --dns.propagation.disable-rns`. A lego variable (its [options page](https://go-acme.github.io/lego/advanced/options/)) goes in `secrets/dns` like the others: `echo true > secrets/dns/LEGO_DISABLE_CNAME_SUPPORT` so it doesn't follow a CNAME.

#### A certificate you already have (Nginx Proxy Manager, certbot…)

If another tool already obtains and renews your certificates on this machine, the relay can take its own from there, **without lego or access to the DNS host**. The certificate must cover **both names**, `relay.example.org` and `*.relay.example.org`: a `*.example.org` certificate does not cover the Stations (the relay's log says so). A wildcard name requires a DNS proof: in Nginx Proxy Manager, create a Let's Encrypt certificate with these two names and “DNS Challenge”. Then, in `.env`:

```sh
RELAY_CERT_DIR=/path/to/nginx-proxy-manager/letsencrypt
RELAY_CERT=live/npm-5/fullchain.pem
RELAY_KEY=live/npm-5/privkey.pem
```

Give `RELAY_CERT_DIR` the whole `letsencrypt` folder, not `live/npm-5`: its files are links to the neighbouring `archive` folder. To find which `npm-…` is the right one:

```sh
for d in $(sudo ls /path/to/nginx-proxy-manager/letsencrypt/live | grep npm); do echo "$d"; sudo openssl x509 -noout -ext subjectAltName -in /path/to/nginx-proxy-manager/letsencrypt/live/$d/cert.pem; done
```

Still create the token file, empty: `touch secrets/gandi_pat`. The `lego` service then copies the certificate for the relay (which runs without root and cannot read root's files), at startup and within 5 minutes of each renewal; it no longer obtains it itself, and the `LEGO_…` lines are unused. `docker compose logs lego` says “recopié pour le relais” (copied for the relay). Skip step 6 and run `docker compose up -d`. If the relay and the other tool are not on the same machine, copy the two files into a folder there yourself, and give that folder to `RELAY_CERT_DIR`.

**The relay does not work behind a “Proxy Host”** of Nginx Proxy Manager, nor behind any other HTTP proxy: it needs TLS untouched, and UDP. If the proxy already holds port 443, give the relay a port of its own, forwarded by the router straight to the machine, over TCP and UDP (`RELAY_LISTEN=0.0.0.0:9443`, address `relay.example.org:9443`); subdomains are then set up at the DNS host only (step 2). Outside port 443, the browser is not encrypted end to end: the relay, your own, decrypts what it carries for it; the apps always stay so.

### 5. The files

The relay image is published with every KyberNow version (`ghcr.io/monsieurnours/kybernow-relay`): there is nothing to compile. You only need four files from this folder:

```sh
mkdir -p ~/kybernow-relay && cd ~/kybernow-relay
for f in docker-compose.yml lego.sh update.sh .env.example; do curl -fsSLO https://raw.githubusercontent.com/MonsieurNours/kybernow/main/server/relay/$f; done
cp .env.example .env
nano .env                   # RELAY_DOMAIN, LEGO_EMAIL, and the ports (“Ports and the router”)
```

The relay receives a lot of UDP packets: give it large buffers (once, as root):

```sh
printf 'net.core.rmem_max=8388608\nnet.core.wmem_max=8388608\n' | sudo tee /etc/sysctl.d/90-kybernow-relay.conf
sudo sysctl --system
ss -ltnup | grep 8443       # nothing should already listen on the listening port (8443 by default)
```

### 6. The certificate, staging first

Read Let's Encrypt's terms (https://letsencrypt.org/repository/), set `LEGO_ACCEPT_TOS=yes` in `.env`, then:

```sh
docker compose up -d
docker compose logs -f lego
```

`LEGO_SERVER` first points to Let's Encrypt's staging server: its certificate is trusted by no browser, but it proves that DNS and the token work, without any risk of being rate-limited. Once `certs/certificates/<domain>.crt` is there, switch to production:

```sh
nano .env                   # LEGO_SERVER=https://acme-v02.api.letsencrypt.org/directory
rm -rf certs/certificates
docker compose up -d lego
```

The relay rereads the certificate on its own (every 30 seconds, if it changed), without restarting; a key that does not match the certificate is refused, and the current certificate kept. lego renews it 30 days before it expires.

### 7. In Admin

On each Station: Admin › Link devices › “Away from home” › “Relay” = the relay's address with its public port: `relay.example.org` for 443, `relay.example.org:9443` for another one. The share panel then says “On the same network or elsewhere…”, and the links carry your relay's address. A code typed in an app goes through the public relay and the relays of computers the app already knows; for a guest who does not know your relay, give the link or the QR code.

Without a real certificate (self-signed relay), the apps work if the address carries the certificate's fingerprint (`relay.example.org:9443#sha256:ab:cd:…`); the browser, though, needs a real certificate.

### Updating

**By itself**: the compose's `updater` service pulls the latest relay image every night (at 4 am UTC, `RELAY_UPDATE_HOUR` in `.env`) and only restarts the relay if it changed. `RELAY_AUTO_UPDATE=no` turns it off. The certificate and settings are not touched. It re-reads `RELAY_IMAGE`, `RELAY_AUTO_UPDATE` and `RELAY_COSIGN_KEY` from `.env` on every run; changing `RELAY_UPDATE_HOUR` takes `docker compose up -d`. Run `docker compose` from the relay's folder: the service sees it at the same path as the machine.

This service controls Docker (`docker.sock`, the same as root on the machine): a tampered image on the registry would go live the next night. Three safeguards:

- `RELAY_COSIGN_KEY=cosign.pub` (a [cosign](https://docs.sigstore.dev/) public key in the relay's folder): a new image is only taken if its signature checks out; otherwise the relay stays as it is and the `updater` log says so;
- `RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay@sha256:…`: the image is pinned, `updater` does nothing; you change the digest by hand;
- an image built on the machine (see "From source") is never replaced.

**By hand**, whenever you like:

```sh
docker compose pull
docker compose up -d
```

**The compose file too** (since December 2026, revision 3): the relay image carries `docker-compose.yml`, `update.sh` and `lego.sh`, and the SHA-256 digest of each of their published versions. After taking a new image (signature checked if `RELAY_COSIGN_KEY` is set), `updater` compares the folder's files: a file never edited (its digest is known) and older (for the compose file, its `KN_RELAY_COMPOSE` revision) is replaced, the old one kept as `.bak` (`docker-compose.yml.bak`…), then `docker compose up -d` restarts what changed. If one of them was edited by hand, nothing is replaced: the `updater` log says so (`docker compose logs updater`), and so does the relay's (“docker-compose.yml plus ancien que le relais”, docker-compose.yml older than the relay); carry your changes over to the new one (`docker compose cp relay:/usr/share/kybernow-relay/docker-compose.yml docker-compose.yml.nouveau`). `.env`, `config/`, `secrets/` and `data/` are never touched. For this, `updater` sees the folder read-write (it already controlled Docker).

**Once, with an earlier compose file (revision 1 or 2)**: its `updater` sees the folder read-only and can't replace itself. The relay's log gives the command; from the relay's folder, after the image update:

```sh
docker compose cp relay:/usr/share/kybernow-relay/update.sh /tmp/kybernow-update.sh && sh /tmp/kybernow-update.sh compose
```

It makes the same comparison as at night (nothing is replaced if a file was edited), then `docker compose up -d`. After that, everything follows by itself.

With a pinned image or one built on the machine, nothing is taken: fetch the files yourself (`for f in docker-compose.yml lego.sh update.sh; do curl -fsSLO https://raw.githubusercontent.com/MonsieurNours/kybernow/main/server/relay/$f; done`) when the relay's log says “docker-compose.yml plus ancien que le relais”. Since December 2026 (after 0.11.9), the compose file uses lego v5: fetch `lego.sh` with it (the previous `lego.sh` doesn't work with lego v5). On its first pass, `lego.sh` moves the lego v4 files (`certs/`) to the lego v5 format (`lego migrate`, once); if lego's log says it failed, run the command it gives.

**From source**, without the published image: clone the repository, put `RELAY_IMAGE=kybernow-relay:local` in `.env`, then, in `server/relay`, `docker compose build relay && docker compose up -d`. The nightly update sees an image built on the machine and does not replace it. The image is built with the machine's network (`network: host`): behind a local DNS (Pi-hole, unbound), Docker's build network does not resolve names. `RELAY_IMAGE` in `.env` picks another image (a specific version, `…:0.8.0`).

### Going back to the previous version

Pin it in `.env` (`RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5`), then `docker compose up -d`, with no service name. A relay refuses to start on a database from a newer version than its own: back up `data/`, database and keys together, before each update.

**From 0.90 to 0.13.5**, the database reopens as it is, and 0.90 picks it up again afterwards. One thing to know: 0.13.5 can give out again the number of the most recently created account if it is erased meanwhile, by hand or because it was never verified. The next account then takes its identity with the Stations, along with what they had kept about it (keys, blocks). 0.90 never gives a number twice. So stay on 0.13.5 as briefly as possible, and erase no account there. The full steps, backup included: [docs/relais-public-0-90.en.md](../../docs/relais-public-0-90.en.md).

## Settings

Environment variables (`docker-compose.yml`) take precedence over `config/relay.toml` (template: `relay.toml.example`).

| Variable | Default | Role |
|---|---|---|
| `KN_RELAY_DOMAIN` | `share.kybernow.app` | The relay's name; Stations are served under `<id>.<name>` |
| `KN_RELAY_LISTEN` (`RELAY_LISTEN` in `.env`) | `0.0.0.0:8443` | Listening address, TCP and UDP |
| `KN_RELAY_PUBLIC_PORT` (`RELAY_PUBLIC_PORT`) | the listening port | Announced public port, when the router translates it: the one in `/j/<code>` links and `https://<id>.<name>` addresses, without a port when it is 443 |
| `KN_RELAY_TLS_ZONE` (`RELAY_TLS_ZONE`) | `station.<name>` | The zone whose TLS passes as is to the Stations (`https://<id>.<zone>`); `off` turns it off. Announced only on public port 443; never the relay's own name, which its wildcard certificate covers |
| `KN_RELAY_CERT`, `KN_RELAY_KEY` | `/certs/certificates/<name>.crt` and `.key` | lego's certificate, or the one it copies (`RELAY_CERT_DIR`) |
| `KN_RELAY_BANLIST` | none | Ban list, reloaded live |
| `KN_RELAY_METRICS` | `127.0.0.1:9464` | Metrics and `/healthz` (`off` to turn off; the image's health check needs it) |
| `KN_RELAY_EGRESS_ALERT_MBPS` | `0` | Warning in the log above this bitrate |
| `KN_RELAY_GLOBAL_CAP_MBPS` | `0` | Global cap on relayed packets (`0`: none) |
| `KN_RELAY_CONFIG` | `/config/relay.toml` | The settings file |

The limits (`[limits]` in `relay.toml`) follow [docs/relais.en.md](../../docs/relais.en.md#relay-limits-and-protections): code lookups (10 per minute and 60 per hour per address, 30 per minute per /24 or /48, 600 per minute overall), QUIC connections (16 per address, 60 handshakes per minute, 4096 overall, address validation above 100 handshakes per second), TCP (32 per address, TLS and headers within 10 s, 16 KiB of headers), 4 Stations per address, 20 Station connections per minute per address, 8 clients per Station with 2 per address (`clients_per_station_per_ip`), a client sent away after 30 s with no flow or connection (`client_idle_secs`) and, at a full Station, the oldest idle client giving its seat, 4 UDP flows per client, 4 codes per Station. No bitrate cap by default.

## Accounts

KyberNow accounts ([docs/comptes.en.md](../../docs/comptes.en.md), batch 1): sign-up (with the “terms and privacy” box), address verification (link valid for 24 h or six-digit code), sign-in, two-factor authentication (authenticator app, recovery codes, “Don't ask again on this device for 30 days”), passkeys, forgotten password, and the account page (`/compte`: address, security, passkeys, open sessions, data export, account deletion). **Off by default**: without them, `/compte` says this relay has no accounts and still works, through Admin; an app's “Another relay…” comes back from it with “This relay has no KyberNow accounts.”.

An invitation (to a computer, a family or a team) left unanswered **disappears 30 days after it was last sent**, address included: to invite the person again, add them again.

Once signed in, the **account space** ([docs/comptes.en.md](../../docs/comptes.en.md), “The account space”): your computers, a menu (Computers, People, Families and teams, Account), a welcome tour (`/compte/bienvenue`) and script-free panels; `KN_PAGES_DIR=<folder> cargo test ecrire_les_pages -- --ignored` writes every page to look at without a relay.

The pages are the relay's (`https://<name>/compte/connexion`, `/compte/inscription`, `/compte/verifier`, `/compte/proteger`, `/compte/code`, `/compte/oubli`, `/compte/nouveau-mot-de-passe`, `/compte`, `/compte/supprimer`), and the space's console (`/compte/ordinateurs`, `/compte/ordinateur/…`, `/compte/personnes`, `/compte/familles`, `/compte/organisation/…`, `/compte/invitations`, `/compte/lien/…`, `/compte/ouvrir-admin`), in French and English; they are the only ones taking POST (forms of 16 KiB at most, read within 10 s), along with the devices API (`/v1/devices/…`, `/v1/access`, `/v1/settings`, in JSON). Their scripts come from the relay (`script-src 'self'`): `/assets/passkey.js`, which calls WebAuthn and sends the answer through the page's form, `/assets/tz.js`, which gives end dates the browser's time zone, and `/assets/compte.js`, which copies a link or a token shown only once. Without them, the passkey buttons don't show, end dates follow UTC, and everything else works.

With accounts, the relay also serves `/conditions` and `/confidentialite`: the service's terms of use and privacy policy ([docs/juridique](../../docs/juridique/README.en.md)), **drafts** marked as such, copied into `assets/legal/` (a test checks the copies follow `docs/juridique`). These are the public relay's texts: a relay run by someone else must replace them with its own. Without accounts, `/confidentialite` stays the `/privacy` page.

```sh
mkdir -p data && sudo chown 65532:65532 data      # the database and key, owned by the image's user
nano config/relay.toml                             # [accounts] enabled = true (template: relay.toml.example)
docker compose up -d relay
```

- **Database**: SQLite, `/data/accounts.db` (`database`), migrations at start-up. Back up the `data/` folder along with the key. Rotation: `prune-backups.sh FOLDER` lists the `data-…-YYYYMMDD-HHMMSS.tar.gz` backups that are 29 days old or more, without erasing anything; `--effacer` erases them for good, even the last one. Run it every day (cron): a deleted account must disappear from backups within 30 days. The script makes no backup.
- **Key**: `/data/secret.key` (`secret_key`), created at first start (64 hex digits, readable by the relay only). It encrypts the two-factor secrets (AES-256-GCM) and signs the cookies: losing it turns two-factor authentication off for every account.
- **Email**: `[accounts.smtp]` (`host`, `port`, `starttls`, `user`, `password_file`, `from`), over TLS (rustls). The password goes in a file. With docker compose: `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER` and `SMTP_FROM` in `.env`, the password in `secrets/smtp_password` (`chmod 644` for the image's user 65532; the `secrets/` folder stays at 700). With SendGrid: `smtp.sendgrid.net`, port 587, user `apikey`, the API key as password, and a sender verified at SendGrid (authenticated domain). Without SMTP, no sign-up, no verification and no forgotten password: the administrator creates the accounts, already verified:

  ```sh
  docker compose exec relay kybernow-relay accounts add ana@example.org --name Ana
  # then type the password (visible); or --password-file /config/password
  ```

  For App Review, the demo account (no two-factor authentication, and it cannot add one; Session right on the Station; see [docs/comptes.en.md](../../docs/comptes.en.md), “Demo account”):

  ```sh
  docker compose exec relay kybernow-relay accounts demo app-review@kybernow.app --station PC-DE-MATTHIEU --name "App Review"
  ```

- **Passkeys** (WebAuthn): verified by the relay on `ring` (ES256, Ed25519, RS256; no attestation requested; user verification required, so a passkey counts as two-factor authentication). The relay's WebAuthn identifier is the host name of `public_url` and the expected origin is `public_url`: a passkey created on `share.kybernow.app` only works there. Challenges signed with the relay's key, bound to the browser, valid for 10 minutes and single-use; at most 20 passkeys per account; an email on every addition.
- **Account data**: “Export my data” gives a JSON file (`kybernow-compte.json`: account, accepted terms, security without secrets, sessions, attached computers, connected devices, log). “Delete the account” asks again for the password or a passkey, then erases the account and everything that belongs to it (its computers are detached, its devices disconnected); the backups of the `data/` folder must rotate within 30 days. An account never verified is erased seven days after sign-up. The version and date of the terms and privacy policy accepted are kept on each account.
- **Security**: `__Host-kn_session` cookie (`Secure`, `HttpOnly`, `SameSite=Lax`), 256-bit token stored as a hash; signed CSRF token in every form, forms from another site (a Station's Admin included) refused; Argon2id passwords (at least 10 characters, known passwords refused); 10 sign-in attempts per IP address and 5 per account in 15 minutes (same for codes; only failures count); identical answers whether an account exists or not. The logs hold neither email addresses nor tokens; the accounts' audit log (in the database) erases IP addresses after 7 days.
- **Settings from the environment**: `KN_RELAY_ACCOUNTS` (`on` or `off`, `RELAY_ACCOUNTS` in `.env`), `KN_RELAY_ACCOUNTS_DATABASE`, `KN_RELAY_ACCOUNTS_SECRET_KEY`, `KN_RELAY_ACCOUNTS_PUBLIC_URL`, `KN_RELAY_SMTP_HOST`, `KN_RELAY_SMTP_PORT`, `KN_RELAY_SMTP_STARTTLS`, `KN_RELAY_SMTP_USER`, `KN_RELAY_SMTP_PASSWORD_FILE`, `KN_RELAY_SMTP_FROM`, `KN_RELAY_SSO_NAME`, `KN_RELAY_SSO_ISSUER`, `KN_RELAY_SSO_CLIENT_ID`, `KN_RELAY_SSO_CLIENT_SECRET_FILE` (`/config/sso_secret` by default), `KN_RELAY_SSO_DOMAINS`, `KN_RELAY_SSO_ONLY`, `KN_RELAY_SSO_STRICT`.

### Signing in with your company (SSO)

With accounts on, the relay can offer “Sign in with {your company}” on its sign-in pages, through the company's identity provider over OpenID Connect: Entra ID (Microsoft 365), Google Workspace, Keycloak, Authentik… ([docs/relais-prive-et-sso.en.md](../../docs/relais-prive-et-sso.en.md), 2). Apps have nothing to set: sign-in already goes through the browser.

1. At the provider, create an OpenID Connect web application (“client”), with the return address `https://relais.exemple.org/compte/sso/retour`, the post-logout return address `https://relais.exemple.org/compte/connexion` (with or without `?lang=fr` / `?lang=en`, depending on what the provider accepts) and the scopes `openid`, `email`, `profile`. Note its identifier, its secret and the issuer (Entra ID: `https://login.microsoftonline.com/<tenant>/v2.0`; Keycloak: `https://<host>/realms/<realm>`).
2. The secret, alone on one line, in `config/sso_secret` (`chmod 644`, readable by the image's user 65532).
3. In `.env`: `SSO_NAME` (the button's name), `SSO_ISSUER`, `SSO_CLIENT_ID`, and if needed `SSO_DOMAINS` (accepted domains, comma-separated; empty: all), `SSO_ONLY=on` (no more password for these domains; with a single provider, `/compte/connexion` then goes straight to it, and `/compte/connexion?motdepasse=1` keeps the full page for accounts outside these domains, where the SSO error pages also lead) and `SSO_STRICT=off` (an already protected account at the same address is only linked after its code, or from the account opened with its passkey, except in the `SSO_DOMAINS` domains with `SSO_ONLY=on`; after a password reset by email, its earlier passkey must first have been used; skips the domain check: any address verified by the provider is accepted; with Entra ID, which doesn't report the address as verified, only those of `SSO_DOMAINS` are still admitted; use it only if the provider admits invited people only). Then `docker compose up -d relay`. This needs the compose file of 0.12.0 or later: an older one doesn't pass these settings to the relay (see “Updating”; `https://relais.exemple.org/v1/health` then shows `"sso":[]`). Several providers: `[[accounts.sso]]` blocks in `config/relay.toml` (template: `relay.toml.example`).

On the first sign-in, the address the provider gives (verified, and from an accepted domain; with Entra ID, which doesn't report the address as verified, `SSO_DOMAINS` is required) is linked to the account with the same address, or creates a verified account without a password; afterwards the account follows the person at the provider even if their address changes. Neither SMTP nor sign-up is needed. The provider's two-factor authentication counts for the relay: a session it opens (and the apps connected from it) has the rights that require it, without a passkey. A password account links to the provider from “Account and security” (“Link to {provider}”), even with another address; remote Admin is confirmed there by signing in again at the provider. “Sign out” also goes through the provider, and an app that signs out closes the session of the browser that had connected it: the next sign-in asks again (`prompt=login`). Details: [docs/relais-prive-et-sso.en.md](../../docs/relais-prive-et-sso.en.md), 6. `/v1/health` gives the providers' names (`sso`), which apps show when checking the relay. If the provider doesn't answer, the page says so and password sign-in stays possible (except with `SSO_ONLY`).


### Managing the relay's accounts

The page `https://relais.exemple.org/gestion`, “Accounts”: each account with its name, address, way of signing in, teams and last sign-in. The other pages show the computers connected, the teams, SSO (“Test sign-in”) and the relay's version. **Suspend** closes its sessions (browsers and apps) and refuses its sign-ins, without erasing anything; **Turn back on** reopens it; **Delete the account** asks for confirmation, then erases the account like the person's own “Delete account”. **Remove the code app** (the “code” icon, on accounts that have one) asks for confirmation, then removes it along with its recovery codes; the person gets an email, and the account's log keeps a line. First check, other than by email, that the person really asked for it. Entry with the password in `config/gestion` or with an account from `RELAY_MANAGERS` (which can't change its own account here; the password in `config/gestion` can change them all). **Give back team management** (the “passkey” icon) returns their teams to a person whose password was reset by email and who no longer has their earlier passkey; check them the same way. On the command line:

```sh
docker compose exec relay kybernow-relay comptes liste     # the leading number is the one in the log (compte=…)
docker compose exec relay kybernow-relay comptes suspendre ana@exemple.org     # then: reprendre ana@exemple.org
docker compose exec relay kybernow-relay comptes verifier ana@exemple.org     # give back team management, once the person is checked
docker compose exec relay kybernow-relay comptes supprimer ana@exemple.org --oui
```

These commands work on the database, next to the running relay: a connected computer only learns that its account was deleted at its next connection to the relay. Until then, the relay gives no more access with that account, but the computer still thinks it is linked. From the “Accounts” page, it is told right away. To avoid waiting: `docker compose restart relay`.

## Approved devices (private relay)

With `RELAY_APPROVAL=on`, this relay only lets through the apps and Stations you have accepted ([docs/relais-prive-et-sso.en.md](../../docs/relais-prive-et-sso.en.md), 3). A share's guests always get through, with the code or link an accepted Station gives them. With or without accounts.

```sh
mkdir -p data && sudo chown 65532:65532 data      # the device database, owned by the image's user
echo 'a long password' > config/gestion && chmod 644 config/gestion
nano .env                                          # RELAY_APPROVAL=on
docker compose up -d relay
```

- **The device code**: on its first connection, each app and each Station gives an eight-character code (“KQ7M-4XPA”) derived from its key; the app shows it (“{relay} is waiting for its manager's approval for this device. Device code: …”), and so does Admin (“Relay unreachable (waiting for the manager's approval, code …)”). Compare it before accepting.
- **The `/gestion` page** (`https://relais.exemple.org/gestion`): pending requests on the home page, then under “Devices” the computers, the apps and the refused devices, with “Accept”, “Refuse”, “Remove” (a forgotten device will ask again). Entry with the password in `config/gestion` (10 attempts per quarter of an hour), or, with accounts, with an account from `RELAY_MANAGERS` signed in in that browser.
- **On the command line**: `docker compose exec relay kybernow-relay appareils liste`, then `… accepter KQ7M-4XPA`, `… refuser …`, `… retirer …`. The relay's log records each new request with the command to type.
- An app older than 0.11.11, without a device key, is refused: update it. Decisions are in `data/appareils.db`: back it up with the rest of `data/`.

## Operations

- **Logs**: `docker compose logs relay`, 30 MB at most (10 MB × 3, set in the compose file and taken when the container is recreated); the oldest goes first, and an update of the relay starts a new log. Stations' identifiers and versions, times, failures; no IP address, email address, share code or page path. `RUST_LOG=debug` in `.env` says more, **IP addresses included**: to find an address to ban, then to be removed.
- **Metrics** (Prometheus, `http://127.0.0.1:9464/metrics`): `relay_stations_connected{transport}`, `relay_clients_connected{kind}`, `relay_sessions_active`, `relay_bytes_total{leg,dir}`, `relay_datagrams_total{result}`, `relay_code_lookups_total{result}`, `relay_codes_active`, `relay_handshakes_total{alpn,result}`, `relay_rtt_seconds{peer}`, `relay_limit_hits_total{limit}`, `relay_tls_cert_expiry_seconds`, `relay_egress_mbps`, `relay_journals_total{result}`, `relay_journals_waiting`, `relay_journal_bytes` (dropped logs). An alert on `relay_tls_cert_expiry_seconds < 1209600` (14 days) warns of an expired Gandi token. `relay_handshakes_total{alpn="browser_tls"}` counts browsers passed through end to end (`refused`: Station away or too old).
- **Banning**: one address or network per line in `config/banlist.txt` (`203.0.113.0/24`, `#` for a comment); taken into account within 30 seconds.
- **Health**: `docker compose ps` shows the health check's state (`kybernow-relay --healthcheck`).
- **Pages**: `https://<name>/` (code entry; `https://<name>:<port>/` other than 443), `/j/<code>`, `/privacy`, `/assets/…`, `/v1/health`, `/journal/<id>` and `/v1/journal…` (logs dropped by TVs and Link OS, encrypted on the device, kept in memory for one hour at most: [docs/relais.en.md](../../docs/relais.en.md#dropping-a-log)); with accounts, `/compte/…`, `/conditions` and `/confidentialite`.

## The pages

The relay's pages follow the 0.90 mockups (`docs/refonte-0.90/cristal`) to the pixel. The server writes them whole: they work without JavaScript, in light and dark following the system, from 320 points wide to a large screen, with a keyboard and with a screen reader.

`https://<name>/` keeps only the essentials: the “Join with a code” field (it sends `/j?code=…`, which redirects to the computer's page or says why not), the way into the account when the relay has them, what KyberNow is and the privacy page. The links to the site lead to `https://www.kybernow.app/`, in French or English depending on the page. The texts follow [docs/ton-du-site.en.md](../../docs/ton-du-site.en.md), with no list of platforms.

- **Code**: `src/ui.rs` (the components: button, field, checkbox, list, summary, form page, reading page; it escapes everything it is given as text), `src/textes.rs` (the texts, by key), `src/pages.rs` (home, privacy, log, errors), `src/accounts/pages.rs` and `console_pages.rs` (accounts), `src/gestion_pages.rs` (management).
- **Texts**: the shared catalogues `apps/core/src/i18n/ecrans/relay.*.json` and `admin.*.json`, drawn from the mockups and copied into `assets/textes/`. A text the mockups don't have is written next to the code, in French and English (`t(lang, "…", "…")`).
- **Language**: French if the browser is set to French, English otherwise (`Accept-Language`); `?lang=en` or `?lang=fr` forces the language (the “English” or “Français” link of every page), with no cookie, and the forms keep it.
- **Files**: everything comes from the relay, nothing from a third party. `/assets/relais.css` (tokens and layout; `/assets/espace.css`, the same with the account space and management: a page loads only one), `/assets/archivo.woff2`, `/assets/martian-mono.woff2`, the block (`.webp`, light and dark), the symbol and `/assets/share-mail.png` (the emails' one) and `/assets/kybernow-share-mail.png` (the logo of emails sent before 0.90), both unversioned, are embedded in the binary (`include_bytes!`); the pictograms and the logo are written inline in the page. Every address carries the files' version (`?v=`, eight digits of a SHA-256 of their content): the response is kept for a year (`immutable`), and a changed file changes address. An unknown address gives the “not found” page.
- **Content policy**: `default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'`. On the home page, `form-action` also allows this relay's Stations (`https://*.<domain>`, and the end-to-end certificate zone): the code form answers with a redirect to one of them, which the browser checks too. Everywhere else it stays `'self'`: a form that ends outside the relay (at the identity provider, or “Open Admin” after signing in) goes through a page that leads there, never through a redirect (`Cx::leave`, cookie `__Host-kn_envoi`, one minute). No inline style, no cookie outside accounts, no audience measurement, no request to another site. The pages stay `noindex`. Three exceptions, with the relay's own scripts only (`script-src 'self'`): the home page (`/assets/accueil.js`: the six boxes of the code and the wait; without it, an ordinary field), the accounts (`/assets/passkey.js`, `/assets/tz.js`, `/assets/compte.js`) and a log's page (`/journal/<id>`), which also adds `connect-src 'self'` for `/assets/journal.js` (decrypt and decompress in the browser; a single request, to this relay).
- **Ports**: the page never writes the relay's address (relative paths); it is the same on the listening port and on the public port (`https://<name>` without a port at 443).
- **Rebuilding the files**: `relais.css` is written by hand. The copies of `brand/v3` (tokens, pictograms, block, symbol, texts): `node brand/v3/tools/generer.mjs`; a test says when one is out of date. The fonts reduced to Latin and their licences: `scripts/relay-assets.py`, which needs `fonttools` and `brotli` (`python3 -m venv /tmp/fonts && /tmp/fonts/bin/pip install fonttools brotli`). The Docker image only sees this folder: the copies are in the repository.

### Comparing with the mockups, playing the journeys

The `vitrine` feature (`--features vitrine`) never enters the image: it is only for tests.

```sh
cd server/relay && KN_PAGES_DIR=/tmp/relais cargo test --lib --features vitrine ecrire_la_vitrine
cd tests/maquettes && BANC_PAGES=/tmp/relais node banc.mjs essaie relais        # every screen against its mockup
node server/relay/tests/parcours.mjs                                             # the journeys, in a real Chrome
```

`parcours.mjs` starts two local relays (`tests/atelier.rs`), one of them with single sign-on and a fake provider, fake Stations and emails written to a folder, then plays the journeys and looks at every page: overflow from 320 to 1440 points, named fields, a single heading, no console error. Nothing leaves the machine.

## Development

```sh
cargo test --workspace --all-features
cargo clippy --workspace --all-features --all-targets
```

The tests run on the loopback, without network: a test authority, a relay, a fake Station (the tunnel agent, a fake Admin, TCP and UDP echoes) and a fake app (the tunnel and its local listening points). They cover QUIC, the TCP fallback (forced, and when UDP does not get through), a Station over TCP with an app over QUIC, Admin's refusals, the Station absent then connected, the Station and the relay restarting, codes and waiting with a fake Admin, the relay's home page and its files (languages, content policy, caching), the browser proxy (headers, cookies, WebSocket), the limits and the accounts (sign-up, verification, sign-in, two-factor authentication, recovery codes, forgotten password, attempt limits, CSRF, without SMTP, passkeys with a software authenticator, export, deletion, accepted terms, erasure of never-verified accounts).

The `tunnel/` crate is taken by path: `features = ["station"]` for Admin, the default `client` feature for the apps' core, `server` for the relay; `test-webauthn` gives the tests' software authenticator. It also carries passkey verification (`webauthn`), shared by the relay's accounts and the Station's remote Admin key. It builds for iOS and Android (rustls with ring, no OpenSSL).
