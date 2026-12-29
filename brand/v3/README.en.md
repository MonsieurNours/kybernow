# KyberNow 0.90 identity: Crystal

English · [Français](README.md)

The single source for the colours, fonts, symbols, logos, icons and motion of version 0.90, taken exactly from the mockups approved on 28/12/2026 (`docs/refonte-0.90/cristal`). No app uses it yet: they follow [`brand/v2`](../v2/README.en.md) until they move to 0.90.

**Comparison with the mockups**: [`planche/planche.png`](planche/planche.png), or `planche/index.html` in a browser.

## Rules

1. A value or a path is written only once, in `source/`. Nothing is copied by hand into an app.
2. `produits/` is not edited: change the source, then run the generator again.
3. An app takes its files straight from `produits/` (relative path in `project.yml`, Gradle, `#[path]`, `include_bytes!`, Vite import). If its build cannot leave its folder (the relay's Docker image, the site), it adds a line to `source/copies.json`: the generator makes the copy and the tests watch it.

## What each platform uses

Paths from `brand/v3/produits`. Fonts: `brand/v3/fonts` (the same files as v2, OFL).

| Platform | Tokens and paths | App icon | Near the clock | Block and dive |
|---|---|---|---|---|
| Link for Mac | `swift/KyberNowTokens.swift` | `icones-app/apple/AppIcon.icon` | `icones-systeme/mac/MenuBar.xcassets` (`link-*`) | `plongee/textures/960` WebP |
| Station for Mac | `swift/KyberNowTokens.swift` | `icones-app/mac/station.icns` | `icones-systeme/mac/modeles` (`station-*Template`) | |
| iPhone, iPad | `swift/KyberNowTokens.swift` | `icones-app/apple/AppIcon.icon`, `link-1024.png` for the store | | `plongee/textures/960` WebP |
| Apple TV | `swift/KyberNowTokens.swift` | `icones-app/tvos/App Icon & Top Shelf Image.brandassets` | | `plongee/textures/960` WebP |
| Link for Windows, its installer | `web/`; in Rust, `rust/tokens.rs` | `icones-app/windows/link.ico` | `icones-systeme/windows` (`link-*`) or `icones-systeme/rust` | `plongee/textures/960` WebP |
| Station for Windows, its installer | `web/`; in Rust, `rust/tokens.rs` | `icones-app/windows/station.ico` | `icones-systeme/windows` (`station-*`) or `icones-systeme/rust` | |
| Link for Linux, Steam Deck | `rust/tokens.rs` | `linux/icons/hicolor` | `linux/icons/hicolor` (`*-symbolic`) or `icones-systeme/rust` | `plongee/textures/960` PNG |
| Station for Linux | `rust/tokens.rs` | `linux/icons/hicolor` (`…kybernow.station`) | as above | |
| Raspberry Pi | `rust/tokens.rs` | `linux/icons/hicolor` | | `plongee/textures/480` PNG |
| KyberNow Link OS | as Raspberry Pi | | | Startup (Plymouth): the app renders the image at build time (`kybernow --splash`); `demarrage/linkos/splash.png` until then |
| Android, Android TV | `kotlin/KnTokens.kt`; symbols and logo in `android/res/drawable` | `android/res/mipmap-anydpi-v26`, `ic_launcher_*`; `drawable-xhdpi/tv_banner.png`; `icones-app/play-store-512.png` | | `plongee/textures/960` or `480` WebP |
| LG TVs | `rust/tokens.rs` | `icones-app/webos` (`store-400.png`: plain background, required by LG) | | `plongee/textures/480` PNG |
| Admin, web client | `web/kybernow.css`, `mouvement.js`, `symboles.js` and their `.d.ts` | `svg/favicon/admin-*.svg`, `icones-app/web/favicon-admin.ico` | | `plongee/textures/960` WebP |
| Relay | `web/kybernow.css`, `svg/logos/share-*`, through `copies.json` | `svg/favicon/share-*.svg` | | |
| Site | `web/`, `svg/`, through `copies.json` | `svg/favicon/kybernow-*.svg`, `icones-app/web/apple-touch-icon.png` | | `plongee/textures/960` WebP |

**Startup** (`demarrage/`): `apple/Launch.xcassets` for iPhone and iPad (`LaunchBlock`, `LaunchBackground`), `tvos/Launch.xcassets`, `android/res` (288 dp icon, light, dark and television), `webos/splash.png`. `linkos/splash.png`. Nothing on computers. **Consoles** (`stele/`): the stele, in WebP and PNG. **Fonts for Linux, Raspberry Pi and LG** (`polices/`): one per style, fixed axes, digits of equal width, `<family>-<weight>-<width>.ttf`. **The block as pictures for those same apps**: `plongee/images-png`.

For all: `svg/symboles` (product, tint, theme), `svg/logos`, `svg/pictos` and `svg/pictos.svg` (a single file of symbols).

### Good to know

- **Logo**: `svg/logos/*.svg` for a name of 35 points and up; `*-petit.svg` for 20 points, where the label stays at 9. In between, the app composes the logo from the symbol, the text and the measurements in `source/jetons.json` (`logo`).
- **Logo as PNG** for Linux, Raspberry Pi and LG, which do not read SVG: `logos-png/link-<tint>-<dark\|light>-<height>.png`, 48, 72, 96 and 144 pixels high.
- **Facets**: first lay the whole half, shrunk by 4%, in the colour of the first facet. Without it, the background shows between two anti-aliased facets. The SVGs and the Android vectors already have it.
- **System icons**: each size has its own drawing, to the pixel. 40, 48 and 64 are exact doubles of 20, 24 and 32. At 28 and 36 pixels (Windows at 175 and 225%), centre the size below rather than stretching it (`drawn_size`).
- **Windows**: `barre-sombre` (white) and `barre-claire` (black), according to the taskbar.
- **Linux**: the `-symbolic` SVGs recolour themselves under GTK and Plasma.
- **CSS**: the system's theme by default; `data-theme` forces it, `data-tint` picks the tint. An area whose theme differs from the page's carries both attributes.
- **Ruby**: the tint of consoles. It has neither symbol nor logo, and is not offered for a computer (`Tint.choices`, `tintChoices`, `TINT_CHOICES`).
- **Button signs**: `ButtonSign`, `BUTTON_LEGEND`, `web/bloc.js`; the legend says what each device shows.
- **Icons**: when a name is drawn several times in the mockups, the plain name is the one of the home screen and settings; `menu…` and `session…` are the variants. The table is in `source/traces.json` (`pictosMenu`, `pictosSession`).

## Contracts

- The six gestures and the 45° front: [docs/mouvement.en.md](../../docs/mouvement.en.md). Maths: `kybernow_rules::motion`.
- The block and the dive: [docs/plongee.en.md](../../docs/plongee.en.md), instructions included. The drawing program is written once, in `source/plongee/*.glsl`; `generer.mjs` assembles it for each language (`produits/programmes`, `web/plongee.js`, `swift/BlockProgram.swift`). `plongee.frag` stays the mockup's own, for comparison.
- Interface sounds, still to be chosen: [docs/sons.en.md](../../docs/sons.en.md). Program and listening page: `sons/`.
- Screen rules: [docs/link-ui.en.md](../../docs/link-ui.en.md), “Version 0.90”. Texts: [docs/i18n.en.md](../../docs/i18n.en.md), “Texts of 0.90”.

## Regenerating

Node 22 or later, no packages. Google Chrome for the images, Pillow for the dive, macOS for the ICNS and the outlines, fontTools in a throwaway environment for the fonts.

```sh
node brand/v3/tools/generer.mjs            # tokens, SVGs, Android vectors, copies
node brand/v3/tools/images.mjs             # PNG, ICO, ICNS, Xcode catalogues
node --test "brand/v3/tests/*.test.mjs"    # everything up to date and equal to the mockups
```

| When needed | When |
|---|---|
| `swift brand/v3/tools/contours.swift` | the font, or a weight of the logo, changes |
| `python3 brand/v3/tools/plongee.py`, then `releve-plongee.mjs` | the renders of the block change |
| `node brand/v3/tools/releve-mouvement.mjs` | a gesture of the mockups changes; `--web` checks the module for pages |
| `node brand/v3/tools/rendus.mjs` | the switched-off block, the stele or a startup size changes |
| `polices.py` (its header says how) | a text style is added, or a text brings a new character |
| `node brand/v3/tools/textes.mjs` | a text of the mockups changes; rules in `textes-regles.mjs` |
| `node brand/v3/tools/planche.mjs` | after a visible change |

The `empreintes.json` files in `produits/` keep the fingerprint of every image: the tests tell, without a browser, whether one is stale or was edited. They run in CI (`identite.yml`).
