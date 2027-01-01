# The sources of www.kybernow.app

English · [Français](README.md)

The site is static: `node site-src/generer.mjs` writes the `site/` folder from this one, and GitHub Pages publishes `site/` as it is on every change to `main` (`.github/workflows/pages.yml`). **Don't edit `site/` by hand**: CI compares it with the sources. Node 22 or later, no package.

```bash
node site-src/generer.mjs
```

```bash
python3 -m http.server 5200 --directory site
```

## Where to change what

| To change | File |
|---|---|
| A text of the pages | `textes/fr.json` and `textes/en.json` (same keys) |
| A guide article | `guide/fr/<article>.md` and `guide/en/<article>.md`; its short name and duration: `textes/*.json`, `guide.sections`; rules: `guide/BRIEF.md` |
| An address, a file to download, an old anchor | `adresses.mjs` |
| The layout | `styles/`; colours, fonts and sizes come from `brand/v3` |
| The block, the dive into the picture | `scripts/accueil.js`; the drawing itself: `brand/v3` ([docs/plongee.en.md](../docs/plongee.en.md)) |
| The legal notice | `pages/mentions.fr.html`, `pages/mentions.en.html` |
| The summary for AI assistants | `llms.txt` |
| A feature that ships | `a-venir/textes.md`: its texts are waiting there |
| A feature that slips | `PRET`, in `adresses.mjs`: `false` removes its “<!-- si … -->” passages from the guide and `llms.txt` |

The pages follow the mock-ups in `docs/refonte-0.90/cristal` (`site.js`, `portail.js`) to the pixel. Whatever they don't show carries `data-en-plus`: the language link in the footer, extra questions. Tone: [docs/ton-du-site.en.md](../docs/ton-du-site.en.md).

## Addresses

| French | English | Page |
|---|---|---|
| `/` | `/en/` | Home, for play |
| `/pro/` | `/en/pro/` | The same, for work; you go from one to the other without reloading |
| `/share/`, `/technologie/`, `/telecharger/`, `/guide/…`, `/mentions-legales/` | `/en/share/`, `/en/technology/`, `/en/download/`, `/en/guide/…`, `/en/legal/` | Reading pages |
| **`/app/`** | the same | **The short address for QR codes**: iPhone and iPad to the App Store, Android to Google Play, an LG TV to its article, everything else to Download, in the device's language |

`/jeu/` and `/en/play/` lead to the home page. Anchors from the previous sites (`/#questions`, `/guide/#apple-tv`…) still lead to the right place. `/telecharger/`, `/mentions-legales/#confidentialite` and `site/updates/` are named by the apps: don't move them.

## Pictures

- **Guide screenshots**: a `<!-- capture : admin.reseau | caption -->` comment in the article. `node site-src/captures.mjs` fills the empty places with the mock-up's screen; `node site-src/captures.mjs --app=admin` replaces them with the app, photographed by the test bench with its showcase (`--binaire=<path>` for a compiled app); `--etat` tells where each picture comes from. Never a real computer: the showcase only knows its sample data.
- **Sharing pictures**: `node site-src/partage.mjs`.
- **Photos**: `site/assets/img`, 800 and 1536 points wide.

## Before a PR

```bash
node --test site-src/essais/site.test.mjs
```

```bash
node site-src/essais/comportement.mjs
```

```bash
cd tests/maquettes && node banc.mjs essaie site
```

The first checks links, languages, tone and weight; the second what the page does in Chrome; the third compares with the mock-ups (`site-mobile` for the phone).

## Before going live

1. **App Store**: put the app's address in `APP_STORE` (`adresses.mjs`). While empty, iPhone and iPad go to their guide article. **If the app isn't there that day**, these places say it is, in French and in English, and must be changed:
   - `textes/fr.json`, `textes/en.json`, `download.links`: the “App Store” label of the “iPhone and iPad” and “Apple TV” lines; `download.os.ios`, `button`: “Install on this iPhone” (the iPad follows from it);
   - `guide/*/iphone-ipad.md` and `guide/*/apple-tv.md`: the header's `description`, and the first step of “Install the app”;
   - `guide/*/faq.md`: “Is KyberNow on the App Store?”;
   - `guide/*/mettre-a-jour.md`: the “Apple TV, iPhone, iPad” line of the table;
   - `llms.txt`: “KyberNow Link”, the sentence “Apple TV and iPhone/iPad apps are on the App Store”.

   Check: `grep -rn "App Store" site-src --include="*.json" --include="*.md" --include="llms.txt"`.
2. Replace the screenshots with those of the finished apps.
3. Read `CHANGELOG.en.md` and the guide again, move the `relu:` date of the reviewed articles and `JOUR` in `generer.mjs`.
4. `node site-src/generer.mjs --restes`: the files in `site/` that nothing names any more.

## What the site doesn't do

No outside service, no tracker, no request to another site. The only thing kept is the chosen language, in the browser (`kn-lang`). The theme follows the device. Without JavaScript everything can be read; without a graphics card or with reduced motion, the dive becomes a fade.
