# Captures de la fiche App Store

[English](README.en.md) · Français

Les captures de KyberNow Link pour l'App Store (iPhone 6,9", iPad 13", Apple TV), en français et en anglais, rangées dans `brand/app-store/<langue>/<appareil>/`. Ce sont de vraies captures de l'app en mode démonstration, dans le simulateur, avec un vrai bureau Windows à la place de la mire de la session, puis posées sur un fond aux couleurs de la marque sous leur légende.

## En une commande

```sh
scripts/app-store-captures/build-apps.sh          # l'app, compilée depuis une copie des sources
scripts/app-store-captures/capture-windows.sh     # le bureau Windows (VM « Windows 11 »)
scripts/app-store-captures/shoot-all.sh           # les captures brutes de l'app
scripts/app-store-captures/compose.py             # la mise en scène, aux tailles d'Apple
```

Chaque étape reprend la sortie de la précédente ; on peut n'en refaire qu'une (par exemple `compose.py` après un changement de légende). Git garde les images finales et les captures Windows (`brand/app-store/source/windows/`, faites dans la VM) ; les captures brutes de l'app (`source/app/`) et la copie des sources (`.work/`) se refont.

## Les étapes

**`build-apps.sh`** compile l'app iPhone/iPad et l'app Apple TV (Debug, simulateur) depuis une copie de `apps/ios`, `apps/tvos` et `apps/macos` dans `brand/app-store/.work/` (ignoré par git). Le dépôt n'est pas touché. La copie reçoit quatre réglages de démonstration, lus dans l'environnement :

| Variable | Effet |
|---|---|
| `KN_DEMO_FRAME` | Image PNG montrée par la session de démonstration à la place de la mire (`app/DemoFrame.swift`), par le vrai rendu Metal |
| `KN_DEMO_HZ` | Fréquence de l'écran (120 pour un écran ProMotion ; le simulateur plafonne à 60 Hz) |
| `KN_DEMO_PICTURES` | Dossier des images des ordinateurs de l'accueil, `<nom de l'ordinateur>.jpg` (la « dernière image » d'une session) |
| `KN_DEMO_HEVC` | Décodage HEVC 8 et 10 bits, comme sur les vrais appareils (le simulateur n'en a pas) |

Prérequis : `Vendor/` à jour dans `apps/ios` et `apps/tvos` (`apps/apple/scripts/build-apple-mobile.sh ios|tvos`) ; vérifier `pgrep KyberNow` avant de le refaire.

**`capture-windows.sh`** met en scène la VM Parallels « Windows 11 » (session ouverte) par `windows/vm.sh`, qui y exécute les scripts PowerShell de `windows/` (seul `~/Downloads` est partagé avec la VM : ils y sont copiés dans `kybernow-captures/`) :

- `prepare.ps1` : thème sombre, fond d'écran Windows par défaut, aucune icône sur le bureau, notifications coupées, un album d'images dans `Public\Images` (le chemin affiché ne montre pas le nom du compte) ;
- `notepad-setup.ps1` : le Bloc-notes sans vérification de l'orthographe, sans reprise des onglets, en Segoe UI ;
- `display.ps1` : la définition de l'écran (2560 × 1440 pour l'iPhone, 3840 × 2160 pour l'iPad et l'Apple TV) ;
- `scene.ps1` : une scène (`bureau`, `document`, `dessin`, `notes`, `jeu`) ; le dessin (`assets/dessin.png`, fait par `make-drawing.py`) et les notes (`assets/notes-fr.md`, `notes-en.md`) sont à nous ;
- le jeu est SuperTuxKart 1.5 (libre), en démonstration (karts pilotés par l'ordinateur), graphismes au plus haut, sans Internet.

Chaque capture est découpée aux proportions de l'appareil, au-dessus du filigrane « Activer Windows » de la VM non activée (donc sans la barre des tâches). Le jeu, en plein écran, n'a pas de filigrane : six instants par appareil (`<appareil>-jeu-<n>.png`), à choisir dans `shoot-all.sh` (`KN_JEU_IPHONE`, `KN_JEU_IPAD`, `KN_JEU_TV`). Sortie : `brand/app-store/source/windows/`.

**`shoot-all.sh`** lance l'app dans les simulateurs démarrés (iPhone 18 Pro Max en portrait, iPad Pro 13 pouces en paysage, Apple TV 4K) avec les arguments de démonstration (`-demo YES -skipLaunch YES`, `-screen …`), la langue (`-AppleLanguages`), la barre d'état d'Apple (9:41, batterie pleine) et l'image Windows de chaque écran. La session de l'iPhone passe seule en paysage. Sortie : `brand/app-store/source/app/<langue>/<appareil>/<n>.png`.

**`compose.py`** pose chaque capture sur le fond de la marque (`gabarit.html`, rendu par Chrome sans interface), sous sa légende lue dans `docs/app-store-fiche.md` (section « Légendes des captures »), et vérifie la taille exacte. PNG sans alpha.

| Appareil | Taille | Orientation |
|---|---|---|
| iPhone 6,9" | 1320 × 2868 ou 2868 × 1320 | portrait (accueil, ajout) ou paysage (sessions) |
| iPad 13" | 2752 × 2064 | paysage |
| Apple TV | 3840 × 2160 | paysage |

## Règles

D'après [docs/app-store.md](../../docs/app-store.md) : de vraies captures, un bureau Windows propre (rien de personnel, aucun jeu protégé en vedette), rien de Sony, ni Android ni les autres plateformes. Rien sur le prêt ni sur KyberNow Share à l'écran (choix de l'auteur), sauf les boutons « Prêter l'ordinateur… » et « Partager » de la barre et du menu de session, toujours présents dans l'app, laissés tels quels. Windows est en français dans la VM : les captures anglaises montrent un Windows en français, avec des documents en anglais. Le Top Shelf de l'Apple TV ne se remplit pas en démonstration : l'écran 5 de l'Apple TV montre les réglages de l'ordinateur.
