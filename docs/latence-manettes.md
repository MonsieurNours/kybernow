# Latence des manettes sur Android

[English](latence-manettes.en.md) · Français

Ce qui retardait une commande de manette dans KyberNow Link pour Android et Android TV (ticket 14 : Shield Pro 2019, manette Xbox en Bluetooth ; Bbox 4K, Freebox Player), ce qui a été corrigé le 28/12/2026, et comment le mesurer. **L'affichage et la lecture des manettes sont mesurés sur une vraie Shield TV 2019 (Android 11) ; les vibrations, sur émulateurs Android 10 et 17 seulement. Deux vraies sessions mesurées, sur la Shield.**

## D'où vient le retard

Un utilisateur dont le boîtier est relié en Ethernet joue très bien avec sa manette en USB, et mal avec la même manette en Bluetooth. L'image, le son et le réseau sont les mêmes : la cause de **ce** retard n'existe qu'en Bluetooth. C'est un témoignage, pas une mesure.

| Cause | Verdict | Effet mesuré | Correction |
|---|---|---|---|
| **Vibrations écrites sur le chemin des commandes** | **Meilleure explication du retard en Bluetooth.** Mécanisme prouvé ; la lenteur des écritures est simulée | 60 ordres par seconde, 30 ms par écriture : un bouton part en 69 ms à 2,9 s selon l'essai sur Android 10 (5 à 9 ms sans vibrations), en 2 à 5 s sur Android 17 (1,5 ms) | Un fil à part, le dernier ordre remplace les autres, 16 par seconde au plus sans fil, rien si rien ne change (`model/Rumble.kt`) : 13 à 14 ms et 3 ms |
| **Images gardées d'avance par l'écran** | **Prouvée sur une vraie Shield TV** et sur Android 10, absente sur Android 17. Vaut autant en USB : n'explique pas le témoignage | Shield, 60 images par seconde : 115 ms entre l'image prête et l'image montrée, du démarrage à la fin (26 ms à 50 images par seconde). Android 10 : un à-coup de 120 ms laisse 117 ms | Les images en trop sont sautées (`jni/src/pacing.rs`) : 45 ms sur la Shield, sept images sautées une fois, aucun trou |
| **Commandes gardées jusqu'à l'image suivante** | **Prouvée**, en USB aussi | Shield (Android 11) : sticks 12,4 ms (95 % sous 17,5), boutons 11,1 ms (13,7). Android 17 : 7,5 et 7,2 ms. Android 10 : 12,4 et 9,6 ms | `requestUnbufferedDispatch` (`PadTimes.readAtOnce`) : 2,5 et 6,8 ms sur la Shield, 1,0 et 1,4 ms sur Android 17. Android 11 et après ; Android 10 ne le permet pas |
| **Son des apps retardé par la Shield** | **Prouvé sur une vraie Shield TV** : son traitement Dolby (« MS12 ») s'applique à toute app qui n'est pas un jeu | Environ 345 ms pendant une vraie session ; au repos, par AAudio comme l'app : 334 ms en 7.1, 313 en stéréo | L'app se déclare comme un jeu jusqu'à Android 11 (`android:isGame`, `values/game.xml`) : 75 à 80 ms en 7.1, 18 ms en stéréo, l'app au premier plan (par AudioTrack, `run.sh son` : 380 ms, puis 30 à 130). Son sur « Stéréo » fait donc gagner 60 ms à qui n'a pas de home cinéma |
| **Tampon de son qui ne raccourcit jamais** | Possible, pas mesuré sur un boîtier | Chaque coupure allongeait le tampon pour toute la session | Les coupures des dix premières secondes sont oubliées après 20 s de calme ; une taille qui coupe ensuite n'est plus reprise (`jni/src/tuner.rs`) |
| **Verrou Wi-Fi en faible latence** | Écarté en Ethernet : Android ne l'applique que relié à un point d'accès. Possible en Wi-Fi, pas prouvé | – | Pas pris quand le réseau passe par le câble seul, gardé en Wi-Fi ; « Essai » permet de comparer |
| **Recherches pendant la session** | Écarté | La recherche d'ordinateurs, la multidiffusion et le sondage d'Admin s'arrêtent dès que la session couvre l'accueil (verrou de multidiffusion rendu, vérifié sur émulateur) ; aucune recherche Bluetooth | – |
| **Lumières, capteurs, batterie** | Écarté, par lecture | L'app n'écrit ni lumière ni capteur ; la batterie n'est lue qu'au branchement | – |

**Les vibrations.** L'ordinateur en envoie une à chaque changement demandé par le jeu, souvent à chaque image. kynput la livre en tenant le verrou de son routeur, que chaque bouton prend pour partir (`un_rappel_lent_retient_les_commandes`, dans le cœur) ; Android était la seule app à la jouer sur place. Une écriture lente retenait donc les commandes, et un moteur au repos recevait en plus une vibration de 1 ms. Android lui-même ne lit pas la manette pendant une écriture : le fil à part ne suffit pas, il faut aussi espacer.

**Limites.** L'essai imite une écriture lente par une manette virtuelle ; le vrai temps d'une écriture en Bluetooth reste à lire dans le journal. Une manette à laquelle Android ne donne aucun vibreur ne reçoit rien : la manette Xbox en Bluetooth sur la Shield de l'auteur est dans ce cas, et cette cause ne peut pas y jouer.

**Les autres apps** ne jouent rien sous ce verrou. Mac et Windows (`gamepads/sdl.rs`), Linux, LG, iPhone et Apple TV lisent et écrivent en revanche la manette sur un même fil, sans écarter les ordres répétés : à surveiller, rien n'y a été mesuré.

**Les images d'avance.** Jusqu'à Android 11, l'écran montre toutes les images dans l'ordre, une par balayage. Une image d'avance absorbe la gigue ; celles qui s'ajoutent restent pour de bon. Elles attendent à deux endroits.

- **La réserve de la puce vidéo.** Sur la Shield, elle se remplit au démarrage, et rien ne le signale. Sept images sautées une fois, l'image installée, la vident sans trou à l'écran ; elle ne se remplit plus (40 s avec gigue et à-coups). Fait sur tous les téléviseurs jusqu'à Android 11, même ceux sans réserve : ils perdent sept images une fois, une seconde et demie après le début.
- **La file d'Android**, après un à-coup ou quand le flux est un rien plus rapide que l'écran (60 Hz sur 59,94, le cas de la Shield). L'app compte les images d'après les vrais balayages et ne saute que ce qui dépasse une image d'avance, quand cela dure un tiers de seconde. Un flux régulier ne perd rien.

**Essayé et écarté** : dater chaque image. Avec 3 ms de gigue ou un appareil chargé, Android 10 en sautait une sur dix à une sur quatre, et la Shield ignore les dates.

**Limites.** Il reste 45 ms sur la Shield : deux balayages et l'attente du suivant ; sauter plus d'images n'y gagne rien. Des balayages que l'écran rate lui-même ne se voient pas de l'app : leur retard reste, comme avant.

**La comparaison.** Un client libre reconnu pour sa faible latence (Moonlight pour Android) demande lui aussi la lecture immédiate des manettes et date ses images de l'heure courante, et il garde le Wi-Fi en faible latence. Son manifeste demande en plus à la Shield de ne pas retenir les commandes (`com.nvidia.immediateInput`) : essayé au banc sur la Shield, ce réglage donne les mêmes temps que notre lecture immédiate, seul ou ajouté à elle (sticks 2,4 ms, boutons 6,4 à 7,0 ms) ; il n'est donc pas repris. Il se déclare aussi comme un jeu. Seuls son comportement et sa documentation ont servi ; aucun code n'en vient.

**Écran plus lent que le flux.** Avec 60 images par seconde sur un écran à 50 Hz, courant sur les boîtiers français, il faut en sauter dix par seconde. La première version de la règle les sautait par trois ou quatre d'affilée ; elles partent maintenant une à une, après un seul rattrapage au départ (3 images ; 5 ou 6 à 30 ou 24 Hz). Établi par calcul (`un_ecran_plus_lent_saute_sans_paquets`, `un_ecran_plus_lent_part_sans_grand_saut`), pas mesuré sur un écran à 50 Hz. Sur la Shield, un flux de 72 images par seconde sur 60 Hz garde 45 ms et aucun trou, avant comme après.

**Flux qui se fige ou ralentit.** Chaque image est jugée à son arrivée : dès que l'avance a fondu, la suivante est montrée, et la réserve d'un téléviseur ne se vide que pendant un flux à pleine cadence. Avant, un nombre d'images à sauter était fixé d'avance : après un flux figé puis presque immobile, l'image pouvait rester en place plusieurs secondes (`un_flux_qui_ralentit_garde_ses_images`).

## Statistiques vides : expliqué

« 0 % des images » venait du calage d'horloge, arrêté dès sa première réponse : la Station marque les identifiants de ses paquets numérotés (canal de retour), et l'app les comparait marque comprise. Corrigé dans Kyber (`0094-kynet-horloge-numerotee.patch`, [kyber-changes.md](kyber-changes.md)).

## Deux vraies sessions

Shield TV 2019, 4K HEVC à 60 images par seconde, manette Xbox en Bluetooth, boîtier en Ethernet, 28/12/2026, avant la correction du son : image prête à image montrée **28 ms** ; l'app ajoute 2,5 ms à une commande ; stick en mouvement lu toutes les 12 à 22 ms ; aucune vibration écrite (pas de vibreur). Ressenti : image bien, manette légèrement en retard, son en retard.

Le même jour, même matériel, son et horloge corrigés, deux minutes et demie : sortie du son **72 à 85 ms** en 7.1 (345 avant), sans coupure ; image prête à image montrée 14 à 18 ms, à 45 à 60 images par seconde ; commande 2,5 ms ; horloge de l'ordinateur calée, capture et encodage reçus.

## Mesurer

- **Statistiques**, ligne « Manette » : ce que l'appareil ajoute, du geste vu par Android à l'envoi, sur 30 secondes. Aucun accusé de l'ordinateur n'existe.
- **Journal**, toutes les 30 s, `manette :` : attente, envoi, temps entre deux lectures du stick et trous de plus de 40 ms (la radio s'y voit), vibrations reçues et écrites par seconde, écriture la plus longue, liaison de la manette et ses vibreurs, réseau du boîtier (Ethernet, ou Wi-Fi et sa bande), verrou, charge de l'app ; `son :` : retard de la sortie, tampon, coupures.
- **Banc** (`apps/android/tests/latence/run.sh affichage`, `manette` ou `vibrations`), sans ordinateur distant. `affichage` compte aussi les images jamais montrées et les écarts de plus de 25 ms, avec des seuils ; un ordinateur chargé fausse un émulateur.
- **« Essai »**, dans le menu de session d'un APK d'essai seulement : Normal, A sans vibrations, B sans Wi-Fi en faible latence, C sans les deux. Une session part toujours en Normal, et l'écran dit ce qui est choisi (`session/PadTrial.kt`).
