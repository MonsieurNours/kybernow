# Latence des manettes sur Android

[English](latence-manettes.en.md) · Français

Ce qui retardait une commande de manette dans KyberNow Link pour Android et Android TV (ticket 14 : Shield Pro 2019, manette Xbox en Bluetooth ; Bbox 4K, Freebox Player), ce qui a été corrigé le 28/12/2026, et comment le mesurer. **Mesuré sur émulateurs Android 10 et 17 ; jamais encore sur un vrai boîtier.**

## D'où vient le retard

Un utilisateur dont le boîtier est relié en Ethernet joue très bien avec sa manette en USB, et mal avec la même manette en Bluetooth. L'image, le son et le réseau sont les mêmes : la cause de **ce** retard n'existe qu'en Bluetooth. C'est un témoignage, pas une mesure.

| Cause | Verdict | Effet mesuré | Correction |
|---|---|---|---|
| **Vibrations écrites sur le chemin des commandes** | **Meilleure explication du retard en Bluetooth.** Mécanisme prouvé ; la lenteur des écritures est simulée | 60 ordres par seconde, 30 ms par écriture : un bouton part en 69 ms à 2,9 s selon l'essai sur Android 10 (5 à 9 ms sans vibrations), en 2 à 5 s sur Android 17 (1,5 ms) | Un fil à part, le dernier ordre remplace les autres, 16 par seconde au plus sans fil, rien si rien ne change (`model/Rumble.kt`) : 13 à 14 ms et 3 ms |
| **File de l'écran jamais vidée** | **Prouvée sur Android 10**, très probable sur Android 11 (la Shield), absente sur Android 17. Vaut autant en USB : n'explique pas le témoignage | Un à-coup de 120 ms laisse 117 ms de retard jusqu'à la fin ; un flux 0,1 % plus rapide que l'écran (60 Hz sur 59,94 Hz) monte à 240 ms en moins d'une minute | Image datée de maintenant (`jni/src/video.rs`) : retard stable, 4 à 16 ms |
| **Commandes gardées jusqu'à l'image suivante** | **Prouvée**, en USB aussi | Android 17 : sticks 7,5 ms (95 % sous 18,9), boutons 7,2 ms (16,8). Android 10 : 12,4 et 9,6 ms | `requestUnbufferedDispatch` (`PadTimes.readAtOnce`) : 1,0 et 1,4 ms. Android 11 et après ; Android 10 ne le permet pas |
| **Tampon de son qui ne raccourcit jamais** | Probable : 96 ms affichés sur la Shield du ticket 14 | Chaque coupure allongeait le tampon pour toute la session | Une salve de moins après 20 s sans coupure (`jni/src/tuner.rs`) |
| **Verrou Wi-Fi en faible latence** | Écarté en Ethernet : Android ne l'applique que relié à un point d'accès. Possible en Wi-Fi, pas prouvé | – | Pas pris quand le réseau passe par le câble seul, gardé en Wi-Fi ; l'APK d'essai compare |
| **Recherches pendant la session** | Écarté | La recherche d'ordinateurs, la multidiffusion et le sondage d'Admin s'arrêtent dès que la session couvre l'accueil (verrou de multidiffusion rendu, vérifié sur émulateur) ; aucune recherche Bluetooth | – |
| **Lumières, capteurs, batterie** | Écarté, par lecture | L'app n'écrit ni lumière ni capteur ; la batterie n'est lue qu'au branchement | – |

**Les vibrations.** L'ordinateur en envoie une à chaque changement demandé par le jeu, souvent à chaque image. kynput la livre en tenant le verrou de son routeur, que chaque bouton prend pour partir (`un_rappel_lent_retient_les_commandes`, dans le cœur) ; Android était la seule app à la jouer sur place. Une écriture lente retenait donc les commandes, et un moteur au repos recevait en plus une vibration de 1 ms. Android lui-même ne lit pas la manette pendant une écriture : le fil à part ne suffit pas, il faut aussi espacer.

**Limites.** L'essai imite une écriture lente par une manette virtuelle ; le vrai temps d'une écriture en Bluetooth reste à lire dans le journal. Une manette à laquelle Android ne donne aucun vibreur ne reçoit rien : la manette Xbox en Bluetooth sur la Shield de l'auteur est dans ce cas, et cette cause ne peut pas y jouer.

**Les autres apps** ne jouent rien sous ce verrou. Mac et Windows (`gamepads/sdl.rs`), Linux, LG, iPhone et Apple TV lisent et écrivent en revanche la manette sur un même fil, sans écarter les ordres répétés : à surveiller, rien n'y a été mesuré.

**La file de l'écran.** Les journaux du ticket 14 mettent hors de cause l'ordinateur (encodage : 6 ms) et le réseau (aucun datagramme perdu, aller-retour de 0,8 ms). MediaCodec rend chaque image avec une heure. Sans précision, c'est celle du flux, et celui de la Station part de zéro : trop loin de l'horloge de l'appareil, elle est ignorée et le système n'écarte plus aucune image. Chaque image en retard reste alors devant les suivantes. Rien ne le montrait : les Statistiques estiment l'affichage à une image après le décodage.

**La comparaison.** Un client libre reconnu pour sa faible latence (Moonlight pour Android) demande lui aussi la lecture immédiate des manettes et date ses images de l'heure courante, et il garde le Wi-Fi en faible latence. Seuls son comportement et sa documentation ont servi ; aucun code n'en vient.

## Pas encore expliqué

- **Le son très en retard** : le tampon n'est qu'une partie. Le reste (mixage en 7.1 d'Android, téléviseur, barre de son) ne se voit pas d'ici. À comparer : Son sur « Stéréo ».
- **Les statistiques vides** du ticket 14 (« 0 % des images ») : l'ordinateur n'a pas été entendu, ou ses heures ont été écartées. Au bout de 10 s, le journal dit maintenant lequel ; en attendant, décodage et affichage de l'appareil se lisent quand même.

## Mesurer

- **Statistiques**, ligne « Manette » : ce que l'appareil ajoute, du geste vu par Android à l'envoi, sur 30 secondes. Aucun accusé de l'ordinateur n'existe.
- **Journal**, toutes les 30 s, `manette :` : attente, envoi, temps entre deux lectures du stick et trous de plus de 40 ms (la radio s'y voit), vibrations reçues et écrites par seconde, écriture la plus longue, liaison de la manette et ses vibreurs, réseau du boîtier (Ethernet, ou Wi-Fi et sa bande), verrou, charge de l'app ; `son :` : retard de la sortie, tampon, coupures.
- **Banc** (`apps/android/tests/latence/run.sh affichage`, `manette` ou `vibrations`), sans ordinateur distant.
- **Essai en aveugle**, APK d'essai seulement : « Essai » du menu de session passe de A à D pendant la partie, avec ou sans le verrou Wi-Fi, avec ou sans vibrations. L'appareil tire au sort ce que cache chaque lettre ; seul le journal le dit (`session/PadTrial.kt`).
