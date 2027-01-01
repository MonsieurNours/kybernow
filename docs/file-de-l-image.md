# L'image à l'heure sur un réseau qui ne suit plus

[English](file-de-l-image.en.md) · Français

Quand le réseau est trop lent un instant, l'image attend son tour sur l'ordinateur. Elle pouvait y attendre plusieurs secondes, le son avec elle. Elle y reste maintenant 100 ms au plus : au-delà, la Station saute les images en retard et reprend tout de suite à l'heure. Tout se passe sur la Station (correctifs 0101, Windows, Mac et Linux) : les apps déjà installées et le client web en profitent sans mise à jour.

## Le défaut

- **Une file sans limite de temps.** Ce que le réseau ne prend pas tout de suite attend dans quinn (QUIC), qui gardait jusqu'à 8 Mo par appareil : plus de trois secondes d'image à 20 Mbit/s. Une fois la file pleine, les plus vieux paquets étaient jetés un par un, ce qui abîmait presque chaque image.
- **La même file pour tout.** Le son et les battements du canal de retour attendaient derrière l'image.
- **Cubic s'effondre à la moindre perte.** Le contrôle de congestion de quinn prend toute perte pour un réseau plein : un paquet perdu sur deux mille suffit à faire passer sa fenêtre sous ce que l'image demande.
- **Le débit automatique ne voyait rien** tant que la file se remplissait : ni perte, ni aller-retour plus long.

## Ce que fait la Station

### Une file à part pour l'image, bornée en temps

L'image attend dans sa propre file (`kyproto/src/picture_queue.rs`), avant celle de quinn. Quinn n'en reçoit que ce que le chemin porte en **8 ms** : le son, la suite des entrées et le contrôle attendent quelques millisecondes derrière, jamais une image entière. Sur un réseau local, 8 ms représentent plusieurs images : elles partent d'un coup, comme avant.

Quand une image a attendu **plus de 100 ms** :

1. toutes celles qui attendent sont **sautées, entières** ; l'image déjà commencée part jusqu'au bout ;
2. la Station demande aussitôt à l'encodeur une image qui ne dépend que de la dernière partie ([reprise-apres-perte.md](reprise-apres-perte.md)) : sans image clé quand l'encodeur le sait, sinon une image clé ;
3. les images encodées entre-temps, qui dépendent de celles sautées, ne partent pas.

L'image saute donc un dixième de seconde au lieu de se figer le temps que la file se vide.

Ce qui n'est jamais sauté : **l'image qui répare**, même si elle attend. Tant qu'elle n'a pas commencé à partir, celles qui la suivent sont sautées sans rien redemander : un appareil qui ne répond plus ne fait pas fabriquer des images clés sans fin à un encodeur que d'autres partagent. La réparation de la suite est demandée quand elle part, et deux demandes sont espacées de 150 ms au moins par écran. Pendant qu'une grosse image clé part (en 4K, cela peut prendre plus de 100 ms), les suivantes ont leurs 100 ms à partir de sa fin. En PyroWave, où chaque image se suffit, seule la dernière est gardée et rien n'est demandé.

Une réparation demandée qui ne vient pas l'est de nouveau toutes les 250 ms ; après une seconde, les images repartent telles quelles, et l'app demande elle-même une image clé, comme avant.

Les numéros de paquet des images sautées resservent : l'app n'attend pas un paquet qui ne viendra jamais. **Le débit automatique est tout de même prévenu** ([debit-automatique.md](debit-automatique.md)) :

- en HEVC et en H.264 sur les moteurs qui numérotent leurs images, l'app voit le numéro sauté ;
- sinon (AV1, PyroWave, moteur libavconv de Linux), la Station laisse des numéros de datagramme vides, 5 % de ceux d'une seconde et trois au moins : l'app y voit une perte et baisse d'un cran. La Station, elle, sait que rien ne s'est perdu et ne gonfle pas la correction d'erreurs.

Chaque appareil a sa file. Un spectateur lent ne retarde ni l'hôte ni les autres, et un enregistrement, qui lit l'encodeur directement, n'a jamais de trou de ce fait. Avec plusieurs écrans, seul celui qui est en retard est sauté et réparé.

### Le profil Bureau : un flux retransmis

Le profil Bureau n'envoie pas l'image en datagrammes mais sur un flux, où tout ce qui se perd est renvoyé. Une fois écrit dans ce flux, rien ne peut plus être sauté, et quinn y gardait jusqu'à 10 Mo : c'était le même retard, sans que le son en souffre.

La Station n'écrit donc dans le flux que ce que le chemin prend tout de suite (sa fenêtre, plus 8 ms) ; le reste attend dans la même file, bornée à 100 ms, avec les mêmes règles (`video_reliable.rs`). Une image commencée est toujours finie. Pour l'app, c'est le même flux : elle ne voit que des images en moins, et celle qui répare. Le transport par groupes d'images (`GopStream`), qu'aucune app KyberNow n'utilise, n'est pas concerné.

### Un plancher pour Cubic

La fenêtre de Cubic ne descend plus sous ce qu'il faut pour porter l'image pendant **un aller-retour et deux images** (`kynet/src/driver/congestion.rs`). Le débit de l'image est déjà borné par celui que l'app demande.

Le plancher s'efface, et Cubic reprend seul la main, quand le chemin est vraiment plein :

- plus de 5 % de pertes sur une seconde, ou un routeur qui signale lui-même qu'il est plein (ECN) : pendant 2 s ;
- un aller-retour plus long de 40 ms que son repos (une file se remplit dans la box ou le Wi-Fi) : jusqu'à ce qu'il redescende.

PyroWave n'a pas de plancher : des centaines de Mbit/s tenus de force noieraient une ligne trop petite. Il est fait pour le câble, où Cubic suffit.

### La file cachée sur le chemin

Borner la file de la Station ne suffit pas : une autre peut se former après elle. La place d'envoi du socket (8 Mio demandés par 0007, accordés par Windows, plafonnés par Linux), le pilote Wi-Fi ou la box gardent parfois plusieurs secondes d'image. Rien ne s'y perd, donc Cubic l'allonge tant qu'il reste de la place. Réduire la place d'envoi ne règle rien : une taille n'est pas une durée (1 Mio vaut 0,56 s à 15 Mbit/s), et la file peut être ailleurs.

- **La vider** (`congestion.rs`). Quand l'aller-retour dépasse son repos de 80 ms, la fenêtre descend à ce que le chemin porte en un aller-retour au repos, d'après ce qui a vraiment été reçu, jusqu'à ce que la file soit vide. Elle remonte ensuite d'un seizième par aller-retour. Si la file est encore là une fois la nôtre partie, c'est celle d'un voisin : la Station garde sa part, et n'essaie plus pendant 10 s.
- **Ne pas la voir où elle n'est pas.** Une file grandit paquet par paquet. Un aller-retour plus long de 40 ms d'un paquet à l'autre est autre chose : le réseau s'est arrêté un instant, ou le chemin a changé (Wi-Fi vers 4G, VPN, relais lointain). La Station attend alors les paquets partis après ce saut. S'ils reviennent vite, ce n'était qu'un arrêt ; s'ils sont aussi lents, le chemin est plus long, et c'est son nouveau repos.
- **Ne pas la déplacer dans quinn** (`flow.rs`). Un socket plein laisse la fenêtre ouverte, et quinn gardait alors jusqu'à une seconde d'image, le son derrière. Quand sa file ne s'est pas vidée depuis 30 ms, il ne reçoit plus que quatre fois ce qui passe vraiment en 8 ms. Un chemin sain la vide entre deux images, et n'est jamais limité.

**Écarté : BBR.** quinn l'annonce expérimental, et il prend la place des autres usages de la maison : sur une ligne à 25 Mbit/s, il ne laissait que 2,8 Mbit/s à un envoi de fichiers voisin.

## Réglage

Aucun. « File d'envoi de l'image » (Profonde ou Courte) a disparu d'Admin : il choisissait entre deux tailles, 8 et 3 Mo, dont même la petite gardait près de deux secondes d'image. La clé `datagram_send_queue` d'un ancien fichier de réglages est ignorée.

## Mesures

### Vraies sessions, face à une vraie Station

La Station pour Linux dans une machine virtuelle, son contrôleur avant et après ce correctif, le cœur des apps sans fenêtre (`apps/core/examples/reseau.rs`), réseau `netem`, le 29/12/2026. Écran bruité, H.264 par le processeur (x264), qui ne répare que par images clés ; environ 20 Mbit/s et 45 images par seconde, débit automatique, une à trois sessions de 25 à 30 s. Retard au 95ᵉ centile, au-dessus du plus court de la session.

| Profil et réseau | Image avant | Image après | Son avant | Son après | Coupures du son par minute |
|---|---|---|---|---|---|
| Bureau, 0,05 % de pertes à 48 ms | 7,5 à 10,2 s | **39 à 43 ms** | 51 à 72 ms | 42 à 47 ms | 0 à 2 → 0 |
| Bureau, ligne à 15 Mbit/s | 3,5 s | **112 à 180 ms** | 137 ms | 100 à 115 ms | 0 → 5 à 8 |
| Bureau, 50 Mbit/s et un envoi de fichiers | 0,8 s | **203 ms** | 89 ms | 118 ms | 0 → 0 |
| Bureau, sans limite | 18 ms | 7 ms | 50 ms | 45 ms | 0 → 0 |
| Autres profils, 0,05 % de pertes à 48 ms | 3,4 s | **66 à 87 ms** | 3,5 s | 43 à 58 ms | 86 → 0 à 10 |
| Autres profils, ligne à 15 Mbit/s | 2,4 s | **106 à 184 ms** | 2,4 s | 107 à 134 ms | 28 → 0 à 4 |
| Autres profils, 50 Mbit/s et un envoi de fichiers | 5,8 s | **98 à 105 ms** | 5,8 s | 93 à 121 ms | 32 → 0 à 6 |
| Autres profils, sans limite | 11 ms | 6 ms | 45 ms | 45 ms | 0 → 0 |

Une app plus ancienne (cœur 0.13.2) face à cette Station : 30 ms avec 0,05 % de pertes et 200 ms à 15 Mbit/s en Bureau, 158 ms à 15 Mbit/s sinon. Dans les flux reçus en Bureau (quatre sessions, 331 à 451 images, 10 à 16 réparations), le décodeur ne relève aucune image manquante entre deux réparations ; avant, il en relevait 1 à 19 par session dans les autres profils. Il en reste 1 ou 2 dans ceux-là, au démarrage sur la ligne à 15 Mbit/s : des paquets jetés par le routeur, signalés et réparés, jamais une image sautée.

L'écran qui bouge puis s'arrête, sur la ligne à 15 Mbit/s : la dernière image reçue est bien celle de l'écran.

### Le vrai transport de Kyber

`tools/retard-reseau/banc.sh`, dans une machine Linux : kyproto et quinn réels entre deux processus, réseau imparfait du système (`netem`), 40 s par essai, 29/12/2026. Image synthétique à 20 Mbit/s et 60 images par seconde, sauf mention ; retard au 95ᵉ centile.

| Situation | Retard avant | Retard après | Arrêts de plus de 100 ms, avant → après | Son avant | Son après | Son perdu ; coupures par minute, avant → après |
|---|---|---|---|---|---|---|
| Sans limite, 60 Mbit/s | 5,2 ms | 5,0 ms | 0 → 0 | 1,8 ms | 1,3 ms | 0 → 0 |
| Sans limite, 150 Mbit/s à 120 images par seconde | 6,1 ms | 5,6 ms | 0 → 0 | 2,9 ms | 2,5 ms | 0 → 0 |
| Sans limite, PyroWave à 300 Mbit/s | 9,8 ms | 9,9 ms | 1,5 → 0 | 5,2 ms | 4,8 ms | 0 → 0 |
| 1 Gbit/s, 1 ms, 60 Mbit/s | 7,6 ms | 6,2 ms | 3 → 0 | 3,2 ms | 2,4 ms | 0 ; 3 → 0 |
| 0,05 % de pertes, 48 ms | 7,4 s | **35 ms** | 10 → 0 | 7,4 s | 30 ms | 16 % → 0 ; 7 → 0 |
| 0,5 % de pertes, 48 ms | 7,5 s, 1 % des images | **35 ms** | 40 → 0 | 7,5 s | 30 ms | 47 % → 0 ; 63 → 0 |
| Mêmes 0,05 %, en rafales de dix paquets | 28 ms | 27 ms | 3 → 1,5 | 27 ms | 27 ms | 0 → 0 |
| Mêmes 0,5 %, en rafales | 4,9 s | **33 ms** | 16 → 18 | 4,8 s | 29 ms | 1 % → 0 ; 4 → 0 |
| Ligne à 15 Mbit/s | 4,7 s | **144 ms** | 4 → 0 | 4,6 s | 105 ms | 0 ; 4 → 0 |
| La même, débit automatique coupé | aucune image | **236 ms**, une image sur deux | 60 s → 5 s par minute | 2,2 s | 124 ms | 47 % → 0 ; 126 → 0 |
| 50 Mbit/s et un envoi de fichiers | 5,9 s | **195 ms** | 3 → 3 (15 s → 1 s par minute) | 6,5 s | 139 ms | 2 % → 0 ; 19 → 0 |
| 4K à 60 Mbit/s, images clés huit fois plus lourdes, ligne à 80 | 0,7 s | **39 ms** | 0 → 4 | 0,7 s | 32 ms | 0 → 0 |
| La même, avec 0,05 % de pertes | 2,7 s | **44 ms** | 18 → 12 | 2,6 s | 37 ms | 0 ; 24 → 1,5 |
| Bureau, sans limite, 60 Mbit/s | 1,9 ms | 2,4 ms | 0 → 0 | 1,1 ms | 1,2 ms | 0 → 0 |
| Bureau, 0,05 % de pertes, 48 ms | 1,4 s, une image sur deux | **39 ms** | 4 → 0 | 38 ms | 28 ms | 0 → 0 |
| Bureau, ligne à 15 Mbit/s | 0,8 s, deux images sur trois | **199 ms** | 8 → 4 | 128 ms | 110 ms | 0 → 0 |
| Bureau, 50 Mbit/s et un envoi de fichiers | 0,8 s | **233 ms** | 6 → 8 | 125 ms | 125 ms | 0 → 0 |

En Bureau, le contrôle (60 octets toutes les 100 ms, sur son propre flux) arrive en 30 ms avec des pertes, en 111 ms sur la ligne à 15 Mbit/s et en 127 ms avec l'envoi de fichiers : la file de la box, pas celle de l'image.

#### Le 01/01/2027, face à la vraie 0.13.5

Le même banc, 25 s par essai, avec la file cachée vidée. « Avant » est compilé depuis l'étiquette v0.13.5. La machine virtuelle se fige parfois quelques dizaines de millisecondes ; un témoin le note, et les essais trop touchés ont été rejoués.

| Situation | Retard, 0.13.5 | Retard après | Son | Images montrées |
|---|---|---|---|---|
| Câble, 60 Mbit/s | 4,3 ms | 4,4 ms | 1,0 → 1,5 ms | 100 → 100 % |
| Câble, 150 Mbit/s à 120 images par seconde | 9,3 ms | 4,6 ms | 8 → 1,4 ms | 92 → 99 % |
| Câble, PyroWave à 300 Mbit/s | 14 ms | 11 ms | 7 → 6 ms | 97 → 98 % |
| 0,05 % de pertes, 48 ms | 5,1 s | **35 ms** | 5,2 s → 29 ms | 71 → 100 % |
| 15 Mbit/s, box qui garde 100 ms | 4,7 s | **188 ms** | 4,7 s → 118 ms | 89 → 94 % |
| 15 Mbit/s, box qui garde 3 s | 2,9 s | **173 ms** | 3,3 s → 116 ms | 85 → 95 % |
| 15 Mbit/s, file sur l'ordinateur, 8 Mio (Windows) | 5,9 s | **162 ms** | 5,8 s → 119 ms | 100 → 96 % |
| La même, place d'envoi de Linux | 4,7 s | **155 ms** | 4,6 s → 104 ms | 94 → 97 % |
| 5 Mbit/s, file sur l'ordinateur, 8 Mio | 7,1 s | **286 ms** | 16 s → 243 ms | 3 → 55 % |
| 50 Mbit/s pour 80, file sur l'ordinateur, 8 Mio | 2,3 s | **159 ms** | 2,3 s → 78 ms | 96 → 97 % |
| 50 Mbit/s et un envoi de fichiers (six tours) | 5,7 s | **167 à 262 ms** | 5,7 s → 122 à 179 ms | 82 → 60 à 94 % |
| Aller-retour de 14 à 180 ms en session | 95 ms | 95 ms | 94 → 93 ms | 99,5 → 99,5 % |
| Arrêts de 200 ms, 40 Mbit/s sur 200 | 314 ms | **21 ms** | 350 → 111 ms | 99 → 96 % |
| Arrêts de 300 ms, les mêmes | 203 ms | **9 ms** | 188 → 174 ms | 99 → 93 % |
| Arrêts de 300 ms, 24 Mbit/s | 3,1 s | **241 ms** | 3,0 s → 255 ms | 93 → 97 % |
| 300 Mbit/s pour 250, grosses images clés | 0,8 s | **179 ms** | 0,9 s → 87 ms | 82 → 87 % |
| Bureau, câble, 60 Mbit/s | 1,8 ms | 3,4 ms | 1,1 → 2,3 ms | 100 → 100 % |
| Bureau, 0,05 % de pertes | 1,5 s | **37 ms** | 37 → 28 ms | 60 → 100 % |
| Bureau, 15 Mbit/s | 0,7 s | **143 ms** | 124 → 108 ms | 68 → 99 % |
| Bureau, 15 Mbit/s, écran qui bouge puis s'arrête | 0,56 s | **160 ms** | 119 → 99 ms | 99 → 98 % |

- **À côté d'un envoi de fichiers**, vider la file cachée ne coûte rien : en alternant six fois, 210 ms en moyenne avec et sans, 10 arrêts par minute contre 18. Un premier essai isolé avait donné 407 ms et 70 arrêts ; huit autres ne l'ont pas retrouvé. La trace montre un ou deux essais de vidage par minute, et le voisin presque toujours reconnu.
- **Compatibilité** : la Station d'après face à l'app 0.13.5 donne les mêmes retards que face à la nouvelle. La Station 0.13.5 face à la nouvelle app garde les siens : rien ne casse, rien ne s'améliore.
- **Vraies sessions** (x264, Bureau puis autres profils) : 15 Mbit/s, 161 et 114 ms ; 50 Mbit/s et un envoi de fichiers, 160 à 230 ms contre 8 à 9 s. L'app au cœur 0.13.5 face à la nouvelle Station : 56 et 58 ms avec 0,05 % de pertes, 90 à 198 ms à 15 Mbit/s ; la nouvelle app face à la Station 0.13.5 : 4,8 à 6,3 s avec les mêmes pertes, comme aujourd'hui. Cette Station 0.13.5 est le vrai Kyber installé, avec l'Admin d'une Station d'essai.

### La simulation

Simulation (`tools/retard-reseau`), image à 20 Mbit/s et 60 images par seconde, 48 ms d'aller-retour, débit automatique, cinq tirages d'une minute. Retard de l'image, de l'encodeur à l'app, au 95ᵉ centile ; arrêts de plus de 100 ms entre deux images, par minute.

| Situation | Retard avant | Retard après | Son avant | Son après | Arrêts avant | Arrêts après | Débit demandé avant → après |
|---|---|---|---|---|---|---|---|
| Réseau sain | 25,6 ms | 25,6 ms | 24 ms | 24 ms | 0 | 0 | 20 → 20 Mbit/s |
| 0,05 % de pertes | 5,8 s | **30 ms** | 5,8 s | 26 ms | 2 | 0 | 9,8 → 20 |
| 0,5 % de pertes | 7,7 s | **29 ms** | 7,7 s | 26 ms | 41 (97 % des images perdues) | 0 | 5,2 → 20 |
| Ligne à 15 Mbit/s | 4,4 s | **103 ms** | 4,4 s | 83 ms | 4 | 1 | 9,9 → 11 |
| 50 Mbit/s et un envoi de fichiers | 5,7 s | **130 ms** | 6,4 s | 121 ms | 1 | 8 | 6,6 → 9,6 |
| 25 Mbit/s et un envoi de fichiers | 7,8 s | **147 ms** | 7,8 s | 123 ms | 31 | 14 | 5,5 → 6,7 |
| 4K à 60 Mbit/s, images clés huit fois plus lourdes, ligne à 80 Mbit/s, 20 ms, 0,05 % de pertes | 1,8 s | **25 ms** | 1,8 s | 22 ms | 4 | 2 | 19 → 56 |
| La même 4K sur 50 Mbit/s, sans perte | 1,0 s | **80 ms** | 0,8 s | 77 ms | 2 | 16 | 31 → 38 |
| PyroWave à 400 Mbit/s sur 300 | aucune image | **188 ms** | 203 ms, 42 % perdu | 91 ms | rien ne s'affiche | 0 | sans débit automatique |

**Sur des réseaux de tous les jours**, le 01/01/2027, débit automatique. « 8 Mio » : la file de la ligne est sur l'ordinateur même, comme une Station Windows en Wi-Fi.

| Réseau | Retard avant | Retard après | Son avant → après | Images montrées | Arrêts par minute | Débit reçu, Mbit/s |
|---|---|---|---|---|---|---|
| Fibre à 500 Mbit/s, 12 ms, image à 60 | 8,6 ms | 8,6 ms | 6 → 6 ms | 100 → 100 % | 0 → 0 | 66 → 66 |
| La même, 0,05 % de pertes | 1,2 s | **8,6 ms** | 1,4 s → 6 ms | 91 → 100 % | 4 → 0 | 44 → 66 |
| Wi-Fi faible : 40 Mbit/s pour 50, 0,3 % de pertes, arrêts de 120 ms, 8 Mio | 1,5 s | **104 ms** | 1,5 s → 50 ms | 100 → 97 % | 14 → 15 | 32 → 34 |
| Le même, Station Linux (416 Kio) | 1,5 s | **105 ms** | 1,5 s → 46 ms | 100 → 98 % | 16 → 15 | 32 → 34 |
| Wi-Fi suffisant, mêmes arrêts : 80 Mbit/s pour 40 | 55 ms | **44 ms** | 49 → 21 ms | 100 → 99,8 % | 15 → 15 | 45 → 45 |
| 4G à 12 Mbit/s, 1,5 s de file, 0,2 % de pertes | 7,7 s | **124 ms** | 7,7 s → 108 ms | 9 → 93 % | 56 s → 2 s figées | 5 → 10 |
| 4G à 30 Mbit/s, 1 s de file, arrêts de 200 ms | 7,7 s | **44 ms** | 7,7 s → 110 ms | 25 → 95 % | 46 s → 4 s figées | 6 → 22 |
| 4G à 5 Mbit/s, sous le débit le plus bas | 7,8 s | **289 ms** | 7,7 s → 238 ms | 1 → 50 % | 60 s → 3 s figées | 4 → 4 |
| Lien juste : 20 Mbit/s pour 20, box de 100 ms | 3,3 s | **71 ms** | 3,2 s → 60 ms | 95 → 100 % | 2 → 0 | 18 → 18 |
| Le même, box de 800 ms | 2,7 s | **69 ms** | 2,6 s → 59 ms | 98 → 100 % | 1 → 0 | 18 → 18 |
| 15 Mbit/s en AV1, grosses images clés, 8 Mio | 4,6 s | **121 ms** | 4,6 s → 94 ms | 100 → 98 % | 0 → 3 (0,3 s) | 11 → 13 |
| 300 Mbit/s pour 250, grosses images clés | 19 ms | 19 ms | 16 → 15 ms | 100 → 100 % | 0 → 0 | 268 → 257 |

Le prix, là où la ligne ne suffit pas : 2 à 3 % d'images sautées et, parfois, des accrocs plus nombreux, mais brefs. Sans la file cachée vidée, la borne de 100 ms laissait encore 4,2 s de retard au cas de l'AV1, et 0,7 s au lien juste derrière une box de 800 ms.

**Un chemin qui change ou qui s'arrête n'est pas pris pour une file** (sans ligne trop petite) :

| Situation | Retard avant → après | Arrêts par minute | Débit reçu, Mbit/s |
|---|---|---|---|
| Aller-retour de 14 à 130 ms en session, image à 20 | 67 → 67 ms | 0 → 0 | 15 → 15 |
| De 14 à 180 ms | 92 → 92 ms | 0 → 0,4 | 15 → 15 |
| De 14 à 130 ms, ligne à 15 Mbit/s et 1,5 s de file | 2,1 s → **107 ms** | 1 → 0 | 11 → 10 |
| De 14 à 130 ms, 0,2 % de pertes | 1,5 s → **72 ms** | 21 (44 s) → 2 | 8 → 16 |
| Arrêts de 200 ms, image à 40 sur 200 | 45 → **35 ms** | 15 → 15 | 44 → 43 |
| Arrêts de 300 ms | 128 → **110 ms** | 14 → 14 | 34 → 38 |

**La taille de la place d'envoi ne compte plus**, ligne à 15 Mbit/s : 112 ms avec 8 Mio, 121 avec 416 Kio, 144 avec 128 Kio, 111 avec une box qui garde 3 s (avec la borne seule : 4,2 s, 0,33 s, 2,1 s et 2,1 s).

**Sur un câble sain, rien ne change** (1 Gbit/s, 0,6 ms) :

| Image | Retard médian et 95ᵉ centile, avant | Après | Débit reçu, avant et après |
|---|---|---|---|
| 60 Mbit/s, 60 images par seconde | 1,4 et 1,5 ms | 1,4 et 1,5 ms | 65,7 Mbit/s |
| 150 Mbit/s, 120 images par seconde | 1,6 et 1,8 ms | 1,6 et 1,8 ms | 163 Mbit/s |
| PyroWave, 400 Mbit/s | 7,4 et 8,4 ms | 7,4 et 8,4 ms | 425 Mbit/s |

Sur une ligne trop petite, le prix du retard supprimé est un accroc bref et plus fréquent, le temps que le débit automatique baisse.

## Limites

- Des pertes de 0,5 % en rafales de dix paquets : le retard disparaît (4,9 s à 33 ms), pas les arrêts, aussi nombreux qu'avant (18 par minute contre 16). Une rafale emporte plus d'une image que la correction d'erreurs n'en répare.
- **Écran immobile sous GNOME** : la réparation d'une image attend la suivante, que GNOME ne redonne qu'une fois par seconde. Sous Windows et sur Mac, l'encodeur reprend la dernière image en 50 ms (0060).
- **x264 sur un écran qui s'arrête** : il peut laisser quelques bandes de l'image d'avant, faute de débit au moment du grand changement. Vu deux fois sur huit avec l'ancien contrôleur, quatre sur douze avec le nouveau, y compris en Bureau où rien ne se perd. Comparé le 01/01/2027 : deux fois sur quatre avec la 0.13.5 comme avec celle-ci, les mêmes bandes, sans aucune image manquante. Cela vient de l'encodeur.
- Une ligne partagée avec un gros envoi de fichiers reste difficile : l'aller-retour s'allonge de toute la file de la box, que la Station ne peut pas vider à la place du voisin.
- **Un arrêt du réseau sur une ligne presque pleine** : la file qui s'y forme arrive d'un coup, et peut passer pour un chemin plus long. Ligne à 24 Mbit/s, arrêts de 300 ms : le retard reste sous celui d'avant (248 ms contre 299), mais le débit demandé descend à 9 Mbit/s au lieu de 12, et l'image reste figée 3,7 s par minute au lieu de 2,8.
- **Une ligne à 300 Mbit/s presque pleine, avec de grosses images clés** : 233 à 244 Mbit/s demandés sur 250. Avant, 250 si la file était sur l'ordinateur, 163 à 192 si elle était dans la box.
- Un débit réglé à la main bien au-dessus de la ligne, « Débit adaptatif » coupé : l'image reste à l'heure, mais saccade.
- Le repli du client web en WebSocket (TCP) n'a pas de datagrammes : il garde sa propre file.

## Au journal

kycontroller écrit, toutes les 10 secondes au plus quand cela arrive : « The network does not keep up: 12 frames skipped to stay on time (30 since the start) ». Chaque réparation est au niveau `debug` : « 5 late frames skipped … repaired up to … ».

## Essais

`cargo test -p kyproto picture_queue` et `cargo test -p kynet` (kymux, correctifs posés) ; simulation et banc du vrai transport : [tools/retard-reseau](../tools/retard-reseau/README.md).
