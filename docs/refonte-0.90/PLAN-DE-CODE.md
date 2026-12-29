# Refonte 0.90 : du dessin au code

**Maquettes validées par l'auteur le 28/12/2026, en deux fois : quatorze écrans, puis les quatorze autres (démarrage, KyberNow Link OS, console portable et `ECRANS-MANQUANTS.md`).** La session principale pilote, relit et réunit ; chaque lot a sa session, son worktree, sa branche et sa PR.

## 0. Branches et décisions

- Tout le chantier se réunit sur **`refonte-0.90`**. Chaque lot part de cette branche et y revient par une PR. `main` est repris régulièrement dedans.
- `main` ne reçoit que les correctifs de la version actuelle, puis la refonte entière une fois cohérente et comparée aux maquettes.
- La référence visuelle est `docs/refonte-0.90/cristal/` telle que validée. Elle ne change plus sans accord de l'auteur ; un défaut trouvé en codant se signale dans la PR.
- Choix annoncés et validés : connexion directe éteinte d'office et invités toujours par le relais ; barre ou pastille par ordinateur ; inactivité : un invité part seul, un prêt rend l'ordinateur, un enregistrement repousse la fin ; Share tout en cristal ; sur Mac, clic = notre panneau, clic droit = menu ; relais : « Ouvrir quand même » coupe la session en place après confirmation ; sur les télés, L1 + R1 + Start + Select ouvre et ferme le menu ; teinte rose réservée aux consoles ; seul un appareil de confiance peut prêter l'ordinateur ; ouvrir un ordinateur depuis le relais demande la même clé que « Admin à distance » (lot de sécurité à part, relais et Station) ; l'image de démarrage suit le thème du système sur téléphone et tablette, reste sombre sur les télés.
- Site : l'App Store est en examen (28/12/2026), la mention reste, à reconfirmer juste avant la mise en ligne ; les 9,4 ms restent, telles que dans la maquette.
- Boîtiers télé : version d'essai d'abord ; le correctif sort quand un vrai boîtier affiche l'image.

## 1. Sessions

Trois sessions de code en même temps au plus, jamais deux sur les mêmes fichiers. « Fort » = même modèle que la session principale ; « courant » = modèle moins cher, pour ce qui est mécanique.

| Vague | Lot | Modèle | Effort | Attend |
|---|---|---|---|---|
| 0 | Socle : jetons, polices, symboles, icônes et mouvement générés pour toutes les plateformes ; règles dans `docs/link-ui.md` ; catalogues FR et EN. **Fusionné** (PR 19) | fort | élevé | validation |
| 0 | Banc de comparaison avec les maquettes (section 2) | fort | élevé | validation |
| 0 | Droits : appareil de confiance, Station et relais | fort | très élevé | validation |
| 1 | Bloc et plongée : Metal, Direct3D ou WebGL, OpenGL ES, et repli | fort | élevé | socle |
| 1 | Sons de l'interface : peu nombreux, courts, **allumés d'office** ; famille « Atelier », choisie par l'auteur le 29/12 ([sons.md](../sons.md)) | fort | moyen | socle |
| 1 | Fonctions 1, 2, 3 (Station et cœur), une par une | fort | élevé | aucune maquette, droits pour les réglages |
| 1 | Réglages dessinés sans rien derrière : rester éveillé pendant une session (le prêt sait déjà le faire), démarrer la Station avec l'ordinateur, durée proposée du prêt | fort | moyen | droits |
| 1 | Reprises de la version actuelle : consoles PlayStation refusées aux apps par Admin ; vérification des mises à jour de la Station par le relais | fort | moyen | droits |
| 1 | PR 20 (journal de l'app Linux, contribution) : relire et fusionner **avant** la refonte de l'app Linux | fort | moyen | relecture |
| 2 | Link Mac, puis iPhone et iPad, puis Apple TV | fort | élevé | socle, plongée |
| 2 | Link Windows et son installateur ; icône près de l'horloge | fort | élevé | socle, plongée |
| 2 | Link Android et Android TV | fort | moyen | socle, plongée, **PR 17 reprise d'abord** : elle partage 21 fichiers avec la fonction 1 |
| 2 | Link Linux, Deck, Raspberry Pi, puis LG | fort | élevé | socle, plongée |
| 2 | Admin et client web, dont le défilement à deux doigts et PyroWave dans le navigateur (ticket 21) | fort | moyen | socle, droits |
| 2 | KyberNow Share dans toutes les apps : inviter, rejoindre, regarder, prêter et emprunter, lanceur de l'emprunteur, écran du PC couvert | fort | élevé | droits, apps de la vague 2 |
| 3 | Fonctions 12, 11, 9, puis 8, 10 | fort | élevé | apps de la vague 2 |
| 3 | Installateurs et icônes de la Station, trois systèmes | fort | élevé | socle |
| 3 | Relais : pages publiques, comptes, équipes, administration, e-mails | fort | moyen | socle, droits |
| 3 | « Ouvrir dans le navigateur » depuis le relais : lot de sécurité, relais et Station, relu deux fois | fort | très élevé | droits, relais, client web |
| 3 | Site | fort | moyen | captures des apps finies |
| 4 | Fiches des boutiques, captures, guide, notes de version | courant | moyen | apps finies |
| 4 | Études et prototypes 4, 5, 6, 7 | fort | très élevé | présentés à l'auteur avant tout développement |

## 2. Fidélité aux maquettes

1. **Vitrine** : chaque app reçoit un mode d'essai qui affiche les données exactes de la maquette (noms, images, heure, états), animations arrêtées à un instant donné. Absent des versions livrées.
2. **Références** : chaque écran, état, langue et thème de la maquette est capturé à la taille logique et à la densité de l'appareil visé.
3. **Comparaison** : position et taille de chaque élément (écart de 1 px logique au plus), couleurs des aplats (identiques), images superposées pour le reste. Seul le lissage des lettres, propre à chaque système, est toléré, et mesuré à part.
4. **Mouvement** : quatre à six instants de chaque animation comparés à la maquette, plus la cadence sur l'appareil.
5. **Contrôles** : débordements avec le texte le plus long et « tout à la fois », clavier, manette, lecteur d'écran, mouvement réduit, très grands textes.
6. Un écart voulu (barre d'état, sélecteur du système, geste natif) s'écrit dans la PR avec sa raison. Le reste se corrige.
7. Les références validées restent dans le dépôt et tournent dans la CI quand la plateforme le permet.

Départs utiles, déjà dans le dépôt : `Screenshots.kt` (Android), `snapshot.rs` (Windows), `UITests` (tvOS), captures de l'app LG, `apps/linux/os/emulate.sh`.

## 3. Où essayer (relevé le 28/12/2026)

| Plateforme | Ici | Manque |
|---|---|---|
| Mac | ce Mac | |
| iPhone, iPad, Apple TV | simulateurs présents | vibrations, HDR et décodage réels |
| Windows | VM « Windows 11 » (ARM64) | x64 et vraie carte graphique |
| Linux | VM « KyberNow Linux » | second bureau (KDE) à vérifier, x86_64 |
| Android | émulateur Pixel | émulateur Android TV à créer |
| LG | outils de déploiement | simulateur introuvable au premier relevé ; capture dans un navigateur, puis la télé de l'auteur |
| Raspberry Pi | `emulate.sh` | QEMU non trouvé dans le PATH ; vraie carte |

Les VM et simulateurs ne montrent ni la vraie latence, ni le HDR, ni les manettes, ni les tablettes graphiques : ces essais restent à l'auteur, listés dans chaque PR.

## 4. Ce qui se décide seul, ce qui attend l'auteur

- Seul : plans des lots, branches, commits, PR, corrections, essais, relectures croisées par des sessions qui n'ont pas écrit le code, et fusion dans `main` (accord de l'auteur du 28/12/2026).
- Une PR est fusionnée par la session principale quand la CI est verte, la comparaison avec les maquettes passée et la relecture croisée faite. `main` doit rester publiable à tout moment : ce qui n'est pas fini reste éteint ou sur sa branche.
- Avec accord : publication d'une version, déploiement du relais, envoi aux boutiques, pilote ou certificat, réglage système, dépense, et développement des fonctions 4 à 7 après leur étude.

## 5. Retours en cours

| Sujet | Où il en est | Quand |
|---|---|---|
| Latence sur Shield ([ticket 14](https://github.com/MonsieurNours/kybernow/issues/14)) | Image, son et manettes corrigés (PR 28), essayés par l'auteur sur sa Shield ; à confirmer par la personne du ticket, puis sur Bbox et Freebox | APK d'essai ; sort avec la 0.90 |
| Client web absent du paquet Fedora ([ticket 21](https://github.com/MonsieurNours/kybernow/issues/21)) | Le `.rpm` de la 0.13.5 le contient ; pas encore installé sur Fedora | attend une confirmation |
| Images d'un iPad dans Safari ([ticket 15](https://github.com/MonsieurNours/kybernow/issues/15)) | Corrigé en 0.13.4, à confirmer sur un vrai iPad | attend une confirmation |
| Raspberry Pi ([tickets 4 et 5](https://github.com/MonsieurNours/kybernow/issues/4)) | Corrigés en 0.13.3, à confirmer | avec le lot Raspberry Pi |

**À garder dans l'app Android refaite** (PR 28, [docs/latence-manettes.md](../latence-manettes.md)) : l'app déclarée comme un jeu jusqu'à Android 11 (`isGame`, sans quoi le son de la Shield prend un tiers de seconde de retard) ; correctif Kyber 0094 (sans lui, statistiques vides) ; vibrations toujours par `RumbleWriter`, jamais dans le rappel de kynput, et fermées en arrière-plan ; `PadTimes.readAtOnce` et `VsyncClock` dans toute activité de session ; ligne « Manette » des statistiques. « Essai » reste réservé aux versions d'essai. De la PR 17 : les paliers du décodeur (décision dans `apps/core/src/decoder.rs`, exécution dans `apps/android/jni/src/video.rs`, où la règle d'affichage `pace.next` vient juste avant le rendu) ; le message de fin quand aucun format ne marche ([docs/link-ui.md](../link-ui.md), « Image qui ne démarre pas »), aussi pour une partie PlayStation ; la Station n'est pas redémarrée quand c'est le décodeur de l'appareil qui est muet.

## 6. Consignes des fonctions

`FONCTIONS.md` en est un résumé. Chaque session reçoit de la session principale les consignes entières de son lot, règles de sécurité comprises. Toute fonction vérifie d'abord que le défaut ou le manque existe, mesure avant et après quand elle touche à l'image ou à la latence, et part du code existant sans second système.

Le clavier automatique (fonction 1) ne couvre que les écrans tactiles : sur les télés, « Texte » reste dans le menu.

## 7. Correctif à part : boîtiers télé sans image (signalé le 28/12/2026)

**Corrigé dans la PR 17, réunie à la refonte le 28/12/2026 ; pas encore essayé sur une Bbox ni une Freebox.** Ce qui suit est le relevé d'origine.

**Symptôme** : sur Bbox 4K et Freebox Player, le son est là, l'image ne démarre pas, puis tout plante. Ne dépend pas de la refonte : à traiter dès la vague 0, pour pouvoir sortir en correctif de la version actuelle.

**Ce que dit le journal de la Station** (2,3 dernières secondes d'une session de 17,8 s) :
- elle envoie 60 images par seconde, sans trou, en 1920 × 1080 ; c'est l'appareil qui ferme la session, la Station ne plante pas ;
- le flux vidéo en est à sa 4e génération et compte environ 230 images, soit 4 s : il a sans doute été relancé plusieurs fois, faute d'image.

**Piste principale** (lecture du code, rien d'essayé) : dans `apps/android/jni/src/video.rs`, l'app ne réessaie sans les clés des fabricants que si le décodeur **refuse** le réglage. S'il l'accepte et ne rend rien, je n'ai vu aucun repli. Suspects, à essayer un par un : ces clés, la taille maximale annoncée (3840 × 2160 au moins), l'absence des paramètres du flux (`csd-0`) à l'ouverture, le HEVC lui-même.

**À faire** :
1. Obtenir le journal de l'app (Réglages de l'app › À propos › Envoyer le journal), le modèle exact, la version d'Android, le profil et le format vidéo ; demander un essai en H.264 1080p.
2. Repli par paliers quand rien ne sort en 1,5 s environ : sans clés de fabricant, puis taille exacte et `csd-0`, puis H.264, puis décodeur logiciel ; retenir pour cet appareil ce qui a marché.
3. Trouver le plantage final à part : il ne doit jamais suivre une image absente. Dire la raison et proposer un autre format.
4. Essais : décodeur muet simulé, émulateurs Android 10 et Android TV ; confirmation sur les deux boîtiers par la communauté.
