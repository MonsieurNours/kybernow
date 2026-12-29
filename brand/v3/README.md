# Identité KyberNow 0.90 : Cristal

[English](README.en.md) · Français

La source unique des couleurs, polices, symboles, logos, icônes et mouvements de la version 0.90, tirée à l'identique des maquettes validées le 28/12/2026 (`docs/refonte-0.90/cristal`). Aucune app ne s'en sert encore : elles suivent [`brand/v2`](../v2/README.md) jusqu'à leur passage à la 0.90.

**Comparaison avec les maquettes** : [`planche/planche.png`](planche/planche.png), ou `planche/index.html` dans un navigateur.

## Règles

1. Une valeur ou un tracé ne s'écrit qu'une fois, dans `source/`. Rien n'est recopié à la main dans une app.
2. `produits/` ne se retouche pas : on change la source, puis on relance le générateur.
3. Une app prend ses fichiers directement dans `produits/` (chemin relatif dans `project.yml`, Gradle, `#[path]`, `include_bytes!`, import de Vite). Si sa construction ne peut pas sortir de son dossier (image Docker du relais, site), elle ajoute une ligne à `source/copies.json` : le générateur fait la copie et les essais la surveillent.

## Ce que chaque plateforme utilise

Chemins depuis `brand/v3/produits`. Polices : `brand/v3/fonts` (les mêmes fichiers que la v2, OFL).

| Plateforme | Jetons et tracés | Icône d'app | Près de l'horloge | Bloc et plongée |
|---|---|---|---|---|
| Link Mac | `swift/KyberNowTokens.swift` | `icones-app/apple/AppIcon.icon` | `icones-systeme/mac/MenuBar.xcassets` (`link-*`) | `plongee/textures/960` WebP |
| Station Mac | `swift/KyberNowTokens.swift` | `icones-app/mac/station.icns` | `icones-systeme/mac/modeles` (`station-*Template`) | |
| iPhone, iPad | `swift/KyberNowTokens.swift` | `icones-app/apple/AppIcon.icon`, `link-1024.png` pour la boutique | | `plongee/textures/960` WebP |
| Apple TV | `swift/KyberNowTokens.swift` | `icones-app/tvos/App Icon & Top Shelf Image.brandassets` | | `plongee/textures/960` WebP |
| Link Windows, son installateur | `web/` ; en Rust, `rust/tokens.rs` | `icones-app/windows/link.ico` | `icones-systeme/windows` (`link-*`) ou `icones-systeme/rust` | `plongee/textures/960` WebP |
| Station Windows, son installateur | `web/` ; en Rust, `rust/tokens.rs` | `icones-app/windows/station.ico` | `icones-systeme/windows` (`station-*`) ou `icones-systeme/rust` | |
| Link Linux, Steam Deck | `rust/tokens.rs` | `linux/icons/hicolor` | `linux/icons/hicolor` (`*-symbolic`) ou `icones-systeme/rust` | `plongee/textures/960` PNG |
| Station Linux | `rust/tokens.rs` | `linux/icons/hicolor` (`…kybernow.station`) | comme ci-dessus | |
| Raspberry Pi | `rust/tokens.rs` | `linux/icons/hicolor` | | `plongee/textures/480` PNG |
| KyberNow Link OS | comme Raspberry Pi | | | Démarrage (Plymouth) : l'app rend l'image à la construction (`kybernow --splash`) ; `demarrage/linkos/splash.png` en attendant |
| Android, Android TV | `kotlin/KnTokens.kt` ; symboles et logo dans `android/res/drawable` | `android/res/mipmap-anydpi-v26`, `ic_launcher_*` ; `drawable-xhdpi/tv_banner.png` ; `icones-app/play-store-512.png` | | `plongee/textures/960` ou `480` WebP |
| Téléviseurs LG | `rust/tokens.rs` | `icones-app/webos` (`store-400.png` : fond uni, exigé par LG) | | `plongee/textures/480` PNG |
| Admin, client web | `web/kybernow.css`, `mouvement.js`, `symboles.js` et leurs `.d.ts` | `svg/favicon/admin-*.svg`, `icones-app/web/favicon-admin.ico` | | `plongee/textures/960` WebP |
| Relais | `web/kybernow.css`, `svg/logos/share-*`, par `copies.json` | `svg/favicon/share-*.svg` | | |
| Site | `web/`, `svg/`, par `copies.json` | `svg/favicon/kybernow-*.svg`, `icones-app/web/apple-touch-icon.png` | | `plongee/textures/960` WebP |

**Démarrage** (`demarrage/`) : `apple/Launch.xcassets` pour l'iPhone et l'iPad (`LaunchBlock`, `LaunchBackground`), `tvos/Launch.xcassets`, `android/res` (icône de 288 dp, clair, sombre et télévision), `webos/splash.png`. `linkos/splash.png`. Rien sur ordinateur. **Consoles** (`stele/`) : la stèle, en WebP et en PNG. **Polices de Linux, Raspberry Pi et LG** (`polices/`) : une par style, axes fixés, chiffres de même largeur, `<famille>-<graisse>-<largeur>.ttf`. **Bloc en images pour ces mêmes apps** : `plongee/images-png`.

Pour tous : `svg/symboles` (produit, teinte, thème), `svg/logos`, `svg/pictos` et `svg/pictos.svg` (un seul fichier à symboles).

### À savoir

- **Logo** : `svg/logos/*.svg` pour un nom de 35 points et plus ; `*-petit.svg` pour 20 points, où l'étiquette reste à 9. Entre les deux, l'app compose le logo avec le symbole, le texte et les mesures de `source/jetons.json` (`logo`).
- **Logo en PNG** pour Linux, Raspberry Pi et LG, qui ne lisent pas le SVG : `logos-png/link-<teinte>-<dark\|light>-<hauteur>.png`, à 48, 72, 96 et 144 pixels de haut. `share-symbole-69.png` : le symbole de Share pour les e-mails du relais, affiché à 21 points.
- **Facettes** : poser d'abord la moitié entière, rentrée de 4 %, de la couleur de la première facette. Sans elle, le fond paraît entre deux facettes lissées. Les SVG et les vecteurs Android l'ont déjà.
- **Icônes système** : chaque taille a son tracé, au pixel. 40, 48 et 64 sont des doubles exacts de 20, 24 et 32. À 28 et 36 pixels (Windows à 175 et 225 %), centrer la taille en dessous plutôt que l'étirer (`drawn_size`).
- **Windows** : `barre-sombre` (blanc) et `barre-claire` (noir) selon la barre des tâches.
- **Linux** : les SVG `-symbolic` se recolorent d'eux-mêmes sous GTK et sous Plasma.
- **CSS** : thème du système d'office ; `data-theme` l'impose, `data-tint` choisit la teinte. Une zone dont le thème diffère de celui de la page porte les deux attributs.
- **Rubis** : la teinte des consoles. Elle n'a ni symbole ni logo, et ne se propose pas pour un ordinateur (`Tint.choices`, `tintChoices`, `TINT_CHOICES`).
- **Signes des boutons** : `ButtonSign`, `BUTTON_LEGEND`, `web/bloc.js` ; la légende dit ce que montre chaque appareil.
- **Pictos** : quand un nom est dessiné plusieurs fois dans les maquettes, le nom simple est celui de l'accueil et des réglages ; `menu…` et `session…` sont les variantes. La table est dans `source/traces.json` (`pictosMenu`, `pictosSession`).

## Contrats

- Les six gestes et le front à 45° : [docs/mouvement.md](../../docs/mouvement.md). Calcul : `kybernow_rules::motion`.
- Le bloc et la plongée : [docs/plongee.md](../../docs/plongee.md), mode d'emploi compris. Le programme de dessin est écrit une fois, dans `source/plongee/*.glsl` ; `generer.mjs` l'assemble pour chaque langage (`produits/programmes`, `web/plongee.js`, `swift/BlockProgram.swift`). `plongee.frag` reste celui de la maquette, pour comparer.
- Les sons de l'interface : [docs/sons.md](../../docs/sons.md). Fichiers : `produits/sons` ; programme et prises : `sons/`.
- Règles d'écran : [docs/link-ui.md](../../docs/link-ui.md), « Version 0.90 ». Textes : [docs/i18n.md](../../docs/i18n.md), « Textes de la 0.90 ».

## Régénérer

Node 22 ou plus, sans paquet. Google Chrome pour les images, Pillow pour la plongée, macOS pour l'ICNS et les contours, fontTools dans un environnement jetable pour les polices.

```sh
node brand/v3/tools/generer.mjs            # jetons, SVG, vecteurs Android, copies
node brand/v3/tools/images.mjs             # PNG, ICO, ICNS, catalogues Xcode
node --test "brand/v3/tests/*.test.mjs"    # tout est à jour et égal aux maquettes
```

| Au besoin | Quand |
|---|---|
| `swift brand/v3/tools/contours.swift` | la police, ou une graisse du logo, change |
| `python3 brand/v3/tools/plongee.py`, puis `releve-plongee.mjs` | les rendus du bloc changent |
| `node brand/v3/tools/releve-mouvement.mjs` | un geste des maquettes change ; `--web` vérifie le module des pages |
| `node brand/v3/tools/rendus.mjs` | le bloc éteint, la stèle ou une taille de démarrage change |
| `polices.py` (son en-tête dit comment) | un style de texte s'ajoute, ou un texte apporte un caractère nouveau |
| `node brand/v3/tools/textes.mjs` | un texte des maquettes change ; règles dans `textes-regles.mjs` |
| `node brand/v3/tools/planche.mjs` | après un changement visible |

Les fichiers `empreintes.json` de `produits/` gardent l'empreinte de chaque image : les essais disent sans navigateur si l'une est périmée ou retouchée. Ils tournent dans la CI (`identite.yml`).
