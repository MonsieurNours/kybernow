# Le bloc et la plongée : ressources et contrat de rendu

[English](plongee.en.md) · Français

Le bloc représente un ordinateur : une moitié en plâtre, une moitié en cristal, un trait de lumière dans la coupe. La dernière image de l'ordinateur vit derrière lui et dans le cristal, qui la réfracte. À la connexion, le trait s'allume, les moitiés s'écartent, l'image devient nette et on entre dedans, sans coupure. Ce document suffit pour écrire une version Metal, Direct3D, WebGL ou OpenGL ES sans relire les maquettes. Les durées et les courbes sont dans [mouvement.md](mouvement.md).

## Fichiers

Tout est dans `brand/v3` ; `python3 brand/v3/tools/plongee.py` refait les textures et les images depuis les rendus de la maquette.

| Dossier | Contenu | WebP | PNG |
|---|---|---|---|
| `source/plongee/plongee.frag`, `.vert` | Le programme de référence (GLSL ES 3.00), mot pour mot celui de la maquette | | |
| `produits/plongee/textures/960` | Les six textures, 960 × 960 | 173 Ko | 835 Ko |
| `produits/plongee/textures/480` | Les mêmes, 480 × 480 | 64 Ko | 310 Ko |
| `produits/plongee/images` | Le bloc en images : repli, listes, page d'identité | 702 Ko | |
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
| Android TV, téléviseurs LG | 480 | WebP ; PNG sur LG (l'app ne lit que le PNG) | 6,5 Mo |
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
| `ptr` | vec2 | Inclinaison, −1 à 1 par axe, multipliée par `1 − ouv` ; 0 en mouvement réduit et au toucher |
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
- Densité : au plus 1,5 pixel par point, et 1920 pixels de large.
- Pointeur : l'inclinaison rejoint sa cible de 12 % par image à 60 Hz ; à recalculer selon le temps écoulé à une autre cadence. Amplitude : 9° dans Link, soit `ptr = 1` au bout.
- Changer d'image : garder l'ancien rendu et le fondre en 420 ms. Changer de teinte : la couleur rejoint la nouvelle de 12 % par image à 60 Hz.
- La surface est libérée dès que la session couvre l'écran, une fois la plongée finie.

## L'image de l'ordinateur

- La dernière image de la session, gardée sur l'appareil, réduite à 1920 pixels de large au plus, en SDR (une image HDR est ramenée en SDR avant).
- Sans image (premier lancement, réglage « Garder la dernière image » coupé) : `fond = 0`.
- Pendant la connexion, elle peut être remplacée par la première image reçue dès que `ouv` > 0.

## Repli sans carte graphique

Trois niveaux ; l'app choisit au lancement et peut descendre d'un niveau si un rendu dépasse 16 ms trois fois de suite.

| Niveau | Quand | Quoi |
|---|---|---|
| 1. Vivant | OpenGL ES 3.0, WebGL 2, Direct3D 11 ou Metal | Ce qui précède |
| 2. En images | Pas de carte graphique utilisable, ou trop lente | Les images du bloc, composées en deux dimensions |
| 3. Fixe | Mouvement réduit, ou dessin par le processeur | L'image du bloc fermé, puis un fondu vers la session |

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
6. bloc fermé : le trait, du point (3,65 %, 96,77 %) du carré, long de 130,96 % du côté, à −45,26°, couleur `core` ; épaisseur `max(1,4 ; 0,0042 s)` au repos, puis `max(2 ; 0,0095 s)` sur la part `feu` de sa longueur ; bloc ouvert : un trait de 2,5 points sur chaque bord de la bande, opacité `0,95 × min(1 ; 1,6 (1 − f))`.

Ordinateur éteint : `d-eteint-<nuit|jour>`, le plâtre à 42 % de sa clarté en sombre et 80 % en clair, ni trait, ni sol.

**Petites tailles** (listes, cartes, jusqu'à 96 points) : `p-<teinte|eteint>-<nuit|jour>`, 288 × 286. **Produits en volume** : `m-gauche` (Station), `m-droite` (Link), `m-deux` (Share), `m-aucune` (Admin), 480 × 480.

## Accessibilité

Le bloc est décoratif : l'état de l'ordinateur est toujours écrit à côté. En mouvement réduit, voir [mouvement.md](mouvement.md), « Mouvement réduit ».

## Comparer

`produits/plongee/reference/reference.json` donne, pour chaque rendu de 960 × 600, les valeurs logiques et tous les uniformes, avec la même image d'entrée (`entree.webp`). Une nouvelle version rend les treize cas et compare. Écart accepté : 2 niveaux en moyenne sur 255 (compression des références et grain compris), et aucune zone décalée. `node brand/v3/tools/releve-plongee.mjs` refait les références.

## Pièges

- Le grain utilise `fract(sin(…) × 43758,5453)` : en précision moyenne, il dessine des motifs. Exiger `highp`, ou le remplacer.
- `textureLod` dans le programme de pixels demande OpenGL ES 3.0. Avec ES 2.0, passer au niveau 2.
- Metal et Direct3D ont le y des textures vers le bas, comme le repère du programme : le retournement du programme de sommets est propre à OpenGL.
- La réfraction a été calculée pour un cristal en bas à droite : le bloc de l'accueil est toujours celui de Link, jamais celui de la Station.
