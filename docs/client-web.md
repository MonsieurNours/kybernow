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

## Pendant la session

Les commandes sont celles de toutes les pages ([apps/cristal](../apps/cristal/README.md), `session/`) : la barre en haut ou le bouton flottant, et au toucher une poignée au bord droit qui tire un tiroir. Règles et textes : [link-ui.md](link-ui.md), « Version 0.90 », « La session ».

| Avant | Maintenant |
|---|---|
| Latence, courbe, format ; « Statistiques » | L'état (« Fluide »), puis « Statistiques » ; le format sous « Image » |
| Profil | « Image et qualité », avec le débit et le format, jusque-là réservés aux réglages de l'accueil |
| Son, micro | « Son, micro et caméra » ; le micro aussi d'un coup dans la barre |
| Souris, « Touches », presse-papiers, menu de session, « Ctrl agit comme ⌘ » | « Commandes » |
| « Partager », « Prêter l'ordinateur… », « Enregistrer » | « Partager », trois onglets ; le temps d'enregistrement reste dans la barre |
| Demande à rejoindre ou à emprunter, carte flottante | Un avis, avec « Accepter » et « Refuser » |
| Bandeau « PyroWave », avis, « Connexion perdue » | Un avis ; une question au centre tant que la liaison est coupée |
| « Vous êtes toujours là ? » | La même question, au centre, avec son compte à rebours |
| Pavé tactile ou toucher direct, gestes, clavier | « Commandes » dans le tiroir ; le clavier sur la poignée |
| « Rendre l'ordinateur », « Se déconnecter » | Au bout de la barre ; la question vient seulement si partir arrête un enregistrement ou un partage |
| Menu « Plus » | Retiré : la barre se resserre et garde toutes ses commandes |

- **Changer un réglage d'image** garde la dernière image, assombrie, jusqu'à la suivante ; des choix rapprochés ne font qu'une relance. Le débit change sans relance quand le moteur sait le faire.
- **Ce que le navigateur ne sait pas faire ne se montre pas** : caméra, HDR, écrans, autres ordinateurs, consoles, manette à l'écran, débit reçu. Son panneau « Image » n'a donc ni couleurs, ni définition, ni débit adaptatif.
- **Nouveau au clavier** : `B` ouvre la barre, `/` la liste des raccourcis (après Ctrl + Alt + Maj). Ouverte au clavier, la barre prend le focus : Tab, flèches et Échap restent à la page.
- **La manette conduit la barre** : L1 + R1 + Start + Select, tenues 250 ms, l'ouvrent et la ferment ; croix ou stick gauche pour aller, A choisir, B remonter. Pendant ce temps, et jusqu'à ce que ses touches soient relâchées, le jeu voit une manette au repos.
- **Une question au centre prend le clavier, la souris et la manette** : rien ne part à l'ordinateur tant qu'elle attend. « La connexion est coupée » propose « Réessayer » (un invité ou un ami, lui, revient par son code).
- **Les sons de l'interface** ([sons.md](sons.md)) : Passage, Retour, Toc toc, Clé, Clap et Accroc, allumés d'office, muets avant le premier clic. « Sons de l'interface » est dans « Tous les réglages », sous « Général », et vaut pour ce navigateur, Admin compris.
- **Le stylet est une souris** : ni pression ni inclinaison dans le navigateur (voir [stylet.md](stylet.md)).
- **Aucun travail en plus pendant l'image** : barre fermée, rien n'est redessiné ; les mesures ne montent à l'écran que si la barre est ouverte ou les chiffres épinglés.

## Ce que la page garantit

- **Une étape à venir se voit** : préparation, connexion, première image, dites aussi au lecteur d'écran.
- **Un échec dit quoi faire** : réessayer, passer en H.264, ouvrir Admin, revenir à l'accueil.
- **Une Station 0.13.5 marche** : aucune route ne change.
- **La page ne charge que ses fichiers**, et l'image de l'ordinateur qui la sert : la politique de sécurité (`server/admin/src/assets.rs`) n'ouvre que le WebAssembly du moteur, son `worker` et les ports de cette même adresse.
- **Ouverte depuis le relais, elle ne garde rien** ([ouvrir-dans-le-navigateur.md](ouvrir-dans-le-navigateur.md)) : tout ce que la page lit ou écrit dans le navigateur passe par `lib/kept.ts`, en mémoire seulement dans ce mode. Un essai refuse tout autre accès.
- **Elle s'ouvre vite** : une seule langue est lue, la session se lit à part dès que l'entrée est à l'écran.
- Français et anglais, clair et sombre selon le système, clavier, 320 points de large, mouvement réduit.

## Comparer aux maquettes

`cd tests/maquettes && node banc.mjs essaie client-web`. La vitrine (`server/web/src/link/vitrine.ts`) donne aux vraies pages de fausses réponses ; elle n'est jamais livrée.
