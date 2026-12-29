# Manettes : un stick qui bouge tout seul

[English](manettes.en.md) · Français

Fonction de la 0.90 : la page « Manettes » montre un stick qui dérive et le corrige, sans rien demander d'autre que de le lâcher. **Règles et textes écrits, dessin proposé, rien de codé.** Voir aussi [latence-manettes.md](latence-manettes.md) et [dualsense.md](dualsense.md).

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

Un stick usé ne se repose pas toujours au même endroit. Tant que la page est ouverte, un stick lâché hors de son cercle depuis une seconde agrandit donc la zone, et la page le dit.

**Proposer.** Sur la page seulement, si le stick reste immobile une seconde et demie à plus de 8 % du centre. En dessous, la page dit « Il revient bien au centre » : on peut mesurer quand même.

**Où elle s'applique.** Une fois, à l'entrée du cœur : les jeux de l'ordinateur, les consoles, la manette en souris et les menus de l'app lisent la même valeur corrigée. Le cadran, lui, lit la valeur brute.

**Jamais deux fois.**
- Android ajoute la zone que la manette déclare (`flat`), axe par axe. Avec une zone à nous sur ce stick, elle est ignorée ; sans elle, rien ne change.
- La manette dessinée à l'écran du téléphone a déjà la sienne : elle n'est ni mesurée ni corrigée.
- Une session passe d'un appareil à l'autre sans la zone : elle appartient à la manette, sur cet appareil.

**Boutons.** Ils ne passent pas par ce calcul. Leur délai est mesuré avant et après.

## Ce qui est gardé

Par manette, sur cet appareil : marque, modèle, et numéro quand le système le donne.

| Appareil | Numéro | Deux manettes du même modèle |
|---|---|---|
| Mac, Windows, Linux, LG (SDL) | quand le pilote le lit (DualSense, DualShock 4, Switch Pro) | chacune la sienne |
| Android | identifiant du système (`descriptor`), à vérifier sur deux manettes du même modèle | chacune la sienne, sinon la même |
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
| Mesure | « Lâchez les sticks » ; « Posez la manette. Encore une seconde. » ; « Annuler » | “Let go of the sticks” ; “Put the controller down. One more second.” ; “Cancel” |
| Réussie | « Le stick gauche est corrigé » ; « Ce qui bouge dans le cercle ne compte plus. Au-delà, le stick garde toute sa course. » | “The left stick is fixed” ; “Whatever moves inside the circle no longer counts. Beyond it, the stick keeps its full range.” |
| Barre | « Taille du cercle » ; « ou « zone morte » » ; « {18} % » | “Circle size” ; “or “dead zone”” ; “{18}%” |
| Conseil | « Essayez : bougez le stick, lâchez-le. Le point doit revenir au centre. » | “Try it: move the stick, then let go. The dot should come back to the centre.” |
| Agrandie | « Il s'est posé un peu plus loin : le cercle a grandi. » | “It settled a little further out: the circle has grown.” |
| Boutons | « Terminé » ; « Refaire la mesure » ; « Mesurer quand même » ; « Remettre comme avant » | “Done” ; “Measure again” ; “Measure anyway” ; “Put it back as it was” |
| Stick sain | « Il revient bien au centre. Rien à corriger. » | “It comes back to the centre. Nothing to fix.” |
| Tenu | « Le stick a bougé pendant la mesure » ; « Posez la manette, sans toucher aux sticks. La mesure reprend toute seule. » | “The stick moved while measuring” ; “Put the controller down without touching the sticks. Measuring starts again by itself.” |
| Usé | « Ce stick est usé » ; « Au repos, il s'arrête trop loin du centre pour qu'un réglage suffise. Il faut réparer la manette, ou en changer. » | “This stick is worn out” ; “At rest, it stops too far from the centre for a setting to be enough. The controller needs repairing, or replacing.” |
| Portée, avec numéro | « Gardé pour cette manette, sur {cette télé, ce Mac, cet iPhone…}. » | “Kept for this controller, on {this TV, this Mac, this iPhone…}.” |
| Portée, sans numéro | « Vaut pour toutes vos {DualSense} sur {cet iPhone}. » | “Applies to all your {DualSense} controllers on {this iPhone}.” |

« Remettre comme avant » agit tout de suite, sans demander : la mesure se refait en deux secondes.

## Accessibilité

- Le cadran se lit : « Stick gauche, 14 % du centre, à droite », puis « au centre ». Il ne s'annonce pas à chaque mouvement.
- La barre se règle au clavier, à la croix de la manette et au lecteur d'écran, par pas de 1 %.
- L'orange de la dérive n'est jamais seul : le point est entouré d'un anneau, et la phrase le dit.
- Mouvement réduit : l'anneau des deux secondes avance par quarts.

## Essais prévus

- **Calcul** : zone ronde dans toutes les directions, sans saut au bord, bout de course atteint, 0 % identique à l'octet, bornes, gâchettes.
- **Mesure** : dérive nette, stick sain, stick tenu, stick usé, stick qui se pose ailleurs, annulation.
- **Manettes** : rebranchée, deux du même modèle avec et sans numéro, DualSense complète, « Auto », « DualSense » et « Xbox », zone d'Android jamais comptée deux fois, manette à l'écran ignorée.
- **Partout la même valeur** : ordinateur, console, manette en souris, menus.
- **Délai des boutons**, avant et après.
- **Par l'auteur** : sa manette qui dérive, sur sa Shield.
