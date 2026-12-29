# Le client web en 0.90

[English](client-web.en.md) · Français

Ouvrir l'ordinateur depuis un navigateur, sans rien installer (`/link/`). Même dessin que les apps : maquettes `web.*` de `docs/refonte-0.90`, règles communes dans [link-ui.md](link-ui.md). Fonctionnement détaillé : [server/README.md](../server/README.md), « Client web KyberNow Link ».

## Une seule pièce

Le bloc et l'image de l'ordinateur restent d'une page à l'autre (`Room.svelte`, `dive.svelte.ts`) : mot de passe, accueil, « Rejoindre », « Emprunter », étapes de la connexion. À la première image, le bloc s'ouvre et la session prend sa place ; à la fin, elle se referme sur sa dernière image. La carte graphique reste à la vidéo : le bloc est en images ([plongee.md](plongee.md), « Repli »).

## Où est passé chaque réglage

| Avant | Maintenant |
|---|---|
| Accueil : profil, écran demandé, « Se connecter », « Rejoindre avec un code », Admin | Accueil |
| Accueil : ce que ce navigateur sait lire | « Ce que ce navigateur sait faire », sous l'accueil et dans les réglages |
| Réglages : format vidéo, souris ou toucher, plein écran, son, presse-papiers, langue, journal, déconnexion | Réglages |
| Réglages : écran virtuel, débit, clavier automatique, menu de session, « Ctrl agit comme ⌘ », micro, transport, chemin de l'image, statistiques, Station, conseils au téléphone | Réglages, « Tous les réglages » |

Aucune clé du navigateur ne change (`kybernow.ecran.prefs`, `kybernow.lang`…) : les réglages déjà faits restent.

## Ce que la page garantit

- **Une étape à venir se voit** : préparation, connexion, première image, dites aussi au lecteur d'écran.
- **Un échec dit quoi faire** : réessayer, passer en H.264, ouvrir Admin, revenir à l'accueil.
- **Une Station 0.13.5 marche** : aucune route ne change.
- **La page ne charge que ses fichiers**, et l'image de l'ordinateur qui la sert : la politique de sécurité (`server/admin/src/assets.rs`) n'ouvre que le WebAssembly du moteur, son `worker` et les ports de cette même adresse.
- **Elle s'ouvre vite** : une seule langue est lue, la session se lit à part dès que l'entrée est à l'écran.
- Français et anglais, clair et sombre selon le système, clavier, 320 points de large, mouvement réduit.

## Comparer aux maquettes

`cd tests/maquettes && node banc.mjs essaie client-web`. La vitrine (`server/web/src/link/vitrine.ts`) donne aux vraies pages de fausses réponses ; elle n'est jamais livrée.
