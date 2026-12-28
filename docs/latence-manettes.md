# Latence des manettes sur Android

[English](latence-manettes.en.md) · Français

Ce qui retardait une commande de manette dans KyberNow Link pour Android et Android TV (ticket 14 : Shield Pro 2019, manette Xbox en Bluetooth ; Bbox 4K, Freebox Player), ce qui a été corrigé le 28/12/2026, et comment le mesurer. **Mesuré sur émulateurs Android 10 et 17 ; jamais encore sur un vrai boîtier.**

## D'où vient le retard

Trois trajets se cumulent : la commande (du geste au jeu), l'image et le son. Les journaux du ticket 14 mettent hors de cause l'ordinateur (encodage : 6 ms) et le réseau (aucun datagramme perdu, aller-retour de 0,8 ms), et cette Shield est reliée par câble.

| Cause | Verdict | Effet mesuré | Correction |
|---|---|---|---|
| **File de l'écran jamais vidée** | **Prouvée sur Android 10** ; très probable sur Android 11 (la Shield), même code du système ; absente sur Android 17 | Un à-coup de 120 ms laisse 117 ms de retard jusqu'à la fin ; un flux 0,1 % plus rapide que l'écran (60 Hz sur 59,94 Hz) monte à 240 ms en moins d'une minute, puis le décodeur sature et des images sont jetées | Image datée de maintenant (`jni/src/video.rs`) : retard stable, 4 à 16 ms |
| **Commandes gardées jusqu'à l'image suivante** | **Prouvée**, sans fil ou par fil ; les boutons attendent aussi quand un stick bouge | Android 17 : sticks 7,5 ms (95 % sous 18,9), boutons 7,2 ms (16,8). Android 10 : 12,4 et 9,6 ms | `requestUnbufferedDispatch` pour les manettes (`PadTimes.readAtOnce`) : 1,0 et 1,4 ms. Android 11 et après ; Android 10 ne le permet pas |
| **Tampon de son qui ne raccourcit jamais** | Probable : 96 ms affichés sur la Shield du ticket | Chaque coupure allongeait le tampon d'une salve pour toute la session | Une salve de moins après 20 s sans coupure, attente doublée si la descente était de trop (`jni/src/tuner.rs`) |
| **Vibrations répétées** | Probable, effet radio pas mesurable ici | Un ordre identique 60 fois par seconde : 600 envois en 10 s | 3 envois (`RumbleFilter`) |
| **Verrou Wi-Fi en faible latence** | Écarté pour le ticket 14 (câble) ; possible ailleurs, pas prouvé | – | Pas pris quand le réseau passe par le câble seul. En Wi-Fi, gardé : sans lui, l'image subit des à-coups. L'APK d'essai compare |
| **Travail en arrière-plan** | Écarté, par lecture | La recherche d'ordinateurs, la multidiffusion et le sondage d'Admin s'arrêtent dès que la session couvre l'accueil ; aucune recherche Bluetooth | – |
| **Fil principal, file d'envoi** | Écarté comme cause propre | Un bouton part aussitôt, sans file ; les sticks attendent 4 ms au plus dans le cœur ; la combinaison de touches ne retient rien | – |

**La file de l'écran.** MediaCodec rend chaque image avec une heure. Sans précision, c'est celle du flux, et celui de la Station part de zéro : trop loin de l'horloge de l'appareil, elle est ignorée et le système n'écarte plus aucune image. Chaque image en retard reste alors devant les suivantes. Rien ne le montrait : les Statistiques estiment l'affichage à une image après le décodage.

**La comparaison.** Un client libre reconnu pour sa faible latence (Moonlight pour Android) demande lui aussi la lecture immédiate des manettes et date ses images de l'heure courante, et il garde le Wi-Fi en faible latence. Seuls son comportement et sa documentation ont servi ; aucun code n'en vient.

## Pas encore expliqué

- **Le son très en retard** : le tampon n'est qu'une partie. Le reste (mixage en 7.1 d'Android, téléviseur, barre de son) ne se voit pas d'ici. À comparer : Son sur « Stéréo ».
- **Les statistiques vides** du ticket 14 (« 0 % des images ») : l'ordinateur n'a pas été entendu, ou ses heures ont été écartées. Au bout de 10 s, le journal dit maintenant lequel ; en attendant, décodage et affichage de l'appareil se lisent quand même.

## Mesurer

- **Statistiques**, ligne « Manette » : ce que l'appareil ajoute, du geste vu par Android à l'envoi, sur 30 secondes. Le trajet radio, avant Android, ne s'y voit pas ; aucun accusé de l'ordinateur n'existe.
- **Journal**, toutes les 30 s : `manette :` (attente, envoi, lectures, vibrations, liaison, bande du Wi-Fi, verrou) et `son :` (retard de la sortie, tampon, coupures).
- **Banc** (`apps/android/tests/latence/run.sh affichage` ou `manette`), sans ordinateur distant.
- **Essai en aveugle du Wi-Fi**, APK d'essai seulement : les sessions en Wi-Fi alternent entre A et B (ligne « Essai » des Statistiques). L'un des deux garde le verrou, tiré au sort ; seul le journal dit lequel.
