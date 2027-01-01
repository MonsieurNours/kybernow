# Les sources de www.kybernow.app

[English](README.en.md) · Français

Le site est statique : `node site-src/generer.mjs` écrit le dossier `site/` depuis ce dossier, et GitHub Pages publie `site/` tel quel à chaque changement sur `main` (`.github/workflows/pages.yml`). **Ne modifiez pas `site/` à la main** : la CI le compare aux sources. Node 22 ou plus, sans paquet.

```bash
node site-src/generer.mjs
```

```bash
python3 -m http.server 5200 --directory site
```

## Où changer quoi

| Pour changer | Fichier |
|---|---|
| Un texte des pages | `textes/fr.json` et `textes/en.json` (mêmes clés) |
| Un article du guide | `guide/fr/<article>.md` et `guide/en/<article>.md` ; son nom court et sa durée : `textes/*.json`, `guide.sections` ; règles : `guide/BRIEF.md` |
| Une adresse, un fichier à télécharger, une ancienne ancre | `adresses.mjs` |
| La mise en page | `styles/` ; couleurs, polices et tailles viennent de `brand/v3` |
| Le bloc, la descente dans l'image | `scripts/accueil.js` ; le dessin lui-même : `brand/v3` ([docs/plongee.md](../docs/plongee.md)) |
| Les mentions légales | `pages/mentions.fr.html`, `pages/mentions.en.html` |
| Le résumé pour les assistants IA | `llms.txt` |
| Une fonction qui sort | `a-venir/textes.md` : ses textes attendent là |
| Une fonction qui glisse | `PRET`, dans `adresses.mjs` : `false` retire ses passages « <!-- si … --> » du guide et de `llms.txt` |

Les pages suivent les maquettes de `docs/refonte-0.90/cristal` (`site.js`, `portail.js`), au pixel près. Ce qu'elles ne montrent pas porte `data-en-plus` : langue en pied de page, questions supplémentaires. Ton : [docs/ton-du-site.md](../docs/ton-du-site.md).

## Adresses

| Français | Anglais | Page |
|---|---|---|
| `/` | `/en/` | Accueil, côté jeu |
| `/pro/` | `/en/pro/` | La même, côté travail ; on passe de l'une à l'autre sans recharger |
| `/share/`, `/technologie/`, `/telecharger/`, `/guide/…`, `/mentions-legales/` | `/en/share/`, `/en/technology/`, `/en/download/`, `/en/guide/…`, `/en/legal/` | Pages de lecture |
| **`/app/`** | la même | **L'adresse courte des QR codes** : iPhone et iPad vers l'App Store, Android vers Google Play, téléviseur LG vers son article, le reste vers Télécharger, dans la langue de l'appareil |

`/jeu/` et `/en/play/` renvoient à l'accueil. Les ancres des anciens sites (`/#questions`, `/guide/#apple-tv`…) mènent toujours au bon endroit. `/telecharger/`, `/mentions-legales/#confidentialite` et `site/updates/` sont cités par les apps : ne pas les déplacer.

## Images

- **Captures du guide** : un commentaire `<!-- capture : admin.reseau | légende -->` dans l'article. `node site-src/captures.mjs` remplit les emplacements vides avec l'écran des maquettes ; `node site-src/captures.mjs --app=admin` les remplace par l'app, photographiée par le banc avec sa vitrine (`--binaire=<chemin>` pour une app compilée) ; `--etat` dit d'où vient chaque image. Jamais un vrai ordinateur : la vitrine ne connaît que ses données d'exemple.
- **Images de partage** : `node site-src/partage.mjs`.
- **Photos** : `site/assets/img`, en 800 et 1536 points de large.

## Avant une PR

```bash
node --test site-src/essais/site.test.mjs
```

```bash
node site-src/essais/comportement.mjs
```

```bash
cd tests/maquettes && node banc.mjs essaie site
```

Le premier vérifie liens, langues, ton et poids ; le deuxième ce que fait la page dans Chrome ; le troisième compare aux maquettes (`site-mobile` pour le téléphone).

## Avant une mise en ligne

1. **App Store** : mettre l'adresse de l'app dans `APP_STORE` (`adresses.mjs`). Vide, l'iPhone et l'iPad vont à leur article du guide. **Si l'app n'y est pas ce jour-là**, ces endroits disent qu'elle y est, en français et en anglais, et sont à changer :
   - `textes/fr.json`, `textes/en.json`, `download.links` : l'étiquette « App Store » des lignes « iPhone et iPad » et « Apple TV » ; `download.os.ios`, `button` : « Installer sur cet iPhone » (l'iPad en découle) ;
   - `guide/*/iphone-ipad.md` et `guide/*/apple-tv.md` : `description` de l'en-tête, et première étape de « Installer l'app » ;
   - `guide/*/faq.md` : « KyberNow est-il sur l'App Store ? » ;
   - `guide/*/mettre-a-jour.md` : ligne « Apple TV, iPhone, iPad » du tableau ;
   - `llms.txt` : « KyberNow Link », phrase « Apple TV and iPhone/iPad apps are on the App Store ».

   Contrôle : `grep -rn "App Store" site-src --include="*.json" --include="*.md" --include="llms.txt"`.
2. Remplacer les captures par celles des apps finies.
3. Relire `CHANGELOG.md` et le guide, avancer la date `relu:` des articles revus et `JOUR` dans `generer.mjs`.
4. `node site-src/generer.mjs --restes` : les fichiers de `site/` que plus rien ne cite.

## Ce que le site s'interdit

Aucun service extérieur, aucun traceur, aucune requête vers un autre site. La seule chose gardée est la langue choisie, dans le navigateur (`kn-lang`). Le thème suit l'appareil. Sans JavaScript, tout se lit ; sans carte graphique ou en mouvement réduit, la descente devient un fondu.
