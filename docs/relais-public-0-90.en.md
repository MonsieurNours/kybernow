# Moving the public relay to 0.90

English · [Français](relais-public-0-90.md)

The steps for 0.90 day, backup and rollback included. **Nothing happens without the author's agreement, on that day.** Run the commands in the relay's folder, the one with `docker-compose.yml`. A relay installed elsewhere can follow the same steps.

## What to know first

- **Publishing 0.90 updates the relay by itself the following night**: `updater` takes `latest` at 4:00 UTC. The public relay must therefore be pinned to 0.13.5 **before** publishing (step 1). Other relays will move by themselves.
- **The relay first, the Stations next.** A 0.90 relay serves 0.13.5 Stations and apps as before. “Open in the browser” only shows for a 0.90 Station that has a key.
- **The database keeps its version, 14.** 0.90 adds tables and a trigger (`passkey_awaited`, `screens`, `account_top`). A 0.13.5 relay reopens it and ignores them: tried with both real programs, both ways.
- **There is an interruption**, the time to stop, back up and start again: allow one to two minutes. Sessions going through the relay stop; on the same network, nothing changes. Pick a quiet hour and give notice.

## 1. The day before, before publishing

```sh
grep ^RELAY_IMAGE .env                       # what is set today
cp -p .env .env.avant-0.90
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d                          # no service name: updater must be recreated too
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
mkdir -p /tmp/relais-verif && tar -C /tmp/relais-verif -xzf "backups/data-avant-0.90-$QUAND.tar.gz" --no-same-owner
python3 - <<'PY'
import sqlite3
c = sqlite3.connect('/tmp/relais-verif/data/accounts.db')
print(c.execute('PRAGMA integrity_check').fetchone(), c.execute('SELECT MAX(version) FROM migrations').fetchone())
print(c.execute('SELECT COUNT(*), MAX(id) FROM accounts').fetchone(), c.execute('SELECT COUNT(*) FROM stations').fetchone())
PY
rm -rf /tmp/relais-verif
```

Expected: `('ok',) (14,)`. Write down the numbers of accounts and computers. Anything but `ok`: `docker compose start relay`, and stop there.

## 4. Moving to 0.90

```sh
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.90.0
docker compose up -d                          # no service name; the interruption ends here
docker compose ps                             # relay: healthy
docker compose logs --since 5m relay
```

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

Read the log again after an hour, then the next day. Keep the image pinned for two days. Then, if all is well, set `RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:latest` again, then `docker compose up -d`.

## 6. Going back to 0.13.5

### With today's database (the normal case)

Nothing that happened since is lost.

```sh
# set in .env: RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d
docker compose exec relay kybernow-relay --version
```

If the compose changed meanwhile, also put `docker-compose.yml.avant-0.90`, `update.sh.avant-0.90` and `lego.sh.avant-0.90` back in place before `up -d`.

What 0.13.5 can't do while it is there:

- **an account number can be used again**: if the most recently created account is erased, the next one takes its number, and therefore its identity with the Stations. An account that was never verified erases itself after seven days: this can happen without anyone erasing anything. Stay on 0.13.5 as briefly as possible, and erase no account by hand until then;
- waiting for a passkey after a password reset by email isn't applied; it resumes with 0.90;
- screens opened in a browser close, and the button disappears.

Going back to 0.90 afterwards takes nothing more: the tables stayed.

### With the backup (damaged database only)

Everything after the backup is lost: accounts, access, devices. And accounts erased since then come back: note which ones first, if the database can still be read.

```sh
docker compose stop updater relay
mv data "data.abimee-$(date +%Y%m%d-%H%M%S)"
docker run --rm --network none -v "$PWD:/r" alpine tar -C /r -xzf "/r/backups/data-avant-0.90-<date>.tar.gz"
ls -ln data                                   # everything owned by 65532
# set the image you want in .env, 0.13.5 or 0.90.0
docker compose up -d
```

- **Erase again** the accounts that had been erased since the backup: `docker compose exec relay kybernow-relay comptes supprimer <address> --oui`.
- **Account numbers**: a backup taken before 0.90 has no `account_top`. Reopened by 0.90, new numbers start a million further, and none is used twice. A backup taken **on** 0.90, however, has forgotten the numbers given after it. Before restarting, with the relay stopped:

```sh
sudo python3 -c "import sqlite3; c = sqlite3.connect('data/accounts.db'); c.execute('UPDATE account_top SET top = top + 1000000'); c.commit()"
sudo chown -R 65532:65532 data
```

Never mix a database and keys from different dates: every account's two-step verification would be lost.

## Afterwards

- **Not rehearsed in full yet**: this page's Docker commands are to be tried once on a test relay before the day.
- Erase `data.abimee-…` if it exists, within 30 days at most.
- Note here the date, the length of the interruption and anything surprising.
