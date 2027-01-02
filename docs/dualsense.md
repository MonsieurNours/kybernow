# La DualSense entière

[English](dualsense.en.md) · Français

Fonction 5 de la 0.90 : la manette de l'appareil se comporte dans les jeux de l'ordinateur comme si elle y était branchée. **Écrit et essayé sans manette, sous Linux jusqu'au pilote du noyau et à SDL ; pas encore essayé avec une vraie DualSense, ni dans un jeu** (« Reste à essayer »).

Aucun réglage n'est nécessaire. En session, « Manette vue par les jeux : Auto, DualSense, Xbox » change ce que voient les jeux ; la manette se reconnecte un instant.

## Ce qui passe

| | Station Linux | Station Mac | Station Windows, aujourd'hui | Windows avec un pilote DualSense |
|---|---|---|---|---|
| Vue par les jeux | DualSense (uhid) | DualSense (CoreHID) | DualShock 4 (ViGEmBus) | DualSense |
| Boutons, sticks, gâchettes, vibrations | oui | oui | oui | oui |
| Gyroscope, accéléromètre | oui | oui | oui | oui |
| Pavé tactile (deux doigts, clic) | oui | oui | oui | oui |
| Gâchettes adaptatives | oui | oui | non | oui |
| Lumière | oui | oui | oui | oui |
| Voyants, touche du micro | oui | oui | non | oui |
| Batterie | oui | oui | oui | oui |
| Vibrations HD, haut-parleur | manette complète allumée | oui, jamais essayé | non | selon le pilote |

| Appareil | Gyroscope | Pavé tactile | Gâchettes adaptatives | Lumière | Batterie |
|---|---|---|---|---|---|
| Mac, Windows (lecteur du cœur, SDL) | oui | oui | oui | oui | oui |
| Linux, Steam Deck, Raspberry Pi (SDL) | oui | oui | oui, si SDL lit la manette par `hidraw` | oui | oui |
| iPhone, iPad, Apple TV (GameController) | oui | oui | oui ; arc, galop et machine rendent la gâchette libre | oui | oui |
| Android 12 et après | oui | non : Android en fait une souris à part | non : aucune interface pour les apps | oui | oui |
| Android 10 et 11 | non | non | non | non | non |
| Téléviseur LG | selon ce que webOS laisse lire à SDL, jamais vérifié | pareil | pareil | pareil | pareil |
| Navigateur | non, voir plus bas | non | non | non | non |

**App en arrière-plan.** Sur iPhone, iPad et Apple TV, les gâchettes et la lumière sont rendues à la manette, puis reprises au retour : l'app garde la dernière demande du jeu, que l'ordinateur ne redirait pas. Sur Android, les capteurs s'éteignent dès que l'app perd l'écran ou le focus, et se rallument au retour. La batterie y est relue chaque minute. Sur tous les appareils, une manette en souris n'envoie ni mouvements ni pavé au jeu.

Une DualShock 4 donne son gyroscope, son pavé et sa lumière de la même façon. Une manette Xbox présentée en DualSense garde ce qu'elle a : ses touches et ses vibrations.

**Son.** Une DualSense branchée par câble est aussi une carte son : haut-parleur (voies 1 et 2), vibrations HD (voies 3 et 4), micro, prise casque. Ni uhid ni CoreHID ne créent de carte son : la Station Linux branche donc une manette USB entière, et la Station Mac montre la carte à part (« Son de la manette », plus bas). Sous Windows, il y faut un pilote, à décider. Micro et prise casque ne passent pas : KyberNow transporte déjà le micro et le son de l'appareil.

**Navigateur.** L'interface des manettes du web ne donne ni capteurs, ni pavé, ni gâchettes. WebHID le permettrait dans Chrome et Edge sur ordinateur, après un accord à donner à chaque site ; pas dans Safari, Firefox, ni sur téléphone. Pas écrit.

## Auto, DualSense, Xbox

Le choix se fait dans l'app, en annonçant à l'ordinateur la manette à créer (`apps/core/src/input/pad_view.rs`). Il marche donc aussi avec les Stations 0.13.5, et change en pleine session.

- **Auto** : une manette PlayStation reste une DualSense si l'ordinateur dit savoir en créer une ; sinon elle devient une manette Xbox, comme toutes les autres. Sous Windows sans pilote, c'est donc Xbox, que tous les jeux connaissent. Face à une Station 0.13.5 aussi, qui ne dit rien, même sur Mac et Linux : sa DualSense n'a ni capteurs ni gâchettes, et sous Linux des jeux y prennent croix pour carré.
- **DualSense** : toute manette se présente en DualSense ; sous Windows sans pilote, en DualShock 4, avec gyroscope, pavé et lumière.
- **Xbox** : toutes en Xbox.
- **La manette dessinée à l'écran** du téléphone ou de la tablette montre A, B, X, Y : les jeux la voient toujours comme une Xbox, quel que soit le choix. L'app l'annonce à part (`gamepad_plug_on_screen`) : de vraies manettes ont les mêmes numéros qu'elle.

**Le réglage d'avant** (« Xbox 360 » ou « Fidèle ») est repris une fois (`PadView::from_former`). « Xbox 360 », qui était d'office, devient « Auto ». « Fidèle » était un choix : il reste (`asis`), se montre comme « DualSense », et une manette PlayStation le demeure même sous Windows sans pilote.

Tant qu'une app n'a que l'ancien réglage (« Xbox 360 » ou « Fidèle »), rien ne change pour elle. La Station dit ce qu'elle sait faire dans `gamepads.dualsense` de `GET /api/stream/info`, lu à chaque connexion sans la retarder, puis au début de la session ; l'annonce de la session l'emporte. « Auto selon le jeu » n'existe pas : l'ordinateur ne sait pas d'avance ce que connaît un jeu.

`Session::pad_choice()` (`kn_session_pad_choice_json`, `Native.padChoice`) donne, par manette, ce que voient les jeux et ce qui marche, avec la raison sinon.

## Protocole

Un type d'entrée de kynput en plus, `GamepadExtra` (12), en plus des boutons, axes et vibrations, qui ne changent pas. Format et essais : `kynput-types/src/types/gamepad_extra.rs` (correctif `apps/macos/kyber-patches/0007`).

1. À la connexion, la Station annonce la meilleure manette qu'elle crée et ce qui en passe (`Host`).
2. Après chaque branchement, l'app dit ce que la manette a (`Caps`) ; la Station répond par ce que voient les jeux (`Model`).
3. L'app n'envoie que ce que les deux ont : `Motion` (gyroscope en 1/16 de degré par seconde, accéléromètre en 1/8192 de g, heure de la mesure), `Touch` (deux doigts, clic, micro), `Slide` (des doigts déjà posés qui glissent : ce message, qui voyage à part et peut arriver en retard ou en avance, n'en pose ni n'en lève aucun, et ne vaut que pour le même contact, numéroté par l'app), `Battery`.
4. La Station renvoie `Effect` : le rapport de sortie d'une DualSense, réduit aux gâchettes et aux lumières. Volumes, micro et mise en veille ne passent jamais, et l'app les retire de son côté aussi. Des gâchettes, seuls passent les vrais effets (modes 0x01, 0x02, 0x05, 0x06, 0x11, 0x12, 0x21 à 0x23, 0x25 à 0x27) ; tout autre libère la gâchette, des deux côtés (`safe_trigger`). Les modes 0xFC à 0xFE règlent le moteur de la gâchette et pourraient dérégler une vraie manette.

5. À une manette qui sait les jouer, la Station envoie aussi `Haptics` et `Speaker` (« Son de la manette »).

Chaque message porte un état entier : le suivant rattrape un perdu. Le son n'a pas d'état : 10 ms perdues manquent, rien de plus.

| | Station 0.13.5 | Station 0.90 |
|---|---|---|
| **App 0.13.5** | comme avant | l'app ignore l'annonce (une ligne au journal) ; comme avant |
| **App 0.90** | aucune annonce : rien de nouveau ne part | tout |

Rien n'est envoyé sans annonce parce qu'une Station 0.13.5 s'arrête sur un bouton de manette inconnu. Dans l'autre sens aussi : les effets n'arrivent qu'après `Caps`, qu'une app 0.13.5 n'envoie pas. Linux donne une couleur à la manette dès sa création, avant tout jeu ; elle est gardée et part avec la réponse à `Caps`.

**Droits.** Un invité sans les manettes n'envoie ni ne reçoit rien de tout cela. Menu ouvert : doigts levés, rotation arrêtée. Session derrière une autre, droit retiré, appareil parti : pareil, et gâchettes et lumière rendues à la manette. Rendues aussi avant de changer « Manette vue par les jeux » en pleine partie, quand la liaison repart, à la fin de la session et en quittant l'app : le jeu qui les tenait ne les desserrera plus. Un effet encore en route vers la manette d'avant est ignoré. Un mouvement ne compte pas comme une présence ([sessions-inactives.md](sessions-inactives.md)) : une manette posée sur une table mesure toujours quelque chose. Un doigt ou un clic, si.

## Son de la manette

Écrit et essayé sans manette ni jeu (`kynput/src/dualsense_sound.rs`, correctif `0113` ; côté app, `apps/core/src/playstation/dualsense.rs`). **Les Stations Linux et Mac ont de quoi l'envoyer** (plus bas) ; pas encore celle de Windows.

La Station reçoit ce qu'un jeu joue sur la carte son de sa DualSense (48 kHz, quatre voies), par tranches de 10 ms :

| | Ce qui part | Débit |
|---|---|---|
| Vibrations HD (voies 3 et 4) | `Haptics` : 16 bits, stéréo, 3 kHz, comme une PlayStation | 96 kbit/s |
| Haut-parleur (voie 2) | `Speaker` : 48 kHz, 4 bits par échantillon (ADPCM IMA) ; chaque message se lit seul | 192 kbit/s |

- **Silence** : rien ne part. Le haut-parleur ne part que si le jeu y envoie son son : sur une vraie manette aussi, il est muet sinon.
- **Réseau** : des paquets simples, jamais retransmis (`0113-kynet`). Un paquet perdu fait un trou de 10 ms ; quand un son remis à la ligne n'est toujours pas parti après 60 ms, les suivants sont jetés jusqu'à ce qu'il parte. Une ligne pleine d'image ne le fait pas taire : mesuré sur une vraie connexion bridée, avec une image un peu plus lourde que la ligne (20 à 230 Mbit/s), 98 % du son arrive, et le plus long trou est de 60 ms. Après une coupure, rien ne revient d'un coup, et ni le pointeur, ni les touches, ni l'image n'attendent ce son. L'app ne joue pas un paquet arrivé après un plus récent.
- **Une manette sans carte son** (Bluetooth, téléphone, autre marque, et toute app 0.13.5) : la Station tire des vibrations HD une vibration simple. Un jeu qui ne parle qu'à la carte son se sent donc partout. Si le jeu demande lui-même une vibration simple, elle seule part.
- **Dans l'app** : Mac, Windows et Linux ouvrent la carte son de la DualSense branchée en USB quand l'ordinateur annonce qu'il a du son pour elle, et la ferment à la fin de la session. Un invité sans les manettes ne l'ouvre pas ; elle suit ce droit en cours de session. Si le PC est lui-même une Station qui présente une DualSense à ses jeux, Link pour Linux et Link pour Windows la laissent tranquille. C'est la sortie qui sert déjà aux parties PlayStation. L'app dit alors à l'ordinateur ce que la manette sait jouer, et se reprend si le câble est retiré. 20 ms d'avance, 60 au plus.
- **Deux DualSense sur le même appareil** : rien ne dit laquelle est la carte son. Aucune ne joue, plutôt que la mauvaise ; les deux vibrent simplement.
- **Haut-parleur** : l'app l'allume au premier son (`speaker_effect`), au volume que lui donne Linux, et le rend à la fin. Le jeu ne règle pas son volume.
- **« Vibrations » coupées** dans le menu de session de Linux : les vibrations HD se taisent aussi.

**Pas écrit** : le son par Bluetooth ; une carte son de manette sur iPad, Android ou téléviseur LG ; un réglage du volume.

### Station Linux, la manette entière

uhid ne crée que la manette, pas sa carte son. Le noyau a un contrôleur USB virtuel, `vhci_hcd`, présent dans Debian, Ubuntu, Fedora et Arch : une DualSense entière s'y branche, ses quatre interfaces comprises, et Linux prend ses propres pilotes.

**Essayée le 02/01/2027 avec le vrai noyau, dans une machine virtuelle (Ubuntu 24.04, noyau 6.8, WirePlumber 0.4, processeur ARM) ; jamais avec une vraie manette, ni dans un jeu.** Un programme d'essai tenait la place de l'app :

- Linux prend ses propres pilotes (`hid-playstation`, `snd-usb-audio`). Un bouton arrive au jeu en 0,2 à 0,3 ms en médiane, environ 1 ms au pire une fois sur cent ; 500 sur 500.
- La carte à quatre voies apparaît en une demi-seconde, et les niveaux y sont exacts par PipeWire comme par ALSA. Ni la sortie ni le micro par défaut ne bougent.
- Les vibrations HD et le haut-parleur ressortent de kynput sans un paquet perdu, jusque-là : le réseau et l'app n'étaient pas de cet essai.
- Dix minutes de son de suite (le plus long trou : 0,3 s, une fois), vingt branchements sur vingt, redémarrage avec la manette branchée.
- L'aide arrêtée en pleine partie : la manette revient par uhid, avec les touches tenues, moins d'un dixième de seconde après que Linux l'a montrée.

**Une limite du noyau** : retirée à l'instant même où elle arrive, la manette peut rester visible cinq secondes (une fois sur une trentaine de retraits rapides). La suivante se branche quand même.

**Éteinte d'office.** Charger un module du noyau demande les droits d'administrateur. `sudo /usr/lib/kybernow-station/bin/kybernow-station-gamepad on` le charge, maintenant et aux démarrages suivants, et ouvre le socket de l'aide ; `off` rend tout ; `state` dit `on`, `off` ou `missing`. Depuis une fenêtre, la même commande passe par `pkexec`, qui montre la demande de mot de passe du système. Le bouton dans Admin n'est pas écrit.

**Sans elle** (jamais allumée, module absent, aide en panne, système immuable) : uhid, comme avant, sans le son. Si l'aide s'arrête en pleine session, la manette renaît aussitôt par uhid, avec tout ce qui était tenu. Une aide lente ne retient pas les autres manettes : au bout de 300 ms, le branchement continue à part ; sans réponse en 5 secondes, uhid.

**Qui fait quoi.**

1. kynput, avec le compte de l'utilisateur, se connecte à `/run/kybernow-station/gamepad.sock` pour chaque manette PlayStation (correctifs `0113`, `dualsense_usb.rs`, et Linux `0114`).
2. systemd lance l'aide root, `kyber-admin gamepad serve`. Elle vérifie que le compte est celui de la Station, crée une paire de sockets et en donne un bout au noyau.
3. Le noyau parle USB/IP sur ce bout ; l'aide répond comme la manette (`server/gamepad-usb`, sans dépendance). La connexion fermée, la manette se débranche.

**Une manette qui se répète.** Linux jette les rapports tant que son pilote n'a pas fini d'accueillir la manette : une touche tenue dès le branchement, sans plus rien bouger, n'existait pas pour le jeu. L'aide redit donc l'état toutes les 50 ms quand rien ne change, comme une vraie manette le fait sans arrêt ; par uhid, la manette le redit pendant ses deux premières secondes.

**Mise en veille.** Le contrôleur virtuel du noyau la refuse tant qu'une manette y est branchée. systemd arrête donc l'aide juste avant (`Conflicts=sleep.target`) ; une session qui survivrait à la veille retrouve sa manette par uhid. Vérifié en deux fois : la manette part avant la mise en veille, et le noyau accepte alors de s'endormir. Une vraie veille, réveil compris, reste à essayer.

**Sécurité.** Rien n'écoute sur le réseau : une paire de sockets et un socket local, et l'aide n'a pas de réseau (`PrivateNetwork`). Brancher n'importe quel périphérique USB donnerait une clé ou une carte réseau à un programme sans droits : l'aide ne sait présenter qu'une DualSense, et ne reçoit que des rapports de 64 octets. Un message trop grand ou une demande USB hors bornes ferme la connexion.

**Carte son.** Une règle de WirePlumber (`60-kybernow-gamepad.conf`, et `.lua` pour la version 0.4 d'Ubuntu 24.04 et de Debian 12) garde les quatre voies ensemble et met cette carte en dernier, pour que le son de l'ordinateur n'y parte jamais de lui-même. Elle ne vise qu'une DualSense du contrôleur virtuel : ni une vraie, ni un autre appareil passé par ce contrôleur. `on` la pose et relance WirePlumber (le son s'interrompt un instant) ; `off` la retire. Vérifié avec WirePlumber 0.4. **À vérifier** : la même règle avec WirePlumber 0.5 (Fedora, Ubuntu récent), et ce que Proton voit. WirePlumber s'arrête, et tout le son avec lui, s'il ne peut pas lire une règle : `on` la pose toujours lisible par tous.

### Station Mac, la carte son à part

La manette virtuelle de CoreHID reste ; le module son de la Station (`server/macos/audio-driver/KyberNowPad.h`) montre à côté une carte « DualSense Wireless Controller » à quatre voies, avec les identifiants de la vraie. Aucun pilote ni droit de plus : ce module est déjà celui du son et du micro de la Station.

**Écrit, essayé en appelant le module comme le ferait le système ; jamais installé, ni essayé dans un jeu.**

- **Le temps d'une session.** kynput lit une entrée cachée, « KyberNow Manette (retour) » (correctif Mac `0116`) : cette lecture fait apparaître la carte, son arrêt la retire, même si la Station s'arrête d'un coup.
- **Jamais la sortie du Mac** : le module le refuse, et Link ne la prend pas pour une vraie manette.
- **Ouverte et fermée sur un fil à part** : Core Audio peut y mettre du temps, et les autres manettes n'attendent pas. Le son n'est annoncé à l'app qu'une fois la carte ouverte.
- **Une seule carte**, à la première DualSense de la première session : rien n'y dit à quelle manette un jeu s'adresse. Les autres vibrent comme avant.
- **Module d'avant** (Station mise à jour, son pas encore remplacé) : pas de carte, rien d'autre ne change.

**La limite** : macOS n'annonce pas de vibrations pour une manette virtuelle. Un jeu Mac qui ne passe que par GameController ne vibrera pas, carte ou pas. Un jeu qui cherche la carte son de la manette (un jeu Windows lancé sur Mac, par exemple) le pourra peut-être.

**Pourquoi pas une manette USB entière**, comme sous Linux : macOS sait créer un contrôleur USB virtuel (`IOUSBHostControllerInterface`), avec un droit à demander à Apple, mais un projet qui s'en sert dit que les transferts du son n'y passent pas.

## Latence

Les boutons, sticks et gâchettes gardent leur chemin. Les mouvements sont regroupés par 4 ms (la moyenne du gyroscope garde la rotation juste), jamais réessayés, et une manette immobile n'en envoie que dix par seconde.

**Sur le réseau.** Kyber envoie toutes les entrées sur un seul flux QUIC, dans l'ordre : un paquet perdu y retient les suivants. Les mouvements, et le doigt qui glisse sur le pavé, partent donc sur un flux à eux, ouvert au premier (`server/kyber-patches/0099`). Un doigt posé ou levé et le clic du pavé restent avec les touches. Mesuré le 29/12/2026 (`cargo run --release -p kybernow-core --features pyrowave --example touches_et_mouvements`), attente d'une touche en millisecondes, trajet compris, 28 s par cas :

| Aller, pertes | | Médiane | 95 % | 99 % |
|---|---|---|---|---|
| 2 ms, 0 % | sans mouvements | 3,0 | 4,2 | 4,4 |
| | 250 par seconde, flux à part | 3,0 | 4,1 | 4,4 |
| 2 ms, 1 % | sans mouvements | 3,1 | 4,3 | 46,4 |
| | même flux | 3,2 | 4,4 | 13,8 |
| | flux à part | 3,1 | 4,2 | 5,3 |
| 15 ms, 1 % | sans mouvements | 16,5 | 17,2 | 74,1 |
| | même flux | 16,5 | 30,4 | 53,5 |
| | flux à part | 16,5 | 17,2 | 22,6 |

Avec un flux à part, une touche n'attend pas plus qu'avant, et moins quand le réseau perd des paquets : un envoi régulier fait voir la perte plus tôt. C'est un faux réseau sur un ordinateur, pas une vraie liaison.

**Dans l'app.** Mac et Windows relisent les manettes toutes les 4 ms au lieu de 10 quand un ordinateur se sert des mouvements ; les touches y gagnent. Les effets sont joués comme les vibrations, le dernier remplaçant les autres.

## Stations

- **Commun** (`kynput/src/dualsense.rs`, correctif `0098`) : le rapport d'entrée d'une DualSense en USB, ses rapports de fonction, la lecture de ses rapports de sortie. Le calibrage annoncé est neutre : la mesure est exacte pour qui l'applique (Linux, SDL, Steam) comme pour qui l'ignore. L'horloge des capteurs suit celle de l'appareil, pas l'arrivée des paquets.
- **Vibrations** : un rapport de sortie sans drapeau de vibration arrête les moteurs, comme sur une vraie manette ; c'est ainsi que SDL les arrête.
- **Adresse** : Linux refuse deux DualSense de même adresse Bluetooth. Chaque session a son processus, qui compte ses manettes depuis 0 : un nombre tiré au sort par processus sépare celle de l'hôte de celle d'un invité.
- **Linux** (`0016`) : uhid et le pilote `hid-playstation` du noyau. Essayé le 29/12/2026 (Ubuntu 24.04, noyau 6.8, sans réseau) :
  - noyau (`evdev`) : 90 °/s et 1 g relus exacts, pavé à deux doigts, clic, batterie. Entre l'arrivée d'une touche dans la Station et sa lecture par un programme : médiane 0,15 ms, 95 % 0,27 ms sans mouvements ; 0,08 et 0,13 ms avec 250 mouvements par seconde ;
  - SDL 3, par `hidraw` : capteurs, pavé, clic, touches, et le retour jusqu'à l'app de la lumière, d'un effet de gâchette et d'une vibration ;
  - SDL 2 (2.30.0 et 2.32.8) ne voit pas le `hidraw` d'une manette USB virtuelle et passe par `evdev` : touches et vibrations, capteurs avec la 2.32, ni pavé, ni lumière, ni gâchettes. Un jeu qui embarque un vieux SDL en reste là ;
  - la manette annonce maintenant la version HID d'une vraie (1.11). Avec l'ancienne, SDL 2 se trompait d'ordre de boutons : croix arrivait comme carré, déjà en 0.13.5.
- **Mac** (`0021`) : l'aide « KyberNow Manettes » ne change pas ; elle rendait déjà les rapports de sortie. GameController, SDL et Steam lisent les rapports d'une vraie DualSense. **À vérifier** : que GameController donne capteurs et gâchettes pour une manette virtuelle (il n'y annonce pas de vibrations, [station-macos.md](station-macos.md)).
- **Windows** (`0098`) : la DualShock 4 de ViGEmBus reçoit le rapport complet (ViGEmBus 1.17 et après ; plus ancien, le rapport court comme avant), et sa lumière revient. Le pilote oublie un rapport arrivé sans lecture en attente : un bouton, un stick ou un doigt est maintenant réessayé, pendant 3 ms environ. Toutes les manettes partagent un fil : si le pilote se tait, il n'est attendu qu'une fois, jusqu'à ce qu'il reprenne un rapport. Ce qu'il a refusé lui est redonné toutes les 10 ms jusqu'à ce qu'il le prenne : un bouton relâché ne reste pas enfoncé, une manette arrêtée ne tourne plus. Simulé sur un Mac, 400 touches refusées de suite : 2,6 ms d'attente en tout, contre 3,9 s sans cette règle. Un seul mouvement par manette attend dans la file, toujours le dernier. Rien de cela n'a tourné sous Windows.

## Une vraie DualSense sous Windows : à décider

**Essai du 02/01/2027, dans une machine virtuelle seulement ; rien n'est livré ni posé chez personne.** usbip-win2 0.9.8.1, Windows 11 en ARM (26300), démarrage sécurisé actif (`server/gamepad-usb/src/windows.rs`, programme d'essai `examples/essai_windows.rs`) :

- **Pose à notre façon**, sans l'installateur du projet : 22 secondes, sans redémarrage ; le filtre n'est inscrit que sur le concentrateur de notre contrôleur virtuel, aucun autre port USB n'a bougé. Le mode de réception qui provoque l'écran bleu connu n'est jamais demandé.
- **Manette vue entière** : contrôleur de jeu, haut-parleur, micro. 500 touches sur 500 relues, 0,2 ms en médiane ; rapports de sortie et de fonction ; les quatre voies du son arrivent au niveau joué.
- **Branchements** : vingt, trois fois de suite, et une coupure en plein son. Une hibernation, puis un arrêt de Windows, manette branchée et son en cours : propres. **Aucun écran bleu**, en deux passages, le second depuis une machine neuve.
- **Une heure sans s'arrêter**, son et touches ensemble. Le son a eu des trous, jusqu'à 4 secondes : la machine virtuelle se fige par moments (un fil témoin, qui ne fait que se réveiller, s'arrête avec elle). La tenue du son reste à mesurer sur un vrai PC.
- **Sortie son** : Windows prend toute carte qui arrive comme sortie par défaut. L'aide note ce qui était choisi, et le remet aussitôt (`default_sound.rs`) : onze branchements sur onze. Une vraie DualSense, ou la nôtre choisie ensuite à la main, n'est pas concernée.
- **Retrait** : contrôleur, pilote, filtre et traces des manettes branchées partent sans redémarrage. Windows garde la clé du service du pilote, marquée à supprimer, jusqu'au redémarrage suivant ; après lui, l'ordinateur est identique à ce qu'il était. Le pilote se repose sans attendre ce redémarrage.
- **Liaison** : le pilote vient à nous par TCP, sur 127.0.0.1, un port au hasard ouvert le temps d'un branchement ; la connexion doit être celle du système, et connaître un nom tiré au sort.

Reste : un vrai PC (x64, veille ordinaire, tenue du son, jeux). Le programme qui la tiendrait pour kynput (`kybernow-gamepad.exe`) existe ; sans pilote posé par nous, kynput ne le cherche pas et la DualShock 4 reste.

Étude du 29/12/2026, sur documents seulement ; **aucun pilote n'a été installé ni essayé**. Windows n'offre pas de quoi créer une manette sans pilote. Tout le reste est écrit et essayé contre un faux pilote (`kynput/src/dualsense_driver.rs`) ; sans pilote choisi, rien ne change.

| Voie | Licence | Son de la manette | x64 | ARM64 | Signature | Risques |
|---|---|---|---|---|---|---|
| Pilote d'[usbip-win2](https://github.com/vadimgrn/usbip-win2), avec notre serveur USB/IP local | BSD-2 | oui | oui | oui | Microsoft, faite par le projet | noyau ; en 0.9.8.1, son filtre s'attache à tous les concentrateurs USB 3 et un écran bleu est confirmé ; corrections écrites, pas publiées |
| Pilote à nous, en mode utilisateur (UMDF2) | la nôtre | non | oui | non | certificat ordinaire | fenêtre de confiance à l'installation ; un pilote voisin est refusé par BattlEye |
| Pilote à nous, en mode noyau | la nôtre | oui | oui | oui | Microsoft, avec certificat EV | coût, délais, écrans bleus à notre charge |
| ViGEmBus | BSD-3 | non | oui | oui | déjà signé | dépôt archivé ; DualShock 4 seulement |

ViGEmBus reste dans tous les cas, et le choix « Xbox » ramène en arrière. Aucun pilote ne doit être promis pour les jeux en ligne : deux jeux refusent de démarrer avec un pilote voisin, et les éditeurs d'anti-triche ne publient pas de règle.

## Reste à essayer

**Son de la manette, Station Mac** : module son installé, une session avec une DualSense ; la carte apparaît dans Configuration audio et MIDI, la sortie du Mac ne change pas, elle disparaît à la fin. Puis un jeu qui s'en sert.

**Son de la manette, Station Linux** (`kybernow-station-gamepad on`) : une distribution à WirePlumber 0.5 (Fedora), une vraie mise en veille et son réveil. Puis avec une vraie DualSense branchée en USB sur un Mac, un PC ou un Linux : vibrations fines et haut-parleur dans un jeu qui s'en sert, câble retiré en pleine partie, une heure de suite.


Avec une vraie DualSense. Rien n'a été essayé ainsi, Steam compris. Commencer par la Station Linux ou Mac, en USB puis en Bluetooth ; ensuite la Station Windows, avec « DualSense » choisi (gyroscope, pavé et lumière, sans les gâchettes). Les gestes 1 à 5 se voient dans Steam, « Tester la manette ».

1. Appuyer sur chaque bouton : le bon s'allume, croix est croix.
2. Tourner la manette, puis la poser : l'image suit, puis s'arrête.
3. Glisser un doigt, puis deux ; lever, reposer ailleurs : les points suivent, sans revenir à l'ancienne place.
4. Cliquer le pavé : c'est le pavé qui répond, pas Create.
5. Regarder la batterie : à peu près celle de la manette.
6. Presser R2 dans un jeu à gâchettes adaptatives : elle durcit, la lumière change.
7. Ouvrir le menu de session en tournant la manette : le jeu ne bouge plus.
8. Quitter l'app (iPhone, iPad, Apple TV, Android), revenir : gâchettes et lumière se relâchent, puis reviennent ; rien ne tourne entre-temps.
9. Choisir « Xbox », puis « Auto », en pleine partie : les icônes du jeu changent, la manette répond toujours.
10. Éteindre la manette, la rallumer : tout remarche.
11. Quitter la session : gâchettes souples, lumière d'origine.
12. Inviter quelqu'un qui a aussi une DualSense, Station Linux : les deux manettes répondent.
13. Mélanger une app 0.13.5 et une Station 0.90, puis l'inverse : boutons et vibrations comme avant.
14. Téléviseur LG : lire dans le journal ce que la manette y donne.
