# Mouvement de l'interface 0.90

[English](mouvement.en.md) · Français

Contrat commun aux apps Link, à Admin, au relais, aux installateurs et au site. Il décrit les six gestes des maquettes « Cristal » (`docs/refonte-0.90/cristal/mouvement.js`) et l'ouverture du bloc. Les valeurs sont dans [`brand/v3/source/jetons.json`](../brand/v3/source/jetons.json) (`motion`, `curves`) et arrivent dans chaque langage par `brand/v3/produits`.

Un menu naît de la commande qui l'ouvre. Un **front** de lumière à 45°, parallèle à la coupe du symbole, traverse la surface et révèle chaque élément à son passage. Ce qui se ferme va plus vite que ce qui s'ouvre, par le même chemin.

## Règles

1. Une seule animation par geste. Les anciennes entrées de menus sont remplacées, pas ajoutées.
2. Rien n'attend la fin d'une animation : le clic, le clavier, la manette et le lecteur d'écran agissent dès le début.
3. Un geste contraire repart d'où est le front, dans le même sens.
4. Une valeur qui change ne rejoue jamais l'entrée de son panneau.
5. Un flou d'arrière-plan est coupé pendant qu'un front avance (fond uni `sessionFrontFill`), puis rendu.
6. Les menus, dialogues et notifications du système gardent leur mouvement.
7. Le mouvement réduit du système est suivi à tout moment, sans relancer l'app.

## Où est le calcul

| Où | Quoi |
|---|---|
| `kybernow_rules::motion` (`apps/core/rules/src/motion.rs`, repris par le cœur : `kybernow_core::rules::motion`) | Le calcul pur : plan d'un front, découpe, trait, arrivée des éléments, courbes. Sans allocation ni dépendance |
| `brand/v3/produits/web/mouvement.js` | Le même calcul, et les six gestes prêts pour une page |
| `brand/v3/produits/swift`, `kotlin` | Durées et courbes seules (`KN.Motion`, `KnTokens.Motion`) |
| `brand/v3/source/mouvement-vecteurs.json` | Les relevés de la maquette dans Chrome : les essais des deux calculs les suivent au centième de point |

**Une app native appelle le cœur une fois par geste**, au départ : `Front::open(…)` rend le plan (sens, départ, arrivée, durée, courbe), `front.item(…)` le retard de chaque élément. Son moteur (Core Animation, SwiftUI, Compose) anime ensuite une seule valeur, la distance `d`, avec cette courbe. Les structures sont `repr(C)` et tiennent sur la pile : l'appel par un pont ne se mesure pas. Les fonctions de pont (`apps/apple`, `apps/android/jni`) s'ajoutent avec le premier écran qui s'en sert. Linux et les téléviseurs LG, qui dessinent eux-mêmes, lisent `distance_at(ms)` à chaque image, sans pont. Windows, Admin, le client web, les installateurs et le site utilisent `mouvement.js`.

L'app Android fait ce calcul en Kotlin (`apps/android/app/src/main/java/fr/leslignesclaires/kybernow/ui/cristal/Front.kt`) : ses essais tournent sans bibliothèque native. `FrontTest` le tient aux mêmes relevés que le cœur. Une règle qui change se change aux trois endroits : cœur, page web, Kotlin.

## Le front

Repère de la surface : origine en haut à gauche, y vers le bas, `L` × `H` points, `c` le côté du coin coupé en bas à droite (0 sans coin coupé).

**Sens et départ.** Le centre de la commande est rabattu dans la surface : `x` borné à [0, L], `y` à [0, H].

- `(x + y) / (L + H) ≤ 0,5` : le front part du **haut gauche**. C'est le cas d'une commande au-dessus ou à gauche. Départ : `d₀ = max(36, 0,55 × (x + y))`.
- sinon, il part du **bas droite** : `d₀ = max(36, 0,55 × (L + H − x − y))`.
- sans commande : haut gauche, `d₀ = 44`.

**Découpe.** Pour une distance `d`, on garde :

| Départ | Points visibles | Polygone |
|---|---|---|
| Haut gauche | `x + y ≤ d` | (0, 0), (d, 0), (0, d) |
| Bas droite | `(L − x) + (H − y) ≤ d`, hors du coin coupé | (L, H − c), (L, H − d), (L − d, H), (L − c, H) |

Les points débordent de la surface : ses bords les arrêtent. La pente est toujours celle de la coupe du symbole, de bas à gauche vers haut à droite.

**Trait de lumière**, à l'ouverture seulement : 2 points d'épaisseur, couleur `beam`, parallèle au front, son axe décalé d'un point en x et en y vers l'intérieur (`x + y = d − 2`). Deux lueurs `sheath` : flou 10 et étalement 1, puis flou 34, étalement 4 et opacité 0,45. Il est coupé par les bords arrondis de la surface. Opacité 1 jusqu'à la moitié du temps, puis 0 à la fin, en ligne droite.

## Les six gestes

### Ouvrir (`ouvre`, `Front::open`, `open`)

- `d` va de `d₀` à `L + H − c` (haut gauche) ou `L + H` (bas droite), courbe `out`.
- Durée : `min(420, 250 + 0,11 × (L + H))` ms.
- Chaque élément visible (40 au plus) passe de transparent à opaque en 260 ms, courbe `out`, et glisse de 7 points en x et en y **dans le sens du front** : depuis (−7, −7) en partant du haut gauche, depuis (+7, +7) sinon.
- Son retard : `p × durée × 0,42`, où `p` est la place de son coin le plus proche du départ : `(x + y) / (L + H)`, ou `(L + H − x − y − l − h) / (L + H)`.

### Fermer (`ferme`, `Front::close`, `close`)

- `d` va de la surface entière à `0,6 × d₀`, 170 ms, courbe `sym`, sans trait.
- La surface entière garde son opacité jusqu'à la moitié du temps, puis s'efface en ligne droite.
- L'appelant retire la surface à la fin. Il attend cette fin avant de rendre la découpe d'origine, sinon la surface réapparaît une image.

### Passer (`passe`, `swap_*`, `swap`)

Page suivante, retour, onglet, sous-menu. Sens 1 : plus loin ; −1 : retour.

- L'ancien contenu, figé, s'efface en 90 ms en ligne droite et glisse de 18 points à l'opposé du sens.
- La surface prend sa nouvelle taille en 260 ms, courbe `out`, si elle change de plus d'un point.
- Le nouveau contenu entre en cascade : décalage de 10 points du côté du sens, 12 ms de retard de départ.

### Déplier (`deplie`, `expand`)

- Hauteur et opacité, de la valeur du moment à la hauteur entière en 260 ms (`out`), ou à zéro en 170 ms (`sym`). L'opacité de départ est la part découverte.
- À l'ouverture neuve, le contenu entre en cascade sans décalage, 40 ms de retard.

### Repère (`repere`, `marker`)

Le fond du choix actif glisse et change de taille en 240 ms, courbe `out`. Première pose : sans animation. Un seul repère par groupe.

### Cascade (`cascade`, `list_item`)

Liste ou résultats qui arrivent : 24 éléments au plus, fondu et glissement de 14 points en 240 ms, courbe `out`, 22 ms d'écart, 220 ms de retard au plus. Les suivants sont là d'office.

## Interruption

| Ce qui arrive | Ce qui se passe |
|---|---|
| Rouvrir pendant une fermeture | Le front repart de sa distance, **même sens**, durée d'une ouverture entière ; les éléments ne rejouent pas leur entrée |
| Fermer pendant une ouverture | Même sens ; il part de sa distance et finit à `0,6 × d₀` de la commande donnée |
| Replier pendant un dépli, ou l'inverse | La hauteur part de sa valeur ; pas de cascade |
| Passer pendant un front | Le front est arrêté net, la surface est entière |

## Mouvement réduit

| Geste | À la place |
|---|---|
| Ouvrir | Fondu de 120 ms |
| Fermer | Fondu de 90 ms |
| Passer, déplier, repère, cascade | Rien : l'état final tout de suite |
| Bloc à la connexion | Le trait est allumé d'un coup, l'image vient en fondu de 220 ms ; 200 ms au retour |

## Le bloc

Deux valeurs, de 0 à 1 : `feu` (le trait traverse la coupe) et `ouv` (les moitiés s'écartent). Ce qu'elles dessinent est dans [plongee.md](plongee.md).

| Geste | Valeur | Durée | Courbe |
|---|---|---|---|
| Étape d'une connexion | `feu` → étapes franchies / nombre d'étapes | 260 ms (200 ms la première) | `out` |
| Lueur d'une connexion en cours | un passage dans la coupe | boucle de 1 600 ms, dont 1 310 de passage | `wait` |
| Connexion, 1 | `feu` → 1 | 360 ms × (1 − feu) ; au bout des étapes, 120 ms | `beam` |
| Connexion, 2 | `ouv` → 1 | 690 ms × (1 − ouv) | `split` |
| Fin de session, 1 | `ouv` → 0 | 640 ms × max(0,3 ; ouv) | `join` |
| Fin de session, 2 | `feu` → 0 | 360 ms | `out` |
| Un ordinateur s'éteint ou se rallume | `vie` | 700 ms | `out` |
| Changer d'image derrière le bloc | fondu de l'ancienne | 420 ms | `ease-out` du système |

`feu` part tout de suite. `ouv` part dès que le trait est allumé et qu'il y a une image où entrer : la dernière connue suffit, la première image de la session n'est pas attendue. Sans aucune image, le bloc reste allumé jusqu'à la vidéo, qui vient en fondu. Un nouvel appel reprend les valeurs du moment. Une connexion annulée avant l'ouverture éteint le trait sans attendre.

Les étapes, leurs marques et la lueur : [plongee.md](plongee.md), « Les étapes ». C'est la seule boucle de l'interface ; elle s'arrête avec l'écran de connexion.

**Entrer par un bord** ([ecran-en-plus.md](ecran-en-plus.md)). Un appareil devenu un écran de plus a le bloc à cheval sur le bord qui touche l'ordinateur : le gauche s'il est posé à droite, et l'inverse. `edge_place` donne sa place : sur le bord, à mi-hauteur, côté `min(0,52 × largeur ; 0,62 × hauteur)`. Le bloc s'y rend en 360 ms, courbe `out`, pendant que le trait s'allume, puis s'ouvre et se referme là, avec les gestes de ce tableau. Mouvement réduit : à sa place tout de suite, puis le fondu.

La stèle d'une console suit les mêmes étapes, avec ses propres durées : [plongee.md](plongee.md), « La stèle des consoles ».

## Démarrage

Le système montre une image fixe, le bloc éteint, sans texte. La première image de l'app est la même, au même endroit ; puis (`startup` dans `jetons.json`, en millisecondes depuis cette première image) :

| Départ | Ce qui bouge | De … à |
|---|---|---|
| Normal, 640 ms | le bloc s'allume | 0 à 200 |
| | le trait passe dans la coupe, courbe `beam` | 90 à 330 |
| | le bloc rejoint sa place et sa taille | 200 à 560 |
| | la dernière image de l'ordinateur paraît | 240 à 600 |
| | l'accueil paraît et monte de 10 points | 330 à 640 |
| | l'accueil est là : le trait s'éteint, courbe `out`, sauf si une connexion a commencé | 640 à 1000 |
| Première ouverture, 560 ms | le bloc, éteint, rejoint sa place | 60 à 420 |
| | l'accueil de bienvenue | 200 à 560 |
| Depuis un titre | le bloc s'allume sur place ; le trait suit la connexion ; l'image s'ouvre comme à une connexion | selon le réseau |

Sauf le trait, tout suit la courbe `out`. L'accueil accepte un appui dès qu'il se voit. Démarrage lent : rien avant 2 s, puis ce que l'app fait ; après 8 s, « Ouvrir sans attendre ». Mouvement réduit : l'accueil tout de suite, en fondu de 200 ms.

Les images fixes par système sont dans `brand/v3/produits/demarrage`. L'image du système et la première de l'app doivent se superposer au pixel : une app qui sait exporter son propre bloc remplace l'image par cette exportation. Raisons et limites : [DEMARRAGE.md](refonte-0.90/DEMARRAGE.md).

## Vérifier

- `cargo test -p kybernow-rules motion` : le calcul du cœur contre les relevés.
- `node --test "brand/v3/tests/*.test.mjs"` : le calcul des pages, et la source contre les maquettes.
- `node brand/v3/tools/releve-mouvement.mjs --web` : le module des pages, joué dans Chrome, rend exactement les relevés de la maquette.
- Dans une app : figer le geste à 10, 25, 50 et 75 % et comparer à `brand/v3/planche/mouvement-maquette.png`.

## Limites connues de la maquette

- Rouvrir dans la seconde moitié d'une fermeture rend d'un coup son opacité à la surface : seule la distance repart d'où elle est. Une app native peut reprendre aussi l'opacité.
- La fermeture remet la découpe d'origine deux images après la fin : la surface doit être cachée avant.
