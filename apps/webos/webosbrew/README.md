# KyberNow Link dans Homebrew Channel (webosbrew)

[English](README.en.md)

Homebrew Channel est le catalogue d'apps de la communauté webOS (webosbrew). Il ne stocke pas l'app : il lit une fiche dans le dépôt [webosbrew/apps-repo](https://github.com/webosbrew/apps-repo), qui pointe vers un manifeste publié avec chaque version de KyberNow.

- **La fiche** : [fr.leslignesclaires.kybernow.yml](fr.leslignesclaires.kybernow.yml), copiée telle quelle dans `packages/` d'apps-repo (une seule pull request, au premier dépôt ; ensuite, seulement si la description change).
- **Le manifeste** : `fr.leslignesclaires.kybernow.manifest.json`, écrit par `scripts/release.sh` (`scripts/webosbrew-manifest.py`) et publié dans chaque release GitHub, avec l'empreinte et la taille de `KyberNow-Link-webOS.ipk`. La fiche lit celui de `releases/latest`, c'est-à-dire la dernière version stable : une nouvelle version arrive dans Homebrew Channel sans autre démarche. Les bêtas n'y vont pas (GitHub ne les compte pas dans `latest`).
- **Le paquet** est celui de GitHub (recherche de mises à jour et bêtas comprises), pas celui du LG Content Store. Même identifiant que sur le store : les deux ne s'installent pas côte à côte sur un même téléviseur.
- **Format de l'IPK** : noms sans `./` dans les archives (`control`, `usr/palm/applications/<id>/appinfo.json`), comme ceux d'ares-package ; c'est ce que lit l'outillage d'apps-repo (`repogen/ipk_file.py`). Changé le 08/12/2026 dans `apps/webos/scripts/ipk.py`.

## Essais faits avant la pull request (08/12/2026)

- `repogen.lintpkg --new` d'apps-repo sur la fiche (manifeste généré pour la 0.12.2) : « Check passed ».
- `repogen.ipk_file.get_appinfo` sur un IPK au nouveau format : lu. L'ancien format (`./control`) était refusé (« filename 'control' not found »).
- `webosbrew-ipk-verify` (dev-toolbox-cli, dans la VM « KyberNow Linux ») : binaire et `libSDL2-2.0.so.0` « OK » sur tous les firmwares de sa liste, de webOS 1.2 à 11.2.
- **Pas encore essayé** : l'IPK au nouveau format installé sur le G2 (ares-install ou Dev Manager), et l'installation depuis Homebrew Channel.

## Ouvrir la pull request

Il faut qu'une release stable porte le manifeste (`releases/latest/download/fr.leslignesclaires.kybernow.manifest.json`), sinon la vérification automatique d'apps-repo échoue : la prochaine version stable publiée par `release.sh`, ou le manifeste de la 0.12.2 ajouté à la main à sa release.

1. Forker [webosbrew/apps-repo](https://github.com/webosbrew/apps-repo), copier la fiche dans `packages/`, commiter.
2. Ouvrir la pull request avec le texte ci-dessous (modèle du dépôt). La règle « No AI slop » demande de déclarer l'usage d'un agent de code et d'avoir essayé l'app sur un vrai téléviseur.

Titre : `Add KyberNow Link (fr.leslignesclaires.kybernow)`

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
