# Moving the public relay to 0.90

English · [Français](relais-public-0-90.md)

The steps for 0.90 day, backup and rollback included. **Nothing happens without the author's agreement, on that day.** Run the commands in the relay's folder, the one with `docker-compose.yml`. `--no-build`: a missing image gives an error instead of a build on the machine. A relay installed elsewhere can follow the same steps.

## What to know first

- **Publishing 0.90 updates the relay by itself the following night**: `updater` takes `latest` at 4:00 UTC. The public relay must therefore be pinned to 0.13.5 **before** publishing (step 1). Other relays will move by themselves.
- **The relay first, the Stations next.** A 0.90 relay serves 0.13.5 Stations and apps as before. “Open in the browser” only shows for a 0.90 Station that has a key.
- **The database keeps its version, 14.** 0.90 adds tables and a trigger (`passkey_awaited`, `screens`, `account_top`). A 0.13.5 relay reopens it and ignores them: tried with both real programs, both ways.
- **There is an interruption**, the time to stop, back up and start again: allow one to two minutes. Sessions going through the relay stop; on the same network, nothing changes. Pick a quiet hour and give notice.

## 1. The day before, before publishing

```sh
grep ^RELAY_IMAGE .env                       # what is set today
cp -p .env .env.avant-0.90
docker pull ghcr.io/monsieurnours/kybernow-relay:0.13.5   # first: it will also be used to go back
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d --no-build               # no service name: updater must be recreated too
docker inspect kybernow-relay-updater-1 --format '{{range .Config.Env}}{{println .}}{{end}}' | grep ^RELAY_IMAGE
```

The relay restarts at that point: a few seconds of interruption. The last command must answer `…:0.13.5`. Also check:

- `docker compose exec relay kybernow-relay --version` says 0.13.5;
- `docker compose logs relay | grep -i "plus ancien"` says nothing (otherwise, take the compose files first, [relay README](../server/relay/README.en.md));
- `df -h .`: at least three times the size of `data/`, plus room for an image.

## 2. The image

After publishing, wait for the relay image workflow to be green in GitHub Actions, then download without restarting anything:

```sh
docker pull ghcr.io/monsieurnours/kybernow-relay:0.90.0
docker run --rm ghcr.io/monsieurnours/kybernow-relay:0.90.0 --version
```

## 3. The backup

With the relay stopped: the database is written to all the time, and a copy taken while it runs may be incomplete.

```sh
umask 077; mkdir -p backups
QUAND=$(date +%Y%m%d-%H%M%S)
docker compose stop updater relay             # the interruption starts
F="data-avant-0.90-$QUAND.tar.gz"
docker run --rm --network none -v "$PWD/data:/data:ro" -v "$PWD/backups:/backups" alpine \
  sh -c "umask 077 && tar -C / -czf /backups/$F data && chown $(id -u):$(id -g) /backups/$F"
gzip -t "backups/data-avant-0.90-$QUAND.tar.gz" && ls -l "backups/data-avant-0.90-$QUAND.tar.gz"
cp -p docker-compose.yml "docker-compose.yml.avant-0.90"; cp -p update.sh update.sh.avant-0.90; cp -p lego.sh lego.sh.avant-0.90
```

The archive holds the database **and** the keys (`secret.key`, `signing.key`): one is useless without the others. It stays on the machine, readable by its owner only, and goes with `prune-backups.sh` before 30 days.

**Read it back before going on**, in a folder of its own:

```sh
VERIF=$(mktemp -d) && tar -C "$VERIF" -xzf "backups/data-avant-0.90-$QUAND.tar.gz" --no-same-owner
python3 - "$VERIF" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1] + '/data/accounts.db')
print(c.execute('PRAGMA integrity_check').fetchone(), c.execute('SELECT MAX(version) FROM migrations').fetchone())
print(c.execute('SELECT COUNT(*), MAX(id) FROM accounts').fetchone(), c.execute('SELECT COUNT(*) FROM stations').fetchone())
PY
rm -rf "$VERIF"
```

Expected: `('ok',) (14,)`. Write down the numbers of accounts and computers. Anything but `ok`: `docker compose start relay`, and stop there.

## 4. Moving to 0.90

```sh
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.90.0
sh update.sh compose                          # 0.90's compose files, then everything restarts
docker compose up -d --no-build               # no service name; the interruption ends here
docker compose ps                             # relay: healthy
docker compose logs --since 5m relay
```

`sh update.sh compose` first takes 0.90's compose files, then restarts everything: they are what keeps the relay's logs for 30 days only. A file edited by hand is left alone, and the command says so: carry its changes over to the new one ([relay README](../server/relay/README.en.md), “Updating”).

The log must show neither an error nor “plus ancien que le relais”.

## 5. Checking, in order

If one of the first five fails: roll back (step 6), and investigate afterwards.

1. `curl -s https://share.kybernow.app/v1/health`: version 0.90.0.
2. The home page, `/compte/connexion` and `/confidentialite`, in French and in English.
3. Sign in to your account, with its two-step verification: your computers are there, online.
4. **A session through the relay with a 0.13.5 app and Station**, away from home (a phone's hotspot).
5. A sharing code, opened in an app and in a browser.
6. “Remote Admin”, then “Open in the browser” to a 0.90 Station: add a key, open, leave.
7. “Forgotten password” on your own account: the email arrives.
8. `/gestion`: the connected computers climb back to the earlier number within a few minutes.

Read the log again after an hour, then the next day. Keep the image pinned for two days. Then, if all is well, set `RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:latest` again, then `docker compose up -d --no-build`.

## 6. Going back to 0.13.5

### With today's database (the normal case)

Nothing that happened since is lost.

```sh
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d --no-build
docker compose exec relay kybernow-relay --version
```

0.90's compose files also work with 0.13.5: leave them. The earlier ones are there if needed (`docker-compose.yml.avant-0.90`, `update.sh.avant-0.90`, `lego.sh.avant-0.90`).

What 0.13.5 can't do while it is there:

- **an account number can be used again**: if the most recently created account is erased, the next one takes its number, and therefore its identity with the Stations. An account that was never verified erases itself after seven days: this can happen without anyone erasing anything. Stay on 0.13.5 as briefly as possible, and erase no account by hand until then;
- waiting for a passkey after a password reset by email isn't applied; it resumes with 0.90;
- screens opened in a browser close, and the button disappears.

Going back to 0.90 afterwards takes nothing more: the tables stayed.

### With the backup (damaged database only)

**Restart on 0.90, not on 0.13.5.** 0.13.5 would give new accounts numbers the Stations already know, and therefore someone else's identity. If 0.13.5 is really needed, close sign-ups first: an empty `SMTP_HOST=` in `.env`, and no `accounts add` or SSO until 0.90 is back.

Everything after the backup is lost, and what had been **removed since then comes back**:

- erased accounts;
- removed rights, members who left a team, cancelled access links;
- suspended accounts, open again;
- old passwords, the earlier two-step verification;
- signed-out devices and sessions.

If the damaged database can still be read, write these changes down first: they are in its log (`audit`, `org_log`). Then:

```sh
docker compose stop updater relay
mv data "data.abimee-$(date +%Y%m%d-%H%M%S)"
docker run --rm --network none -v "$PWD:/r" alpine tar -C /r -xzf "/r/backups/data-avant-0.90-<date>.tar.gz"
```

**Before restarting**, close every session and skip the numbers already given: everyone will sign in again, in the apps and in the browser.

```sh
sudo python3 - <<'PY'
import sqlite3
c = sqlite3.connect('data/accounts.db')
c.execute('PRAGMA foreign_keys = ON')
for t in ('sessions', 'trusted_browsers', 'email_tokens', 'device_codes', 'devices'):
    c.execute(f'DELETE FROM {t}')
if c.execute("SELECT 1 FROM sqlite_master WHERE name = 'account_top'").fetchone():
    c.execute("UPDATE account_top SET top = MAX(top, CAST(strftime('%s', 'now') AS INTEGER))")
c.commit()
PY
sudo chown -R 65532:65532 data
```

Numbers restart from the current time: much further, and never twice from the same place. A backup from before 0.90 has no `account_top`: 0.90 sets it by itself at startup, in the same way.

```sh
ls -ln data                                   # everything owned by 65532
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.90.0
docker compose up -d --no-build
```

Then redo what came back: erase (`docker compose exec relay kybernow-relay comptes supprimer <address> --oui`), suspend (`… comptes suspendre <address>`), remove the rights. Tell the people whose password had changed.

Never mix a database and keys from different dates: every account's two-step verification would be lost.

## Afterwards

- **Rehearsed on 29/12/2026** on a test relay, command by command, going back included: `.github/workflows/relais-repetition.yml` reads this page and replays it on every change. Interruptions of 10 to 12 seconds, with an almost empty database: the public relay's will be longer. The points of step 5 that need an app, an email or the real name remain manual.
- **As soon as 0.90 is merged into `main`**, remove the `pull_request` trigger from `.github/workflows/relais-repetition.yml`: the rehearsal then only runs by hand.
- Erase `data.abimee-…` if it exists, within 30 days at most.
- Note here the date, the length of the interruption and anything surprising.
