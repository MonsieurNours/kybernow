# Visuels de la fiche Google Play

[English](README.en.md) · Français

Les visuels de KyberNow Link pour Google Play (téléphone, tablettes 7 et 10 pouces, Android TV), en français et en anglais, rangés dans `brand/play-store/<langue>/`. Les captures sont les vrais écrans de l'app Android (Compose), rendus sans appareil comme ses captures Roborazzi, avec un vrai bureau Windows à la place de la fausse image, puis posés sur le fond de la marque sous leur légende, comme pour l'App Store ([scripts/app-store-captures](../app-store-captures/README.md)).

## En une commande

```sh
scripts/play-store-captures/graphics.py   # icône, image de présentation, bannière Android TV
scripts/play-store-captures/shoot.sh      # les écrans de l'app (Robolectric + Roborazzi)
scripts/play-store-captures/compose.py    # la mise en scène, aux tailles de Google Play
```

## Les étapes

**`graphics.py`** dessine, avec le dessin de l'icône de l'app (`apps/android/scripts/app-icon.py`, repris d'`apps/tvos/scripts/app-icon.py`) :

| Fichier | Taille | Format |
|---|---|---|
| `icon-512.png` | 512 × 512 | PNG 32 bits (Google Play arrondit les coins) |
| `feature-graphic.png` | 1024 × 500 | PNG 24 bits : le logo et « Votre ordinateur sur tous vos appareils », loin des 20 % de texte |
| `tv-banner.png` | 1280 × 720 | PNG 24 bits : la bannière du lanceur (`@drawable/tv_banner`) en grand |

**`shoot.sh`** copie `apps/android` dans `brand/play-store/.work/` (ignoré par git ; le dépôt n'est pas touché), sans sa bibliothèque native (un fichier vide suffit à `preBuild`), ajoute à la classe `Screenshots` de la copie les écrans de `PlayShots.kt`, puis lance `./gradlew recordRoborazziDebug`. Les ordinateurs sont ceux de la fiche App Store (« Tour du bureau » en ligne, « Atelier » hors ligne) ; les images Windows viennent de `brand/app-store/source/windows/` (faites dans la VM par `scripts/app-store-captures/capture-windows.sh`), recadrées à la proportion de l'écran (en haut pour le dessin et les notes). Instants du jeu : `KN_JEU_PHONE`, `KN_JEU_TABLET` (image 4:3 de l'iPad), `KN_JEU_TV`. JDK : `JAVA_HOME`, sinon celui d'Android Studio. Sortie : `brand/play-store/source/app/<appareil>/<langue>/<n>.png` (ignoré par git).

| Appareil | Écran rendu | Toile |
|---|---|---|
| Téléphone | 411 × 914 dp (xxhdpi), en portrait ou en paysage | 1080 × 1920, ou 1920 × 1080 pour les sessions |
| Tablette 7 pouces | 960 × 600 dp (xhdpi) | 1920 × 1080 |
| Tablette 10 pouces | 1280 × 800 dp (xhdpi) | 2560 × 1440 |
| Android TV | 960 × 540 dp (xhdpi) | 1920 × 1080 |

**`compose.py`** pose chaque écran sur le fond de la marque (`gabarit.html`, dérivé de celui de l'App Store, rendu par Chrome sans interface), dans un cadre sombre sans marque d'appareil, sous sa légende lue dans [legendes.md](legendes.md), vérifie la taille exacte et enregistre en PNG 24 bits. Sortie : `brand/play-store/<langue>/<appareil>/<n>-<nom>.png`.

## Règles

Celles de l'App Store ([docs/app-store.md](../../docs/app-store.md)) et de Google Play : de vrais écrans, un bureau Windows propre, aucun jeu protégé en vedette (le jeu est SuperTuxKart, libre), rien sur le prêt ni sur KyberNow Share dans les légendes, aucun logo de Sony (DualSense en texte seulement), aucun appareil d'une marque tierce, ni « n° 1 » ni « meilleur », pas de transparence sauf l'icône. Comme sur l'App Store, les boutons « Partager », « Prêter l'ordinateur… » et « Rejoindre avec un code », toujours présents dans l'app, restent tels quels à l'écran ; le Windows des captures anglaises est en français, avec des documents en anglais.
