# La vitrine

Un mode d'essai de l'app qui affiche un écran précis des maquettes, avec leurs données, et ne bouge plus. Le banc le photographie.

## Ce que l'app reçoit

| Apps natives (environnement) | Apps web (adresse) | Valeur |
|---|---|---|
| `KYBERNOW_VITRINE` | `vitrine` | identifiant de l'écran : `link.eteint.demande` |
| `KYBERNOW_VITRINE_LANGUE` | `langue` | `fr` ou `en` |
| `KYBERNOW_VITRINE_THEME` | `theme` | `clair` ou `sombre` |
| `KYBERNOW_VITRINE_INSTANT` | `instant` | absent : au repos ; sinon, millisecondes écoulées depuis le geste |
| `KYBERNOW_VITRINE_TAILLE` | taille de la page | `1280x800`, en points logiques, contenu seul |
| `KYBERNOW_VITRINE_DONNEES` | `/_vitrine/donnees.json` | les données communes ([donnees.json](donnees.json)) |
| `KYBERNOW_VITRINE_IMAGES` | `/_vitrine/images/` | jaquettes et images des titres |
| `KYBERNOW_VITRINE_SORTIE` | | où écrire l'image, si l'app sait se photographier (PNG, à la densité de l'écran) |
| `KYBERNOW_VITRINE_PRET` | | fichier à créer quand l'écran est prêt |

Linux, LG, Android (Roborazzi) et les apps du Mac dessinent tout en un seul lancement : `KYBERNOW_VITRINE_LISTE` est un fichier JSON, une ligne par image : `{ecran, langue, theme, instant, taille, densite, sortie}`. Sur iPhone, iPad et Apple TV, `KYBERNOW_VITRINE_SUITE` est un fichier JSON que le banc réécrit à chaque écran, `{ecran, theme, instant, pret}` : l'app le relit, s'y met, puis crée le fichier `pret` (ou `pret.inconnu`), et le banc photographie le simulateur ; `pret` contient « tournee » si l'écran a refusé de tourner et que l'app a couché sa vue elle-même : le banc redresse l'image ; une ligne `coupe<tabulation>texte` par texte dessiné avec « … » (apps/ios/tests/drawer) ; un lancement par langue. Dans l'émulateur Android, les noms du tableau arrivent en extras d'intention, et l'app écrit « prete <écran> » dans logcat, sous l'étiquette `KYBERNOW_VITRINE`.

## Ce que l'app fait

1. Elle remplit son **vrai** modèle avec `donnees.json`, puis montre son **vrai** écran. Jamais une copie de l'écran faite pour la photo : le banc ne prouverait plus rien.
2. Elle ne parle ni au réseau, ni à une Station, ni au trousseau.
3. Elle arrête ce qui bouge : animations à l'instant demandé, horloges, mesures, curseur de texte. L'heure est dans `donnees.json`.
4. Quand polices et images sont là, elle écrit l'image et crée le fichier « prêt ». Une app web pose `data-vitrine="prete"` sur `<html>`.
5. Un identifiant `mouvement.<nom>` demande une animation de [mouvements.json](../mouvements.json) : l'app se met sur l'écran `depuis`, au repos, joue le geste, puis se fige à l'instant demandé. Dans une app web, le banc tient l'horloge (minuteurs, `requestAnimationFrame`, animations CSS) : il suffit de jouer le geste.
6. Identifiant inconnu : elle le dit et s'arrête (code 3), ou pose `data-vitrine="inconnue"`. Le banc compte l'écran comme non fait. Jamais un autre écran à la place.

`node banc.mjs ecran <identifiant>` dit ce que l'écran contient : textes, places, tailles, couleurs, polices.

## Jamais dans une version livrée

| Plateforme | Garde |
|---|---|
| Swift (Mac, iPhone, iPad, Apple TV) | `#if DEBUG` autour du fichier entier |
| Rust (Windows, Linux, LG, relais) | `#[cfg(feature = "vitrine")]`, absente des options par défaut |
| Android | le dossier `src/debug/`, ou les tests |
| Svelte | `if (import.meta.env.DEV) await import('./lib/vitrine')` |
| Site | rien : ce sont les vraies pages |

Le mot `KYBERNOW_VITRINE` doit figurer dans tout code de vitrine. Avant une publication, `node banc.mjs livraison <fichiers>` ouvre les paquets et refuse ceux qui le contiennent.

## Relevé facultatif

À côté de l'image `<écran>.<langue>.<thème>.png`, une app peut poser le `.json` du même nom : `{"taille":[l,h],"elements":[{"texte":"…","role":"button","r":[x,y,l,h]}]}`. Il est **nécessaire** pour les menus dessinés par le système (`"comparaison": "textes"` au catalogue), dont on ne compare que les entrées.
