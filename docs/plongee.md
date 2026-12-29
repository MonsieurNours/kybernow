# Le bloc et la plongée : ressources et contrat de rendu

[English](plongee.en.md) · Français

> **Les moteurs sont écrits** : pour poser le bloc dans un écran, lire « [Mode d'emploi](#mode-demploi) » suffit. Le reste est le contrat qu'ils suivent.

Le bloc représente un ordinateur : une moitié en plâtre, une moitié en cristal, un trait de lumière dans la coupe. La dernière image de l'ordinateur vit derrière lui et dans le cristal, qui la réfracte. À la connexion, le trait s'allume, les moitiés s'écartent, l'image devient nette et on entre dedans, sans coupure. Ce document suffit pour écrire une version Metal, Direct3D, WebGL ou OpenGL ES sans relire les maquettes. Les durées et les courbes sont dans [mouvement.md](mouvement.md).

## Fichiers

Tout est dans `brand/v3` ; `python3 brand/v3/tools/plongee.py` refait les textures et les images depuis les rendus de la maquette.

| Dossier | Contenu | WebP | PNG |
|---|---|---|---|
| `source/plongee/plongee.frag`, `.vert` | Le programme de référence (GLSL ES 3.00), mot pour mot celui de la maquette | | |
| `produits/plongee/textures/960` | Les six textures, 960 × 960 | 173 Ko | 835 Ko |
| `produits/plongee/textures/480` | Les mêmes, 480 × 480 | 64 Ko | 310 Ko |
| `produits/plongee/images`, `images-png` | Le bloc en images : repli, listes, page d'identité ; en PNG, les moitiés en 480 | 702 Ko | 2,1 Mo |
| `produits/plongee/reference` | Treize rendus de référence, avec toutes leurs entrées (`reference.json`) | | |

### Textures

| Nom | Canaux utiles | Contenu | Lecture |
|---|---|---|---|
| `carte-x`, `carte-y` | R, V | Déplacement du regard à travers le cristal, en x et en y (y vers le **haut**), sur 16 bits : `v = R × 256 + V` ; déplacement `= (v / 65535 × 2 − 1) × 2`, en côtés du bloc | Texel exact (`texelFetch`), sans interpolation ni niveaux |
| `g-cle` | R, V, B, A | Moitié de plâtre éclairée | Trilinéaire, avec niveaux |
| `d-cle` | R, V, B, A | Reflets de la moitié de cristal | Trilinéaire, avec niveaux |
| `lumiere` | R, V, B | R : lumière du trait sur le plâtre ; V : sur le cristal ; B : distance au bord | Trilinéaire, avec niveaux |
| `facettes` | R | La gemme, du sombre à l'éclat | Trilinéaire, avec niveaux |

- L'alpha n'est **pas** prémultiplié. Un décodeur qui prémultiplie d'office (Core Graphics, `Bitmap` d'Android) doit en être empêché, ou l'alpha redivisé.
- Aucune conversion de couleur : les octets du fichier vont tels quels dans une texture `RGBA8` **sans** `sRGB`. Le programme calcule dans l'espace codé, et sa sortie est du sRGB déjà codé.
- Bords : `CLAMP_TO_EDGE` partout.
- Les cartes ne supportent ni compression avec pertes, ni format de texture compressé, ni changement de taille interpolé. Les quatre autres peuvent passer en ASTC ou BC7.

### Quelle taille, quel format

| Plateforme | Taille | Format | Mémoire vidéo |
|---|---|---|---|
| Mac, iPhone, iPad, Apple TV 4K | 960 | WebP (ImageIO) | 26 Mo |
| Windows, Admin, client web, site | 960 | WebP | 26 Mo |
| Android, téléphone et tablette | 960 | WebP | 26 Mo |
| Android TV | 960 ; 480 quand l'appareil a peu de mémoire (`liveBlock`) | WebP | 26 Mo, ou 6,5 |
| Téléviseurs LG | 480 | PNG (l'app ne lit que lui) | 6,5 Mo |
| Linux, Steam Deck | 960 | PNG | 26 Mo |
| Raspberry Pi | 480 | PNG | 6,5 Mo |

Ajouter l'image de l'ordinateur : 10,5 Mo en 1920 × 1080 avec ses niveaux. En 480, l'écart moyen avec le rendu en 960 est de 0,8 niveau sur 255 (`reference/veille` et `veille-480`). Règle : 480 dès que le bloc fait moins de 500 pixels réels de côté, ou que la mémoire est comptée. Un paquet ne contient que la taille et le format qu'il utilise.

## Entrées

Une surface opaque qui remplit la scène. Un seul triangle plein écran ; tout est dans le programme de pixels. Repère du programme : pixels réels, origine en haut à gauche, y vers le bas.

| Uniforme | Type | Valeur |
|---|---|---|
| `R` | vec2 | Taille de la surface de rendu, en pixels |
| `C` | vec2 | Centre du bloc, en pixels |
| `S` | float | Côté du bloc : `0,965 × côté de la maquette × densité` |
| `ir` | vec2 | Taille de l'image de l'ordinateur, en pixels |
| `im` | texture | Cette image, avec tous ses niveaux, trilinéaire ; cadrée pour remplir (`cover`) |
| `ptr` | vec2 | Inclinaison (« Pointeur », plus bas), multipliée par `1 − ouv` ; 0 en mouvement réduit et au toucher |
| `feu` | float | Trait allumé d'un bout à l'autre, 0 à 1 |
| `ouv` | float | Ouverture : 0 fermé, 1 l'image remplit la surface |
| `fx` | float | `max(0, ouv)` |
| `vie` | float | 1 en ligne, 0 éteint |
| `fond` | float | 1 avec une image, 0 sans : le fond est alors l'encre |
| `voile` | float | Clarté de l'image derrière le bloc ; 1 dans Link, 0,85 sur le site, 0,7 sur la page d'identité |
| `jour` | float | 1 en thème clair, 0 en sombre ; la télé est toujours sombre |
| `cale` | float | `1,25 × √(R.x² + R.y²) / S` |
| `teinte` | vec3 | `dive` de la teinte : Spectre (0,50 0,40 1), Glacier (0,13 0,60 0,86) |
| `encre` | vec3 | Fond du thème : `#05070A` en sombre, `#F2F5F6` en clair, divisé par 255 |
| `cx cy gc dc lu fa` | textures | `carte-x`, `carte-y`, `g-cle`, `d-cle`, `lumiere`, `facettes` |

`t` est déclaré et ne sert pas ; le canal B des cartes est lu et ne sert pas.

Le bloc occupe 90 % de ses textures : le programme en tient compte (`× 0,9`).

## Sortie

Couleur opaque, sRGB codé, avec un grain d'un niveau et demi au plus contre les bandes. Les textes et les commandes se posent par-dessus, dans la vue de l'app.

Ce que fait le programme, dans l'ordre :

1. **Fond** : l'image floutée (niveau 2,6, cinq lectures), assombrie sauf autour du bloc ; elle devient nette et pleine quand `ouv` avance.
2. **Halo** de la teinte autour du bloc, plus fort en bas à droite.
3. **Sol**, tant que `ouv` < 0,5 : ombre de contact et reflet flou du bloc.
4. **Ouverture** : l'image nette dans la bande entre les deux coupes, large de `ouv^1,55 × S × 0,62 × (1 + 0,62 × cale)` de chaque côté.
5. **Moitiés** : le plâtre prend la lumière du décor et celle du trait ; le cristal montre l'image déplacée par les cartes, avec trois déplacements un peu différents pour le rouge, le vert et le bleu, puis ses facettes et ses reflets. Elles s'écartent le long de la normale à la coupe et grandissent.
6. **Trait** : allumé jusqu'à `mix(−0,70 ; 0,70 ; feu)` le long de la coupe, avec un éclat à sa tête ; une veille à 34 % quand l'ordinateur est en ligne.

## Quand dessiner

- **Seulement quand une entrée change** : pas de boucle au repos. Le bloc est immobile sur l'accueil.
- Densité : au plus 1,5 pixel par point, et 1920 pixels de large. Exception : la première image d'un démarrage a tous les pixels de l'écran, comme celle du système qu'elle remplace.
- **Pointeur** en (px, py), sur une surface L × H, bloc centré en (Cx, Cy) : la cible est `ptr.x = borne(1,5 × (px − Cx) / L)` et `ptr.y = 0,7 × borne(1,5 × (py − Cy) / H)`, bornes −1 à 1. Pointeur sorti, toucher ou mouvement réduit : (0, 0). L'inclinaison rejoint sa cible de 12 % par image à 60 Hz : à une autre cadence, `1 − 0,88^(60 × durée de l'image en secondes)`. C'est pour Link (9°) ; la page d'identité va jusqu'à 11/9 et le site jusqu'à 8/9.
- Changer d'image : garder l'ancien rendu et le fondre en 420 ms. Changer de teinte : la couleur rejoint la nouvelle de 12 % par image à 60 Hz.
- La surface est libérée dès que la session couvre l'écran, une fois la plongée finie.

## L'image de l'ordinateur

- La dernière image de la session, gardée sur l'appareil, réduite à 1920 pixels de large au plus, en SDR (une image HDR est ramenée en SDR avant).
- Sans image (premier lancement, réglage « Garder la dernière image » coupé) : `fond = 0`, une texture noire opaque de 1 × 1 liée à `im`, et `ir = (16, 9)`. Le programme lit quand même `im` pour le cristal, qui montre alors ses seules facettes (`reference/sans-image`). Ne jamais laisser `im` sans texture : seul WebGL garantit du noir.
- Pendant la connexion, elle peut être remplacée par la première image reçue dès que `ouv` > 0.

## Repli sans carte graphique

Trois niveaux ; l'app choisit au lancement et descend d'un niveau si la carte met plus de 16 ms à finir un rendu trois fois de suite. Seul compte ce temps, jamais l'écart entre deux images : un écran à 30 Hz ou une app occupée ne prouvent rien. Les cinq premiers rendus d'un geste sont ignorés, et chaque connexion redonne sa chance au bloc vivant, trois fois au plus.

| Niveau | Quand | Quoi |
|---|---|---|
| 1. Vivant | OpenGL ES 3.0, WebGL 2, Direct3D 11 ou Metal | Ce qui précède |
| 2. En images | Pas de carte graphique utilisable, ou trop lente | Les images du bloc, composées en deux dimensions |
| 3. Fixe | Mouvement réduit, ou dessin par le processeur | L'image du bloc fermé, puis un fondu vers la session |

**Dans les moteurs livrés**, le niveau 2 est un second programme (`images.glsl`), dessiné lui aussi par la carte : moins de lectures, OpenGL ES 2.0 suffit. Il sert aussi aux installateurs, à la première image d'une app et à la stèle. Sans aucune carte graphique, avec des images illisibles ou un contexte perdu, niveau 3 directement.

**Niveau 2.** Pour un bloc de centre (x, y) et de côté `s` (celui de la maquette, sans 0,965) dans une surface L × H ; `r = 1/√2` :

```
f  = ouv^1,7                    cx = mix(x, L/2, ouv^1,2)      cy = mix(y, H/2, ouv^1,2)
w  = f × (max sur les quatre coins de |(a − cx) + (b − cy)| × r + 4)
lm =      max sur les quatre coins de |(a − cx) − (b − cy)| × r + 4
k  = 1 + (max(1,45 ; lm / (0,659 s)) − 1) × f        B = 0,659 s k
```

De l'arrière vers l'avant :

1. fond uni du thème, ou l'image à 30 % sous un voile de ce fond ;
2. `sol-<teinte>` en sombre : à (x − 0,604 s, y + 0,484 s), de 1,208 s × 0,21 s, opacité `max(0, 1 − 5 ouv) × (0,5 + 0,5 feu)` ;
3. si `ouv` > 0, l'image nette, cadrée pour remplir et grandie de `1 + 0,14 (1 − f)`, découpée par le quadrilatère de sommets P(B, −w), P(B, w), P(−B, w), P(−B, −w), où `P(a, b) = (cx + (a + b) r, cy + (b − a) r)` ; entière à `ouv` = 1 ;
4. la moitié de plâtre `g-<nuit|jour>`, carré de côté `s` centré en (cx, cy), grandi de `k` autour de son centre et déplacé de (−w r, −w r) ;
5. la moitié de cristal `d-<teinte>-<nuit|jour>`, pareil, déplacée de (+w r, +w r) ; par-dessus, la même en mode « écran », opacité `0,42 feu` en sombre et `0,3 feu` en clair ;
6. la **lueur** du trait sur le plâtre, découpée à la silhouette de `g` : un dégradé à 135° sur le carré, d'opacité `0,12 + 0,88 feu`, qui suit la moitié de plâtre. En sombre, mode normal : transparent à 35 %, `rgb(128 92 255)` à 0,13 à 42 %, `rgb(140 100 255)` à 0,5 à 48,6 %, `rgb(196 172 255)` à 0,86 à 50 %. En clair, mode « produit » : transparent à 36 %, `rgb(122 88 255)` à 0,16 à 42 %, `rgb(140 100 255)` à 0,62 à 49,5 %, `rgb(190 165 255)` à 0,95 à 50 %. En Glacier, mêmes places qu'en sombre à partir de 36 % : `rgb(40 180 225)` à 0,14, `rgb(50 190 235)` à 0,5, `rgb(170 235 255)` à 0,86 ; en clair, elle garde le mode « produit » ;
7. si `ouv` > 0, les **tranches** de la coupe : sur chaque moitié, une bande le long de la coupe, vers l'intérieur de la bande, large de `t = min(0,42 w ; 0,042 s) × r` en x et en y, dégradé à 135° : `#6D5BFF` à 30 %, `#B9A8FF` à 49 %, `#F4F1FF` à 50 %, `#A893FF` à 51 %, `#6D5BFF` à 70 % (Glacier : `#1F9CC4`, `#A5E6FA`, `#F4FCFF`, `#86DCF5`, `#1F9CC4`). Elles suivent le déplacement et l'échelle de leur moitié, et passent sous sa face ;
8. bloc fermé : le trait, du point (3,65 %, 96,77 %) du carré, long de 130,96 % du côté, à −45,26°, couleur `core` ; épaisseur `max(1,4 ; 0,0042 s)` au repos, puis `max(2 ; 0,0095 s)` sur la part `feu` de sa longueur ; bloc ouvert : un trait de 2,5 points sur chaque bord de la bande, opacité `0,95 × min(1 ; 1,6 (1 − f))`.

Ordinateur éteint : `d-eteint-<nuit|jour>`, le plâtre à 42 % de sa clarté en sombre et 80 % en clair, ni trait, ni sol.

**Petites tailles** (listes, cartes, jusqu'à 96 points) : `p-<teinte|eteint>-<nuit|jour>`, 288 × 286. **Produits en volume** : `m-gauche` (Station), `m-droite` (Link), `m-deux` (Share), `m-aucune` (Admin), 480 × 480.

## La stèle des consoles

Une console PlayStation n'est pas un cube mais une **stèle** : même plâtre, même cristal, même coupe à 45°, debout, en Rubis. La forme le dit avant la couleur. Elle n'a pas de version vivante : toujours en images, sans réfraction (`set_look(Stele, Rubis)` suffit, le moteur fait le reste). Mesures : `stele` dans `source/jetons.json`. Fichiers : `produits/stele`.

| Fichier | Usage |
|---|---|
| `d-rubis-<nuit\|jour>` (960 en WebP, 480 en PNG) | Moitié basse de la grande stèle ; la haute est `g-<nuit\|jour>` |
| `petite-<allumee\|eteinte>-<nuit\|jour>` (300 × 500) | La stèle entière, pour les listes et la barre de session, jusqu'à 250 points de haut |

**Grande stèle**, de hauteur `h`, centrée en (x, y) : largeur `w = 0,6 h`, moitiés de `w` × `S`, avec `S = 0,8 h`. Coordonnées depuis le coin haut gauche de la stèle :

- **Haut** : le rectangle (0, 0, w, S), rayons 0,075 h en haut à gauche et 0,02 h en haut à droite, coupé du point (w, S − w) au point (0, S). Image carrée de 1,07 S, posée en (−0,02 w ; −0,02 S).
- **Bas** : le rectangle (0, h − S, w, S), rayons 0,075 h en bas à droite et 0,02 h en bas à gauche, coupé du point (w, h − S) au point (0, h − S + w). Image carrée de 1,05 S, débordant de 0,015 w à droite et de 0,015 S en bas.
- **Trait** : au centre, long de 1,414 w, à −45°. Au repos 2 points, `#FFF1F8` ; allumé 4 points, `#FFFAFD`, sur la part `feu`, depuis le bas gauche ; lueurs 5, 14 et 34 points.
- **Fond** : l'image de la partie, floutée de 11 points, à 46 % de sa clarté en sombre ; en clair, à 34 % d'opacité.

**Ouverture** (`feu` puis `ouv`, comme le bloc) : 300 ms, courbe `beam`, puis 720 ms, courbe `split`. Fermeture : 560 ms, `join`, puis 300 ms. Avec `n = 0,92 L × ouv^1,7` (L : largeur de la surface), les moitiés partent de (−n r, −n r) et (+n r, +n r) et grandissent de `1 + 1,7 ouv` autour de leur centre ; le trait disparaît à `ouv` = 1/6. L'image nette est découpée par les quatre points `(x + (a B + b n) r, y + (−a B + b n) r)`, a et b valant ±1, avec `B = 0,71 w + 1,3 L × ouv^1,2`.

Éteinte : plâtre à 42 % de sa clarté en sombre et 80 % en clair, cristal `d-eteint`, trait à l'encre.

## Les étapes

L'écran de connexion montre trois étapes, toujours visibles, et une lumière qui passe : elle dit « ça avance », jamais « à tel pourcentage ». Contrat : [FONCTIONS.md](refonte-0.90/FONCTIONS.md), section 1. Tout est calculé une fois, dans `kybernow_rules::steps` ; l'app dit ce que le cœur annonce et pose ce qu'elle reçoit.

| L'app dit | Quand |
|---|---|
| chemin | À la création : ordinateur ; console allumée (deux étapes) ; console en veille (réveil en plus) |
| `at(étape)` | À chaque `Status` du cœur : `Preparing`, `Connecting`, `FirstImages`, `StationRestarting`. Dans n'importe quel ordre : un retour en arrière se voit aussitôt |
| `picture()` | Avec `open()` du bloc, quand la première image est là. L'affichage s'arrête où il en est : l'image n'attend jamais |
| `stop()` | Avec `close()` du bloc, dès que la connexion est annulée ou échoue : l'écran qui part ne rallume plus le bloc. Pages : `stop()` de ce que rend `run` |
| `tick(heure)` | À chaque image, puis seulement quand `next` le demande : 0, à la prochaine image ; un délai, dans tant de ms ; infini, plus rien à faire |

| Elle reçoit, pour chaque ligne | |
|---|---|
| `state`, `label` | À venir, en cours, faite ; la clé du texte. Avec plusieurs écrans ou un ordinateur prêté, l'app écrit le sien à la première ligne ([link-ui.md](link-ui.md), « Connexion ») |
| `note`, `note_alpha` | La phrase du dessous, 8 s après le début de l'étape, et son fondu. **Garder sa place** quand elle est invisible : « Annuler » ne bouge jamais |
| `now`, `done` | La couleur du texte, entre `stepMark.todo…`, celle du texte ordinaire et `stepMark.done…` |
| `plaster_…`, `crystal_…`, `line`, `light`, `from`, `to` | La marque |

- **Un objet par connexion.** Après `picture()` ou `stop()`, il ne sert plus : « Réessayer » après une erreur, ou une nouvelle connexion, en demande un neuf. La reprise que le cœur fait seul (Station qui redémarre) garde le même.
- **La file.** Une étape franchie d'un coup se voit 180 ms, puis la suivante. Le redémarrage de la Station prend la place de l'étape en cours, sans décompte ni « Plus long que d'habitude » ; à l'annonce suivante, l'affichage va où le cœur le dit, donc à la première étape.
- **La marque**, sur la grille de 48 du symbole, vue élargie de 2 : les deux moitiés, remplies (opacité `…_fill`) puis cernées de 3,4, chacune entre la couleur du texte et l'accent (`…_accent`) ; la coupe à l'accent, 4,5, opacité `line` ; le morceau de coupe de `from` à `to`, 9,5, bouts ronds, couleur `beam`, opacité `light`, avec deux halos de couleur `sheath` (2 et 6 points). Mesures : `stepMark` dans `jetons.json`. Deux dimensions suffisent, sans le moteur du bloc.
- **Le grand bloc** : `step(n, sur)`, quand `current` ou `restarting` change. Un tiers du trait par étape **franchie** (260 ms, 200 ms à la première, courbe `out`) et la lueur dans la coupe. `open()` finit le trait et éteint la lueur en 120 ms, où qu'on en soit ; `close()` l'éteint aussi.
- **Une seule horloge** : la lumière des marques et la lueur du bloc dépendent de l'heure seule (`steps::light`). Donner la même heure aux deux.
- **Mouvement réduit** : ni lumière, ni lueur, ni fondu ; la marque en cours est à moitié pleine, et rien ne se redessine entre deux étapes. **Vue cachée** : rien ne se dessine.
- **Lecteur d'écran** : une annonce quand l'étape change (`titles.cx.dit`) ; pour le redémarrage, son texte seul.

| Où | Calcul et horloge | Marque |
|---|---|---|
| Mac, iPhone, iPad, Apple TV | `CrystalSteps`, `CrystalStepsReader` (`apps/apple/Block`) | `KNStepMark` (`apps/apple/Block`, avec les couleurs d'`apps/apple/Cristal`) |
| Android | `CrystalSteps`, `watch()` | `StepMark` |
| Pages, app Windows | `Steps`, `run` (`produits/web/etapes.js`) | `stepMark`, `paintMark` |
| Linux, Raspberry Pi, LG | `kybernow_rules::steps::Steps` ; rappeler `tick` selon `next` | à tracer avec `MARK_TOP_LEFT`, `MARK_BOTTOM_RIGHT` et `STEP_MARK_…` de `rust/tokens.rs` |

```swift
let steps = CrystalSteps(.computer, block: block)      // le trait du grand bloc suit tout seul
steps.at(.connecting)
CrystalStepsReader(steps) { m in ForEach(m.rows) { … } }
steps.picture(); block.open()                          // la première image est là
steps.stop(); block.close()                            // ou : annulée, en échec
```

La lueur est dessinée par le programme commun (`attente` de `commun.glsl`), par-dessus le bloc fermé : `N[8]`, sa place le long de la coupe de 0 à 1, puis son opacité. Le niveau fixe n'en a pas.

## Accessibilité

Le bloc est décoratif : l'état de l'ordinateur est toujours écrit à côté. En mouvement réduit, voir [mouvement.md](mouvement.md), « Mouvement réduit ».

## Comparer

| Outil | Ce qu'il fait |
|---|---|
| `brand/v3/tools/releve-plongee.mjs [dossier]` | Refait les treize références du bloc vivant ; avec un dossier, les mêmes en PNG, sans perte |
| `tools/bloc/web/releve-images.mjs <dossier>` | Les vingt-neuf du bloc en images et de la stèle, lueur comprise, prises à la maquette (gardées dans `tools/bloc/references`) |
| `tools/bloc/web/rendus.mjs`, `tools/bloc/gl.sh`, `tools/bloc/apple/cas.swift` | Rendent les mêmes cas avec WebGL, OpenGL et Metal |
| `tools/bloc/web/marques.mjs <dossier>` ; `EssaiMac --marques <image.png>` | Les marques d'étape de la maquette, des pages et du Mac, aux mêmes instants |
| `tools/bloc/compare.py <références> <rendus>` | L'écart moyen et la pire zone de 32 pixels |
| `tools/bloc/web/demarrage.mjs <dossier>` | La première image de l'app contre celle du système |

**Seuils.** Contre des références sans perte : **2 niveaux** sur 255 en moyenne, 10 dans la pire zone de 32 × 32, et 26 le long de la coupe (64 pixels). La moyenne laisse passer le grain (0,3 à 0,4) et le lissage propre à chaque carte ; la pire zone attrape une forme décalée d'un pixel, que la moyenne cacherait ; la coupe, un filet d'un pixel qui échappe aux deux. Contre les références du dépôt, en WebP : **3,5** et 34, car leur compression coûte à elle seule de 0,7 à 2,7 niveaux. La CI (`identite.yml`, « Bloc et plongée ») fait cette comparaison pour OpenGL ES et WebGL à chaque changement, avec le processeur seul.

## Pièges

- Le grain utilise `fract(sin(…) × 43758,5453)` : en précision moyenne, il dessine des motifs. Exiger `highp`, ou le remplacer.
- `textureLod` dans le programme de pixels demande OpenGL ES 3.0. Avec ES 2.0, passer au niveau 2.
- **`mod` d'un nombre négatif** : le repli en miroir de l'image, `abs(mod(u + 1, 2) − 1)`, lit des valeurs négatives. `mod` de GLSL garde le signe du diviseur ; `fmod` de Metal et de HLSL, celui du dividende. Écrire `x − y × floor(x / y)`.
- **`smoothstep` à bornes inversées** (`smoothstep(0,98 ; 0,42 ; x)`), employé partout : sans résultat défini en GLSL, Metal et HLSL, même s'il marche sur la plupart des cartes. Écrire la formule : `t = borne((x − a) / (b − a))`, puis `t² (3 − 2t)`.
- **`texture` après un `continue`** : dans la boucle des deux moitiés, le niveau automatique de `texture(cx, u)` n'est pas défini, car les pixels voisins peuvent avoir quitté la boucle. Cette lecture ne sert pas (canal B) : la supprimer. Toutes les autres donnent leur niveau (`textureLod`, `texelFetch`) : `sample(…, level(l))` en Metal, `SampleLevel` et `Load` en HLSL.
- Metal et Direct3D ont le y des textures vers le bas, comme le repère du programme : le retournement du programme de sommets est propre à OpenGL.
- La réfraction a été calculée pour un cristal en bas à droite : le bloc de l'accueil est toujours celui de Link, jamais celui de la Station.
- **SDL laisse ses réglages d'envoi** : après `SDL_UpdateTexture`, `GL_UNPACK_ROW_LENGTH` garde la largeur de sa texture, et un envoi à soi lit au-delà de sa mémoire. Le moteur les remet à zéro et les rend.

## Mode d'emploi

Un seul calcul, un seul programme de dessin, trois façons de le montrer :

| Quoi | Où |
|---|---|
| L'état : gestes, durées, courbes, place de l'image, repli | `apps/core/rules/src/block` (Rust) ; la même machine pour les pages, `brand/v3/source/web/plongee.mjs` ; `scenarios.txt` éprouve les deux |
| Le programme : bloc vivant, bloc en images et stèle | `brand/v3/source/plongee/{commun,bloc,images}.glsl`, assemblé par `generer.mjs` pour WebGL 2, OpenGL ES 3 et 2, et Metal |
| WebGL 2 : Admin, client web, app Windows (son accueil est une page), installateurs, site | `brand/v3/produits/web/plongee.js` |
| Metal : Mac, iPhone, iPad, Apple TV | `apps/apple/Block` |
| OpenGL ES : Linux, Raspberry Pi, LG, Android | `apps/block` (Rust, sans dépendance) |

Direct3D n'a pas de moteur : l'accueil de Windows est une page.

**Partout pareil.** On dit ce qui arrive, le moteur fait le reste ; un appel repart toujours de là où en est le bloc.

| Appel | Quand |
|---|---|
| `picture` | La dernière image de l'ordinateur, ou aucune |
| `look`, `dark`, `alive` | Forme et teinte, thème, en ligne ou éteint |
| `life(part, ms)` | À demi éteint, pour les pages d'attente et d'échec : 0 éteint, 1 en ligne, même courbe que `alive` |
| `stage` | **À donner avant d'ouvrir** : la zone où la session montre la vidéo, qui y tient entière. L'image finit exactement là, bandes noires comprises |
| `step(n, sur)` | L'étape `n` d'une connexion est en cours : « [Les étapes](#les-étapes) » |
| `beam(part, ms)` | Le trait seul, à vitesse égale, sans lueur |
| `open` | Entrer. Attend trait allumé s'il n'y a pas encore d'image, ni de vidéo |
| `videoReady` | La première image de la vidéo est affichée, **sous** la surface. Avant, pendant ou après l'ouverture : c'est retenu jusqu'à `close`, et la surface s'efface quand on est entré |
| `close(place)` | Fin de session ou annulation. Donner d'abord la nouvelle dernière image : elle remplace l'autre sans fondu |
| `startup(sorte, de, à)` | Avant la première image de l'app, `de` étant la place du bloc sur l'image du système |
| `part`, `fixed` | Installateurs |
| `ajar(part, ms)` | Pages, bloc `fixed` : il s'entrouvre sur la dernière image sans quitter sa place (fin du test du profil Auto) |
| `lean`, `pointer` | Télécommande ou doigt, souris |

Phases : repos, trait, attente, ouverture, **dedans** (on tient la dernière image), passage à la vidéo, **parti** (la surface est rendue), fermeture, trait qui s'éteint. « Dedans » est toujours annoncée quand il y a une image, même si la vidéo est déjà là. L'accueil se cache à l'ouverture et revient à la fermeture. Rien ne se dessine tant que rien ne bouge.

**Quatre règles pour les lots d'apps**

1. **Tant que la connexion n'est pas établie, l'état écrit et « Annuler » restent visibles, même si l'on est déjà entré dans la dernière image.** La plongée montre une image d'avant : la personne doit savoir où en est la vraie connexion, et pouvoir en sortir.
2. Une connexion n'attend jamais le dessin. Quoi qu'il arrive (pas de carte, image illisible, vue cachée), les phases avancent ; ne pas ajouter d'attente par-dessus.
3. Les appels prennent effet dans l'ordre, même derrière une image longue à lire : donner la nouvelle dernière image, puis `close`.
4. Listes, cartes, vignettes : l'image fixe (`CrystalBlockImage`, `thumbnail`), jamais une vue. Un bloc créé à 96 points ou moins, ou à zéro avant la mise en page, ne crée d'ailleurs aucune surface ; il devient vivant dès qu'on lui donne une vraie taille. Les autres blocs d'une app partagent un seul moteur et ses textures.

### Mac, iPhone, iPad, Apple TV

```swift
let block = CrystalBlock(place: .init(x: 232, y: 250, side: 318), tint: .spectre, dark: true)
ZStack { video; CrystalBlockSurface(block, pointer: true); home }
block.setPicture(lastImage); block.setStage(videoArea); block.open()
```

À faire dans `project.yml` : `apps/apple/Block`, `apps/apple/Cristal`, `brand/v3/produits/swift/BlockProgram.swift` et `KyberNowTokens.swift`, les WebP de `plongee/textures/960`, `plongee/images` et `stele` en ressources, `SWIFT_INCLUDE_PATHS` vers `apps/block/include`. À faire dans `apps/apple` : dépendre de `kybernow-block` avec `capi` et le reprendre (`pub use kybernow_block::capi::*`), pour que ses fonctions soient dans `libkybernow`. Listes et cartes : `CrystalBlockImage`. iPhone à 120 Hz : `CADisableMinimumFrameDurationOnPhone`. Le programme se compile au premier lancement (0,2 à 0,5 s, hors du fil de l'interface), puis le système le garde. `CrystalBlock` s'emploie depuis n'importe quel fil. À « parti », la surface Metal quitte la fenêtre.

### Pages et app Windows

```js
import { BlockView } from "…/brand/v3/produits/web/plongee.js";
const vue = new BlockView(element, { place: { x: 232, y: 250, side: 318 }, dark: true, url: (nom) => adresses[nom] }).follow(document.body);
vue.picture(image); vue.block.setStage(zone); vue.block.open();
```

`url` reçoit « textures/g-cle », « images/g-nuit », « stele/d-rubis-nuit » : à relier aux fichiers par l'outil de construction. `element` doit être positionné ; le canvas en est le premier enfant, la vidéo va donc **avant** `element`. Sans WebGL 2, le repli fixe se met en place seul. `vue.onphase` suit les phases. `pictures: true` dès la création : le bloc en images, dont les textures du bloc vivant ne se lisent jamais. Client web : pendant l'ouverture, la page est percée de la bande que découvrent les moitiés (`server/web/src/link/hole.ts`), et la vidéo s'y voit déjà. Windows : la session est une autre fenêtre ; la montrer à la phase « dedans », avec sa première image, au même endroit.

### Linux, Raspberry Pi, LG

```rust
let e = unsafe { Engine::new(|n| SDL_GL_GetProcAddress(n.as_ptr())) }?;  // après SDL_CreateRenderer ; un seul par contexte
let mut vue = View::new(&e);                                              // une par bloc
for nom in e.missing_for(&block, true) { e.load(&nom, l, h, &octets)? }   // avant la première image
vue.warm(&block, true);                                                   // idem : le premier dessin, hors écran
vue.judge(&mut block);
let f = block.tick(maintenant_ms);
if f.capture { vue.capture() }                                            // avant vue.set_picture(…)
SDL_RenderFlush(r); vue.draw(&f, Look::of(&block, true), [0, 0, largeur, hauteur]);  // puis l'interface, par SDL
```

Ces appels sont `unsafe` : le contexte doit être courant. `e.live()` faux (OpenGL ES 2) : `block.set_pictures(true)`. `Engine::new` ou `load` en erreur : `block.set_still(true)`, continuer d'appeler `tick`, et poser par SDL les deux moitiés puis l'image à l'opacité `f.still_picture()`. `f.moving` faux : la boucle se rendort. En phase « parti », `vue.rest()`. Les octets des PNG vont tels quels, alpha non prémultiplié : ne pas passer par `Pixmap` de tiny-skia. Exemple complet : `apps/block/examples/essai.rs`.

### Android

```kotlin
val bloc = CrystalBlockView(context, BlockPlace(195.0, 200.0, 196.0))   // ou CrystalBlock { … } dans Compose
bloc.setPicture(image); bloc.setStage(0.0, 0.0, largeur, hauteur); bloc.open()
```

À faire dans `apps/android/jni` : dépendre de `kybernow-block` avec `android` et le citer (`pub use kybernow_block::android;`). Dans l'app : les WebP réunis dans `assets/bloc` (`large = false` et ceux de 480 sur un téléviseur), et `CrystalBlockView.trim()` depuis `onTrimMemory`. La session est une autre activité : l'ouvrir sans animation à la phase « dedans », avec la même image derrière sa vidéo. Appeler `release()` quand la vue ne sert plus.

### Écrans d'essai

Hors des apps livrées, sans Kyber ni `Vendor` ; `--mesure` écrit la cadence et le repos.

| Plateforme | Commande |
|---|---|
| Mac, iPhone, Apple TV | `tools/bloc/apple/essai.sh mac\|ios\|tvos` ; `joue.sh` avec `--mesure`, `--essais` ou `--latence` sur Mac |
| Page | servir le dépôt, ouvrir `/tools/bloc/web/` ; `mesure.mjs` pour les chiffres, `essais.mjs` pour les garanties |
| Linux, Raspberry Pi | `tools/bloc/prepare.py`, puis `tools/bloc/construit.sh <dossier>` et `essai` |
| Android | `tools/bloc/android/essai.sh` ; `am start` avec `--ez mesure true`, `--es panne images\|moteur\|contexte` `--ez petit true` ou `--ez etapes true` |

### Mesuré le 28/12/2026

| Où | Ouverture | Au repos, dedans et pendant la session |
|---|---|---|
| Mac M4 Max, 120 puis 160 images/s | 125 et 160 images/s, 99 % des écarts sous 9,2 et 12,5 ms ; un rendu 0,3 ms ; interface figée 400 ms : rien ne se voit | 0 image, 0 % de processeur |
| Simulateurs iPhone et Apple TV | 60 images/s ; quelques à-coups au premier geste | 0 image |
| Chrome sans fenêtre | 60 images/s, écart au plus 17,4 ms | 0 image |
| Émulateur Pixel | 60 images/s, écart au plus 24 ms ; démarrage, 27 à 43 ms | 0 image |
| VM Linux | marche ; cadence sans valeur (carte virtuelle) | 0 image |
| Processeur seul (Mesa), 960 × 600 | 7,6 ms par rendu | |

**Latence de la vidéo sous le bloc.** Mesurée sur ce Mac par `joue.sh --latence` : une surface Metal réglée comme celle de la session, et le temps entre l'envoi de chaque image et son arrivée à l'écran, donné par le système. Bloc à l'accueil depuis trois secondes, connexion, fondu, départ ; témoin, une couche de couleur avec le même fondu. Médianes en millisecondes :

| | Plein écran, bloc | Plein écran, témoin | Fenêtre, bloc | Fenêtre, témoin |
|---|---|---|---|---|
| Pendant le fondu | 5 à 8 | 10 à 36 | 41 | 38 |
| Première seconde après le départ | 7,1 à 7,4 | 6,9 à 7,2 | 32 | 26 |
| Ensuite | 6,8 à 7,0 | 6,6 à 7,5 | 20 | 21 |

**Sur Mac, une seule couche Metal présente à la fois** (depuis le 29/12/2026, après le blocage d'un écran à 160 Hz). Tant que le bloc couvre la fenêtre, la vidéo se décode sans se présenter. Au passage à la vidéo, la surface du bloc part, sa dernière image devient une couche ordinaire à la même place, et c'est elle qui s'efface en 420 ms. La synchronisation des couches ne change plus en cours de route. Les mesures du tableau datent d'avant : à refaire.

En session, le bloc n'ajoute rien. Une réserve : le tout premier dessin d'un bloc neuf fait manquer une échéance au système, et la vidéo prend alors 40 ms au lieu de 8 pendant une à deux secondes. **Ne jamais créer un bloc juste avant ou pendant une session** : le créer avec l'app. Pas mesuré : la vraie session de bout en bout, l'iPhone et l'Apple TV.

**Un bloc créé au clic, à côté de celui de l'accueil** (l'app Mac). Les programmes et les images sont alors déjà chargés. Même outil, `--avant=<secondes>` avant l'image, en fenêtre, sur un Mac très chargé (charge 47) : seule la comparaison avec le témoin vaut. Moyenne de la première seconde après le départ :

| Créé | Bloc | Témoin |
|---|---|---|
| 3 s avant l'image | 21 ms | 26 ms |
| 1 s avant | 26 ms | 26 ms |
| 0,4 s avant | 27 ms | 23 ms |

Une seconde suffit, et une connexion en prend davantage : l'app Mac ne garde donc pas de second bloc prêt. À refaire en plein écran sur un Mac au repos.

Pas mesurable ici : Apple TV, iPhone, Raspberry Pi, téléviseurs LG, cartes graphiques de PC. Le passage automatique aux images les protège, mais son seuil reste à confirmer sur les plus lents.
