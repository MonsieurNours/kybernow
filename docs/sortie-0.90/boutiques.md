# Boutiques : la 0.90, prête à déposer

Rien n'est envoyé. Les textes sont dans la fiche de chaque boutique, en français et en anglais ; cette page dit ce qui a changé et quelles captures refaire. Seul l'auteur dépose et envoie en examen.

| Boutique | Textes de la 0.90 | Ce qui a changé |
|---|---|---|
| App Store (iPhone, iPad, Apple TV) | [app-store-fiche.md](../app-store-fiche.md) | Description : jeux et apps à l'accueil, clavier automatique. Nouveautés de la 0.90, à n'utiliser que si une version est déjà en ligne |
| Google Play (Android, Android TV) | [play-store-fiche.md](../play-store-fiche.md) | Description : jeux et apps à l'accueil, clavier automatique. Nouveautés de la 0.90 (500 caractères au plus) |
| Homebrew Channel (LG) | [fr.leslignesclaires.kybernow.yml](../../apps/webos/webosbrew/fr.leslignesclaires.kybernow.yml) | « Games and apps on the home screen » ajouté. Les cinq captures sont à refaire : `tv.accueil`, `session.tele.ouvert`, `tvset.image`, `manettes.auto`, `session.tele.raccourcis` |
| LG Content Store | [lg-content-store.md](../lg-content-store.md) | Description : jeux et apps à l'accueil. Mêmes captures que Homebrew Channel. La fiche est en examen chez LG : à changer avec la version suivante |
| Flathub | aucune | Pas prévu pour la 0.90 : une idée de la [feuille de route](../../ROADMAP.md). Le Flatpak reste joint à chaque version sur GitHub |

## Un écran de plus : une ligne à ajouter après un essai

Il n'a jamais été essayé sur un vrai appareil Android, une vraie Apple TV ni un vrai téléviseur LG : aucune fiche n'en parle. Après un essai réussi, ajouter :

| Fiche | Français | English |
|---|---|---|
| App Store, nouveautés | • Votre appareil devient un écran de plus de votre ordinateur. | • Your device becomes one more display for your computer. |
| Google Play, nouveautés | • Un écran de plus pour votre ordinateur. | • One more display for your computer. |
| LG Content Store | Votre téléviseur peut aussi servir d'écran de plus à votre ordinateur : faites-y glisser une fenêtre. | Your TV can also be one more display for your computer: drag a window onto it. |
| Homebrew Channel | | `* **One more display.** Use the TV as an extra display for your computer, and drag a window onto it.` |

Google Play coupe les nouveautés à 500 caractères : recompter. Les autres lots (recherche sur Mac, ajout sans être devant l'ordinateur, consoles agrandies sous Linux, session sur Android, DualSense) ne changent aucune fiche.

## Captures à refaire

Toutes montrent l'ancienne interface, sauf celles où l'on ne voit que l'image de l'ordinateur. La colonne « Page de vitrine » donne l'écran du catalogue ([tests/maquettes](../../tests/maquettes/README.md)) ; il se photographie depuis `tests/maquettes` :

```bash
node banc.mjs capture iphone phone.accueil --seul --langue=fr --theme=sombre
```

**La vitrine montre aussi ce qui n'est pas livré** (`Available.everything`) : connexion directe, écran en plus, envoi à un autre appareil. Pour une boutique, prendre le même écran avec ces fonctions éteintes, ou par le mode de démonstration (`-demo YES`). Relire chaque image avant de la garder.

Le reste des règles ne change pas : un vrai bureau Windows et un jeu libre dans l'image, aucune console, rien sur le prêt ni sur le partage, aucun nom ni adresse réels.

### App Store, iPhone (`iphone`)

| # | Légende | Page de vitrine | À refaire |
|---|---|---|---|
| 1 | Votre ordinateur dans votre poche. | `session.telephone.image` | oui : la poignée au bord droit |
| 2 | Ajoutez votre ordinateur avec un code à six chiffres. | `ajouter.tel.a2` | oui |
| 3 | Jouez avec la manette à l'écran ou la vôtre. | session de jeu, manette à l'écran, en mode démonstration | oui : la manette est redessinée |
| 4 | Pilotez votre bureau au doigt, comme un pavé tactile. | `session.telephone.ouvert.travail` | oui : un tiroir à la place de la barre |
| 5 | Une image à la taille de votre écran, jusqu'à 120 Hz. | `phone.accueil` | oui ; légende à remplacer, voir plus bas |
| 6 | Retrouvez votre ordinateur aussi hors de chez vous. | `session.telephone.etat.relais.ouvert` | oui |

Légende proposée pour la 5 : « Vos jeux et vos apps dès l'accueil. » / “Your games and apps on the home screen.”

### App Store, iPad (`ipad`)

| # | Légende | Page de vitrine | À refaire |
|---|---|---|---|
| 1 | Votre ordinateur sur l'iPad, en plein écran. | `session.tablette.image` | oui : la poignée |
| 2 | Le clavier et le trackpad marchent comme sur un ordinateur. | la même, un document ouvert | oui |
| 3 | Dessinez à l'Apple Pencil, avec la pression et l'inclinaison. | la même, une app de dessin | oui |
| 4 | Un texte net pour travailler sur vos documents. | la même, des notes | oui |
| 5 | Jouez à la manette, Xbox ou DualSense. | la même, un jeu | oui |
| 6 | Un profil pour jouer, un autre pour travailler. | `computer.image.bureau` | oui |

Les écrans de l'iPad qui viennent du Mac (accueil, réglages) ne sont pas dans la liste de l'app `ipad` du banc : passer par le mode de démonstration.

### App Store, Apple TV (`appletv`)

| # | Légende | Page de vitrine | À refaire |
|---|---|---|---|
| 1 | Les jeux de votre ordinateur sur la télé du salon. | `tv.accueil.titres` | oui |
| 2 | L'image en 4K et en HDR, le son en 5.1 ou 7.1. | `session.tele.pan.stats` | oui |
| 3 | Jusqu'à quatre manettes, pour jouer à plusieurs. | `manettes.quatre` | oui |
| 4 | Ajoutez votre ordinateur sans rien taper. | `ajouter.tele.a2` | oui |
| 5 | Réglez l'image et le son de chaque ordinateur. | `tvset.image` | oui |
| 6 | La télécommande sert aussi de souris. | `session.tele.image` | non, si seule l'image de l'ordinateur se voit |

### Google Play

| Appareil | # | Légende | Page de vitrine | À refaire |
|---|---|---|---|---|
| Téléphone (`android`) | 1 | Votre ordinateur dans votre poche. | `session.telephone.image` | oui |
| | 2 | Jouez avec la manette à l'écran ou la vôtre. | session de jeu, manette à l'écran | oui |
| | 3 | Pilotez votre bureau au doigt, comme un pavé tactile. | `session.telephone.ouvert.travail` | oui |
| | 4 | Une image à la taille de votre écran, jusqu'à 120 Hz. | `phone.accueil` | oui |
| | 5 | Retrouvez votre ordinateur aussi hors de chez vous. | `session.telephone.etat.relais.ouvert` | oui |
| | 6 | Un profil pour jouer, un autre pour travailler. | `phoneset.image.bureau` | oui |
| Tablettes 7 et 10 pouces (`android-tablette`) | 1 à 5 | Session : bureau, document, dessin, notes, jeu | `session.tablette.image` | oui |
| | 6 | Un profil pour jouer, un autre pour travailler. | réglages, en mode démonstration | oui |
| | 7 | Tous vos ordinateurs sur le même écran. | accueil, en mode démonstration | oui |
| Android TV (`androidtv`) | 1 | Les jeux de votre ordinateur sur la télé du salon. | `tv.accueil` | oui |
| | 2 | Tout se règle depuis le canapé, à la télécommande. | `session.tele.ouvert` | oui |
| | 3 | Jusqu'à quatre manettes, pour jouer à plusieurs. | `manettes.quatre` | oui |
| | 4 | Réglez l'image et le son de chaque ordinateur. | `tvset.image` | oui |
| | 5 | La télécommande sert aussi de souris. | `session.tele.image` | non |

À refaire aussi : l'icône 512 × 512, l'image de présentation et la bannière de télé (`graphics.py` dessine encore l'ancien symbole ; les nouveaux sont dans `brand/v3/produits`).

### Ce qui bloque la prise des captures

- `scripts/app-store-captures` et `scripts/play-store-captures` visent les anciens écrans (`-screen`, `PlayShots.kt`) et l'ancien fond de marque (`gabarit.html`) : à adapter d'abord.
- L'iPhone, l'iPad et Android se photographient au simulateur ou sans appareil. Aucun appareil de l'auteur n'est nécessaire.
