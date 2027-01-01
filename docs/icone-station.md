# L'icône de KyberNow Station

[English](icone-station.en.md) · Français

Près de l'horloge sous Windows et sous Linux, dans la barre des menus sur Mac. Depuis la 0.90, elle montre la même chose partout, calculée une seule fois. Maquettes : [SYSTEME.md](refonte-0.90/SYSTEME.md), scène « Près de l'horloge ».

## Ce qu'elle montre

| État | Signe | Quand |
|---|---|---|
| Arrêtée | un contour seul | Station arrêtée, absente, ou en train de démarrer, de s'arrêter, de se mettre à jour |
| Attention | point d'exclamation | une demande attend (accès, emprunt, invité), Admin ouvert à distance, autorisation du Mac absente, Admin muet, redémarrage en attente, relais injoignable alors qu'on s'en sert hors de chez soi |
| Enregistrement | rond plein | la session est enregistrée |
| Prêtée | personne | l'ordinateur est à un ami |
| Session | bande épaisse | un appareil est connecté, ou des invités regardent un écran partagé d'ici |
| Mise à jour | flèche | une version est prête, personne n'est connecté |
| Repos | l'autre moitié en contour | le reste du temps |

**Un écran en plus** ([ecran-en-plus.md](ecran-en-plus.md)) se lit dans le panneau tant qu'il est là : « iPad est un écran de cet ordinateur », et « Retirer ». Quand c'est l'appareil qui s'est proposé (`here` à `false` dans l'état d'Admin), un avis du système le dit aussi. « Ajouter un écran » donne les appareils prêts, un bouton par côté.

Un seul signe à la fois, dans cet ordre. Une couleur : noir ou blanc selon la barre.

## Gestes

| Système | Clic | Clic droit |
|---|---|---|
| Windows | panneau | menu de Windows |
| Mac | panneau | menu de macOS (aussi Ctrl + clic) |
| Plasma, GNOME avec AppIndicator | menu | menu |
| GNOME sans l'extension | pas d'icône : KyberNow Station, parmi les apps, ouvre sa fenêtre ; son clic droit donne Admin, partager, prêter | |

Sous Linux, le panneau est une petite fenêtre : sous Wayland, une app ne choisit pas sa place à l'écran. Sans WebView2, sous Windows, le menu fait tout et les confirmations passent par un message.

L'icône de KyberNow Link pour Windows se sert de la même page (`server/tray/panel`), avec ses propres vues (`apps/windows/src/panel.rs`) : une retouche ici se voit dans les deux.

Clavier : flèches pour se déplacer, gauche pour revenir, Échap pour revenir puis fermer.

## Où est le code

| Partie | Où |
|---|---|
| Ce qui s'affiche : état, textes, menu, avis, et ce que demande chaque bouton | `server/tray/view` (Rust, sans appel au système) ; en C pour le Mac (`src/ffi.rs`) |
| La page du panneau | `server/tray/panel` ; couleurs, pictos et mouvement pris dans `brand/v3` |
| Windows et Linux : relevé, actions, fenêtre, menu | `server/tray/src` (`model.rs`, `app.rs`, `panel.rs`, `os/`) |
| Mac | `server/macos/menubar` (`Model.swift`, `Panel.swift`, `main.swift`) |

**Ajouter une ligne ou un avis** : dans `view/src/pages.rs`, `menu.rs` ou `notices.rs`, avec son texte. Les trois systèmes l'ont aussitôt. Une demande nouvelle s'ajoute à `command.rs` : un appel à Admin n'a rien d'autre à écrire.

**Textes** : ceux des maquettes dans `apps/core/src/i18n/ecrans/system.*.json` ; les autres dans `view/i18n`.

## Légèreté

- La boucle dort tant que rien ne change ; un relevé toutes les 2 s (6 s sur Mac, panneau fermé). L'affichage n'est refait que si l'état a changé.
- La vue web n'existe qu'à partir du premier clic, et elle est rendue 2 min après la fermeture.
- Linux : un seul `systemctl` par relevé, au lieu de deux.

## Ce qu'elle demande à Admin

Routes `/api/local/…`, avec le jeton local et le certificat épinglé. Nouveau : `recording` dans `/api/local/state` (en cours, durée, dossier, dernière vidéo), le code d'une demande d'accès (sauf pendant un prêt), `POST /api/local/recording/stop`, et `POST /api/local/startup` (Linux : Admin tient ce réglage). Accepter un appareil se fait toujours dans Admin.

## Essayer

- Banc : `node tests/maquettes/banc.mjs essaie station-windows` (`station-mac`, `station-linux`).
- Sans Station : `node server/tray/view/vitrine/faux-admin.mjs <dossier>` joue un Admin dans toutes les situations des maquettes.
- Mac : `server/macos/menubar/essai.sh <dossier>` construit une icône à part, qui ne touche ni aux services ni aux données de la vraie Station.
