# KyberNow Link in Homebrew Channel (webosbrew)

[Français](README.md)

Homebrew Channel is the webOS community's app catalogue (webosbrew). It does not store the app: it reads a package file in the [webosbrew/apps-repo](https://github.com/webosbrew/apps-repo) repository, which points to a manifest published with each KyberNow version.

- **The package file**: [fr.leslignesclaires.kybernow.yml](fr.leslignesclaires.kybernow.yml), copied as is into apps-repo's `packages/` (one pull request, the first time; afterwards only when the description changes).
- **The manifest**: `fr.leslignesclaires.kybernow.manifest.json`, written by `scripts/release.sh` (`scripts/webosbrew-manifest.py`) and published in every GitHub release, with the hash and size of `KyberNow-Link-webOS.ipk`. The package file reads the one in `releases/latest`, the latest stable version: a new version reaches Homebrew Channel with nothing else to do. Betas do not go there (GitHub leaves them out of `latest`).
- **The package** is the GitHub one (update check and betas included), not the LG Content Store one. Same ID as the store: the two do not install side by side on one TV.
- **IPK layout**: names without `./` in the archives (`control`, `usr/palm/applications/<id>/appinfo.json`), like ares-package's; this is what apps-repo's tooling reads (`repogen/ipk_file.py`). Changed on 08/12/2026 in `apps/webos/scripts/ipk.py`.

## Checks before the pull request (08/12/2026)

- apps-repo's `repogen.lintpkg --new` on the package file (manifest generated for 0.12.2): "Check passed".
- `repogen.ipk_file.get_appinfo` on an IPK in the new layout: read. The old layout (`./control`) was refused ("filename 'control' not found").
- `webosbrew-ipk-verify` (dev-toolbox-cli, in the "KyberNow Linux" VM): binary and `libSDL2-2.0.so.0` "OK" on every firmware in its list, webOS 1.2 to 11.2.
- **Not tried yet**: the IPK in the new layout installed on the G2 (ares-install or Dev Manager), and installing from Homebrew Channel.

## Opening the pull request

A stable release must carry the manifest (`releases/latest/download/fr.leslignesclaires.kybernow.manifest.json`), otherwise apps-repo's automatic check fails: the next stable version published by `release.sh`, or the 0.12.2 manifest added to its release by hand.

1. Fork [webosbrew/apps-repo](https://github.com/webosbrew/apps-repo), copy the package file into `packages/`, commit.
2. Open the pull request with the text below (the repository's template). The "No AI slop" rule asks to declare the use of a coding agent and to have tried the app on a real TV.

Title: `Add KyberNow Link (fr.leslignesclaires.kybernow)`

```markdown
#### Application description

KyberNow Link shows your own computer on an LG TV, with low latency: PC games from the sofa, or the desktop
with the Magic Remote. It is the TV app of KyberNow (https://www.kybernow.app/), whose free host app,
KyberNow Station, runs on the computer. Native app (Rust, SDL2, the TV's NDL decoder), webOS 5 and later,
no root needed. Source: https://github.com/MonsieurNours/kybernow (AGPL-3.0, `apps/webos`).

The app connects to the user's own computer. Accounts and the relay (for use away from home, and for
KyberNow Share) are optional; the relay is part of the same repository (`server/relay`) and can be
self-hosted (Settings › Another relay). No ads, no analytics.

#### Submission checklist

- [x] I have tested this application on a real webOS TV.
- [x] I confirm that this submission complies with the repository rules.

Tested on an LG OLED G2, 83 inches (2022), webOS 26 (webOS Re:New), in Developer Mode.

#### AI use

- [x] This application was built with a coding agent (such as Claude Code, Copilot or Codex).

Built with Claude Code (Anthropic, Claude Opus), reviewed and tested on the TV by me.
```
