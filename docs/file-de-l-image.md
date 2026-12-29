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

Ce qui n'est jamais sauté : **l'image qui répare**, même si elle attend. Sinon, chaque retard en redemanderait une autre, et les images clés chargeraient un peu plus le réseau. Pendant qu'une grosse image clé part (en 4K, cela peut prendre plus de 100 ms), les suivantes ont leurs 100 ms à partir de sa fin. En PyroWave, où chaque image se suffit, seule la dernière est gardée et rien n'est demandé.

Une réparation qui ne vient pas est redemandée toutes les 250 ms ; après une seconde, les images repartent telles quelles, et l'app demande elle-même une image clé, comme avant.

Les numéros des images sautées resservent : l'app n'attend pas un paquet qui ne viendra jamais. Elle voit tout de même le trou au numéro que porte l'image, et **le débit automatique baisse** ([debit-automatique.md](debit-automatique.md)).

Chaque appareil a sa file. Un spectateur lent ne retarde ni l'hôte ni les autres, et un enregistrement, qui lit l'encodeur directement, n'a jamais de trou de ce fait. Avec plusieurs écrans, seul celui qui est en retard est sauté et réparé.

### Un plancher pour Cubic

La fenêtre de Cubic ne descend plus sous ce qu'il faut pour porter l'image pendant **un aller-retour et deux images** (`kynet/src/driver/congestion.rs`). Le débit de l'image est déjà borné par celui que l'app demande.

Le plancher s'efface, et Cubic reprend seul la main, quand le chemin est vraiment plein :

- plus de 5 % de pertes sur une seconde : pendant 2 s ;
- un aller-retour plus long de 40 ms que son repos (une file se remplit dans la box ou le Wi-Fi) : jusqu'à ce qu'il redescende.

**Écarté : BBR.** quinn l'annonce expérimental, et il prend la place des autres usages de la maison : sur une ligne à 25 Mbit/s, il ne laissait que 2,8 Mbit/s à un envoi de fichiers voisin.

## Réglage

Aucun. « File d'envoi de l'image » (Profonde ou Courte) a disparu d'Admin : il choisissait entre deux tailles, 8 et 3 Mo, dont même la petite gardait près de deux secondes d'image. La clé `datagram_send_queue` d'un ancien fichier de réglages est ignorée.

## Mesures

@@MESURES@@

## Limites

- Une ligne partagée avec un gros envoi de fichiers reste difficile : l'aller-retour s'allonge de toute la file de la box, que la Station ne peut pas vider.
- Un débit réglé à la main bien au-dessus de la ligne, « Débit adaptatif » coupé : l'image reste à l'heure, mais saccade.
- Le repli du client web en WebSocket (TCP) n'a pas de datagrammes : il garde sa propre file.

## Au journal

kycontroller écrit, toutes les 10 secondes au plus quand cela arrive : « The network does not keep up: 12 frames skipped to stay on time (30 since the start) ». Chaque réparation est au niveau `debug` : « 5 late frames skipped … repaired up to … ».

## Essais

`cargo test -p kyproto picture_queue` et `cargo test -p kynet` (kymux, correctifs posés) ; simulation et banc du vrai transport : [tools/retard-reseau](../tools/retard-reseau/README.md).
