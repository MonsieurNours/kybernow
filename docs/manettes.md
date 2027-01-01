# Manettes : un stick qui bouge tout seul

[English](manettes.en.md) · Français

Fonction de la 0.90 : la page « Manettes » montre un stick qui dérive et le corrige, sans rien demander d'autre que de le lâcher. **Le calcul, la mesure et la garde par manette sont dans le cœur ([`pad_zone.rs`](../apps/core/src/input/pad_zone.rs)). La page est écrite pour Android (télé, téléphone et tablette), le Mac, l'iPhone et l'iPad, l'Apple TV, Linux et LG ; les autres apps suivent. Sur une app qui ne l'a pas, rien ne change.** Dessin validé par l'auteur, dans les maquettes : scène « Manettes » à la télé, « Manettes » dans les réglages de l'app au bureau et au téléphone. Voir aussi [latence-manettes.md](latence-manettes.md) et [dualsense.md](dualsense.md).

## Ce que la personne vit

1. Page « Manettes » : sa manette, en direct. Un cadran montre la vraie position de chaque stick. Un stick qui dérive a son point hors du centre, et la page propose « Corriger ce stick ».
2. « Lâchez les sticks », deux secondes.
3. Un cercle apparaît autour du centre : ce qui bouge dedans ne compte plus. Une barre permet de l'ajuster, « Remettre comme avant » l'efface.

La page ne propose rien d'elle-même pendant une session. Le mot « zone morte » vient en second, pour qui le connaît.

## Règles, dans le cœur

**La zone.**
- Ronde, une par stick, de 0 à 40 % de la course, au pour cent près. 0 : rien ne change, à l'octet près.
- Dans la zone, le jeu reçoit le centre exact. Au-delà, la course est remise à l'échelle dans la même direction : `(r − zone) / (1 − zone)`. Elle repart donc de zéro au bord, sans saut, et atteint toujours le bout.
- Au bout de la course et dans les coins (`r ≥ 1`), la valeur est celle de la manette.
- Une zone suppose les deux axes d'un stick : un axe qui change peut faire partir les deux.
- **Gâchettes** : le même calcul sur un seul axe, seulement si leur repos n'est pas à zéro.

**La mesure.** Deux secondes. La première demi-seconde ne compte pas : le stick revient. Ensuite :

| Ce que fait le stick | Réponse |
|---|---|
| s'écarte de sa position moyenne de plus de 6 % de la course | on le tient : la mesure recommence toute seule |
| se pose à plus de 40 % du centre | il est usé : aucune zone n'est posée |
| se pose ailleurs | zone = le point le plus loin du centre, plus 3 %, arrondi au-dessus |

Un stick usé ne se repose pas toujours au même endroit. Tant que la page de réglage est ouverte sur lui, un stick lâché hors de son cercle depuis une seconde agrandit donc la zone, et la page le dit. Depuis la liste, rien ne grandit. « Lâché » : il est arrivé là d'un coup, comme ramené par son ressort. Amené doucement, ou posé à plus de 15 points du cercle, il est tenu : rien ne grandit.

Poussé à plus de 80 % du centre, un stick est tenu, jamais « usé » : aucun ressort ne le laisse là.

**Proposer.** Sur la page seulement, si le stick reste immobile une seconde et demie à plus de 8 % du centre. La proposition reste tant qu'il ne s'est pas reposé au centre : le stick sert aussi à aller jusqu'au bouton. En dessous de 8 %, « Régler les sticks » ouvre la même page : elle dit « Il revient bien au centre », et on peut mesurer quand même, ou revenir sur un réglage.

**Pendant la mesure et le réglage**, pousser le stick ne fait plus passer d'un bouton à l'autre : on l'essaie. La croix et la télécommande, si.

**Où elle s'applique.** Une fois, à l'entrée du cœur, pour les jeux de l'ordinateur et les consoles. La manette en souris et les menus que l'app calcule elle-même doivent demander la même valeur corrigée au cœur. Le cadran, lui, lit la valeur brute.

**Jamais deux fois.**
- Android ajoute la zone que la manette déclare (`flat`), axe par axe. Avec une zone à nous sur ce stick, elle est ignorée ; sans elle, rien ne change en jeu. **Page ouverte, l'app donne toujours la valeur brute, zone posée ou non** : sinon une dérive de 8 % sous un `flat` de 10 % se mesurerait à zéro, puis reviendrait en jeu une fois `flat` écarté.
- La manette dessinée à l'écran du téléphone a déjà la sienne : elle n'est ni mesurée ni corrigée.
- Une session passe d'un appareil à l'autre sans la zone : elle appartient à la manette, sur cet appareil.

**Délai.** Les boutons ne passent pas par ce calcul. Mesuré sur un Mac à puce Apple, de l'entrée du cœur à la file d'envoi, neuf séries chacun, valeur médiane (de la plus basse à la plus haute) :

| | Avant | Après, sans zone | Après, zone de 18 % |
|---|---|---|---|
| Un bouton | 201 ns (194 à 208) | 207 ns (196 à 210) | 206 ns (194 à 209) |
| Un axe | 115 ns (109 à 119) | 125 ns (115 à 129) | 211 ns (202 à 217) |

Les boutons : aucun écart qui sorte du bruit de la mesure. Un axe sans zone coûte environ 10 ns de plus, soit un cent-millième de milliseconde, et il n'attend rien de plus : les axes partent toujours par tranches de 4 ms. La mesure ne compte ni la manette, ni le système, ni le réseau. Pour la refaire : essai `delai_des_manettes`, dans `apps/core/src/gamepads/mod.rs`.

## Avec la zone d'un jeu

Beaucoup de jeux ont déjà leur zone morte. Microsoft conseille 24 % à gauche et 26,5 % à droite pour une manette Xbox ; d'autres jeux prennent 10 %, ou laissent choisir. **Les deux s'ajoutent en partie** : le jeu applique la sienne à la valeur déjà corrigée. Avec notre zone `z` et celle du jeu `g`, le mouvement commence quand le stick est à `z + g × (1 − z)` du centre.

| Notre zone | Jeu à 10 % | Jeu à 24 % |
|---|---|---|
| aucune | 10 % | 24 % |
| 8 % | 17 % | 30 % |
| 12 % | 21 % | 33 % |
| 18 % | 26 % | 38 % |
| 25 % | 33 % | 43 % |

**Ce qui ne change pas** : aucun saut de plus, la direction, et le bout de la course, toujours atteint. Le jeu reste jouable normalement.

**Ce qui change** : il faut pousser le stick plus loin avant que le jeu réagisse, et la course utile est un peu plus courte. À 18 % dans un jeu à 24 %, c'est 14 points de plus, et cela se sent en visant.

**Quand le réglage ne sert pas.** Un jeu dont la zone est plus grande que la dérive la cache déjà : une dérive de 14 % ne se voit pas dans un jeu à 24 %. Le réglage sert aux jeux dont la zone est petite, aux menus et au bureau. Si un jeu laisse choisir sa zone, la baisser compense l'addition.

KyberNow ne sait pas quelle zone a le jeu : il ne peut ni la lire ni la déduire. La mesure prend donc la plus petite zone qui calme le stick, et la barre permet de la réduire.

## Ce qui est gardé

Par manette, sur cet appareil : marque, modèle, et numéro quand le système le donne. Le numéro d'une manette sans fil est une adresse Bluetooth : seule son empreinte est gardée. Une manette sans numéro ne prend jamais la zone d'une autre qui en a un.

| Appareil | Numéro | Deux manettes du même modèle |
|---|---|---|
| Mac, Windows, Linux, LG (SDL) | quand le pilote le lit (DualSense, DualShock 4, Switch Pro) | chacune la sienne |
| Android | le `descriptor`, quand il vient d'un numéro ; sinon il ne contient que la marque, le modèle et un rang, et l'app l'écarte (`PadNumber`) | chacune la sienne avec un numéro ; sinon la même, et la page le dit |
| iPhone, iPad, Apple TV | aucun : GameController ne le donne pas | la même pour toutes, et la page le dit |

La zone suit la manette quand on la rebranche, en USB comme en Bluetooth si le numéro est le même, et quel que soit le choix « Auto, DualSense, Xbox », qui ne change que ce que voient les jeux.

## Textes

| Où | Français | English |
|---|---|---|
| Proposition | « Le stick gauche bouge tout seul. » ; « Le stick droit bouge tout seul. » | “The left stick moves on its own.” ; “The right stick moves on its own.” |
| Dessous, stick gauche | « Personne n'y touche, et il n'est pas au centre. Dans un jeu, votre personnage peut avancer sans vous. » | “Nobody is touching it, and it isn't centred. In a game, your character may walk without you.” |
| Dessous, stick droit | « Personne n'y touche, et il n'est pas au centre. Dans un jeu, la vue peut tourner sans vous. » | “Nobody is touching it, and it isn't centred. In a game, the view may turn without you.” |
| Gâchette | « La gâchette {L2} reste un peu enfoncée. » | “The {L2} trigger stays slightly pressed.” |
| Bouton | « Corriger ce stick » ; « Corriger cette gâchette » | “Fix this stick” ; “Fix this trigger” |
| Mesure | « Lâchez les sticks » ; « N'y touchez plus. Encore une seconde. » ; « Annuler » | “Let go of the sticks” ; “Don't touch them. One more second.” ; “Cancel” |
| Réussie | « Le stick gauche est corrigé » ; « Ce qui bouge dans le cercle ne compte plus. Au-delà, le stick garde toute sa course. » | “The left stick is fixed” ; “Whatever moves inside the circle no longer counts. Beyond it, the stick keeps its full range.” |
| Barre | « Taille du cercle » ; « ou « zone morte » » ; « {18} % » | “Circle size” ; “or “dead zone”” ; “{18}%” |
| Conseil | « Essayez : bougez le stick, lâchez-le. Le point doit revenir au centre. » | “Try it: move the stick, then let go. The dot should come back to the centre.” |
| Agrandie | « Il s'est posé un peu plus loin : le cercle a grandi. » | “It settled a little further out: the circle has grown.” |
| Boutons | « Terminé » ; « Refaire la mesure » ; « Mesurer quand même » ; « Remettre comme avant » | “Done” ; “Measure again” ; “Measure anyway” ; “Put it back as it was” |
| Stick sain | « Il revient bien au centre. Rien à corriger. » | “It comes back to the centre. Nothing to fix.” |
| Tenu | « Le stick a bougé pendant la mesure » ; « Lâchez les sticks. La mesure reprend toute seule. » | “The stick moved while measuring” ; “Let go of the sticks. Measuring starts again by itself.” |
| Usé | « Ce stick est usé » ; « Au repos, il s'arrête trop loin du centre pour qu'un réglage suffise. Il faut réparer la manette, ou en changer. » | “This stick is worn out” ; “At rest, it stops too far from the centre for a setting to be enough. The controller needs repairing, or replacing.” |
| Portée, avec numéro | « Gardé pour cette manette, sur {cette télé, ce Mac, cet iPhone…}. » | “Kept for this controller, on {this TV, this Mac, this iPhone…}.” |
| Portée, sans numéro | « Vaut pour toutes vos manettes « {DualSense} » sur {cet iPhone}. » | “Applies to all your “{DualSense}” controllers on {this iPhone}.” |

« Remettre comme avant » agit tout de suite, sans demander : la mesure se refait en deux secondes.

## Accessibilité

- Le cadran se lit : « Stick gauche, 14 % du centre, à droite », puis « au centre ». Il ne s'annonce pas à chaque mouvement.
- La barre se règle au clavier, à la croix de la manette et au lecteur d'écran, par pas de 1 %.
- L'orange de la dérive n'est jamais seul : le point est entouré d'un anneau, et la phrase le dit.
- Mouvement réduit : l'anneau des deux secondes avance par quarts.

## Ce qu'une app doit faire

1. Au départ : `pad_zone::global().load(texte gardé)`.
2. À chaque branchement, avant le premier axe : `identify(id, PadIdentity::new(marque, modèle, numéro))` ; au débranchement, `forget(id)`. Mac et Windows : déjà fait par le lecteur du cœur.
3. Donner au cœur la valeur **brute** de la manette, sans autre zone sur un stick qui a la nôtre.
4. Menus de l'app et manette en souris : `stick(id, …)` donne la valeur corrigée. À vérifier dans chaque app qui calcule la souris elle-même : Android (`PadMouse`), Linux et LG (`mouse_input`, qui lit aujourd'hui la valeur de la manette).
5. La page : `Gamepads::page_open(id)`, puis `page_tick(position brute)` à chaque image, même quand rien ne bouge, mais jamais avant la première position reçue de cette manette : un zéro supposé se mesurerait comme un stick sain. Une position par manette : une autre qui bouge n'efface pas la sienne. Le cœur propose, mesure, pose la zone et l'agrandit ; `Shown` dit quoi montrer (`packed()` pour les ponts), et `changed` quand garder `json()`. `page_adjust` dit quel stick se règle ; `page_measure`, `page_cancel`, `set_zone` pour les boutons et la barre, `page_close` en partant.
6. L'app n'est plus devant (autre app, volet, fenêtre en arrière-plan) : annuler la mesure et oublier la position, puis attendre un nouveau mouvement. Le système n'envoie plus rien, et un stick penché passerait pour un stick immobile et décalé.
7. Le réglage reste sur l'appareil : ni compte, ni transfert vers un autre.

Mac, iPhone et iPad : `KyberKit/PadSticks.swift` et `Cristal/ReglagesManettes.swift`, par le pont Apple ([coeur-apple.md](coeur-apple.md)). Au téléphone, un écran à la fois (`RgPadsHand`) ; couché, le cadran passe à côté du texte. iPhone et iPad lisent leurs manettes par `GamepadBridge` : au retour dans l'app, la page attend que le stick ait bougé. Sur Mac, hors session, le lecteur du cœur tourne tant que la page est ouverte, et relit la position des sticks : SDL ne dit pas celle d'un stick décalé auquel personne n'a touché.

Windows : page `Gamepads.svelte`, règle `src/sticks.rs`, fil `src/ui/sticks.rs`. L'app passée derrière, la mesure est oubliée et la position relue au retour.

Android : `model/StickZones.kt` et `ui/gamepads/StickPage.kt`. Une manette dont le numéro change d'une liaison à l'autre se mesure de nouveau ; elle ne prend jamais la zone d'une autre.

## Essais

Écrits, dans le cœur : calcul, mesure, stick tenu ou usé, cercle qui grandit, zone d'un jeu, deux manettes du même modèle avec et sans numéro, rebranchement, réglage abîmé, valeur corrigée une seule fois vers l'ordinateur et vers une console, « Xbox » choisi.

Écrits, sur Android : proposer, mesurer, régler et remettre à la télécommande ; mesure annulée ; réglage gardé, relu, la manette à une autre place ; manette à l'écran ignorée ; une seule zone pour la manette en souris.

Linux et LG : la page et son parcours dans `apps/ui-common` (`vues/manettes.rs`, `appli/manettes.rs`), le lien avec le cœur dans `sticks.rs`, le même pour les deux. SDL tait un stick qui ne bouge pas : sa position se demande (`Pads::position`), et rien n'est mesuré avant la première. App de côté ou appareil en veille, SDL ne suit plus les sticks : la mesure s'arrête, et attend au retour que le stick ait bougé. Les menus et la manette en souris reçoivent la valeur corrigée (`Pads::corrected`), sans la zone fixe du pointeur ; le jeu reçoit la valeur brute, que le cœur corrige une fois. Le réglage est écrit une seconde après le dernier pas de la barre. Essayé à la télécommande, sans vraie manette.

Apple TV : `Cristal/SticksTV.swift`. tvOS déplace lui-même le focus avec le stick ; pendant le réglage, les autres boutons ne le prennent pas tant que le stick est poussé. Un coup très bref peut encore changer de bouton : à voir avec une vraie manette.

Restent, avec les autres pages : les menus et la souris de chaque app.

- **Par l'auteur** : sa manette qui dérive, sur sa Shield.
