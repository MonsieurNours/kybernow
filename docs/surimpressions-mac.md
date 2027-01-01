# Les surfaces d'une session sur Mac

[English](surimpressions-mac.en.md)

Le 29/12/2026, un écran 4K à 160 Hz s'est bloqué pendant une session. La cause n'est pas prouvée sur cet écran. Le cas qui y ressemble trait pour trait est connu ailleurs, sur le même macOS et un écran du même genre : une vue SwiftUI **qui change** au-dessus d'une couche Metal, en plein écran à cadence variable, bloque le pilote d'écran. La même vue immobile ne bloque rien, le flou n'y est pour rien. Notre écran s'est figé pendant qu'une vue SwiftUI s'animait.

**Principe.** macOS ne doit voir qu'une couche : celle du bloc de cristal, puis celle de la vidéo. Les étapes de la connexion, un échec, la fin, la barre, les panneaux et les avis sont tracés dans la même passe Metal. De la connexion à la fin, aucune vue SwiftUI ne change au-dessus d'elle.

## Comment

1. Les vues SwiftUI restent dans la fenêtre, dans une enveloppe (`PaintVeil`) qui détache leurs couches : macOS ne les reçoit plus, alors qu'à l'opacité 0 il les recevrait encore. Clics, clavier et VoiceOver s'adressent à elles.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) peint la vue dans une texture quand elle change : une demande, puis un quart de seconde sans rien de neuf, et il s'arrête ; un dernier regard une demi-seconde plus tard.
3. Avis, cartes, chiffres gardés à l'écran et raccourcis se trouvent d'après ce qui se voit dans la vue : une surface nouvelle passe d'elle-même dans l'image. Le bouton flottant et les consoles prennent le même chemin.
4. `VideoRenderer` pose la texture au pixel près, avec l'image de la vidéo. Le front à 45°, son trait de lumière et le flou des maquettes (26 points) sont calculés dans cette passe.
5. Le pointeur de l'ordinateur, en mode jeu, est posé à sa dernière place connue avec chaque image. Au départ d'une session, l'image du bloc s'efface dans la vidéo : sa couche attend au-dessus, le temps que deux images la portent, puis s'en va.
6. Tant que le bloc est là (connexion, plongée, échec, fin), c'est lui qui porte les textes. Il se dessine au plus à 1 920 pixels de large : sur Mac, son image est agrandie dans une surface à la définition de l'écran, puis les textes s'y posent au pixel près (`OverlayTop`, `CrystalBlock.setTop`). L'iPhone et l'Apple TV, qui partagent ce bloc, gardent leur chemin d'avant.
7. D'une page à l'autre, le fondu des maquettes (180 ms) est fait par la puce graphique. La vue dit elle-même quelle page elle vient de dessiner (`StagePageKey`) : jamais l'ancien texte sous le nouveau nom.
8. Une connexion qui se coupe ou qui reprend en session garde la dernière image de la vidéo, et c'est elle qui porte la fenêtre ou la capsule. Le nouveau flux ne prend la couche qu'à sa première image : d'ici là, l'ancien rendu continue de tracer.
9. La vidéo mène. L'image affichée n'est redessinée que si la vidéo n'en a pas donné depuis un soixantième de seconde.

Allumé d'office dès qu'un écran de la session est à cadence variable, éteint ailleurs ; une fenêtre qui change d'écran suit. Un repli sans ligne dans les réglages : `defaults write <app> surfacesPeintes -bool NO` rend l'ancien affichage et l'ancien ordre du plein écran, `YES` trace sur tous les écrans, `defaults delete <app> surfacesPeintes` rend le choix à l'écran. Au lancement, `-surfacesPeintes YES` vaut pour cette fois. Le journal dit au départ de chaque session lequel sert, sur quel écran et à quelle cadence. Si le bloc ne peut pas se dessiner (pas de Metal) ou si l'image s'arrête (écran bloqué), la vue de cet écran se montre de nouveau ; le bouton flottant reste dans l'image du sien.

## Présenter l'image

Chaque image part dès qu'elle est prête (`present`, sans heure ni durée minimale), avec trois tampons au plus ; une image plus récente remplace celle qui attend. C'est ce qu'Apple conseille sur un écran à cadence variable pour le moindre retard. Un écart fixe (`present(afterMinimumDuration:)`) lisserait la cadence, mais retiendrait des images : écarté.

La synchronisation reste allumée en plein écran sur un écran à cadence variable, même si le réglage l'éteint : l'écran attend l'image, elle n'attend donc rien. Seule une image arrivée moins d'un balayage après la précédente (6,25 ms à 160 Hz) patiente jusqu'à sa fin. Éteinte, elle envoie des images hors du pas de l'écran, ce que macOS note « Invalid actual_host_time ». Le journal dit l'état appliqué. Dans une fenêtre et sur un écran fixe, le réglage vaut tel quel.

Le pointeur de l'ordinateur part avec les images de la vidéo. Seul, il ne fait redessiner l'image que si la vidéo se tait depuis une fois et demie son rythme : sinon l'écran variable recevrait des images serrées, puis espacées.

## Le plein écran dès le clic

Les textes étant dans l'image, la fenêtre passe en plein écran dès le clic, comme sur un écran fixe, et la plongée est celle des maquettes. À la fin, l'image se referme dans le bloc en plein écran, puis la fenêtre en sort. Les consoles font de même.

Si l'écran n'affiche plus rien pendant deux secondes alors que le bloc lui envoie des images (connexion, échec, fin), le bloc s'arrête, la fenêtre sort du plein écran, puis il reprend dans la fenêtre. La connexion, elle, continue. La page le dit en une phrase, avec un bouton pour revenir en plein écran. Jamais quand l'écran dort, que le Mac est verrouillé ou que la fenêtre est cachée : ce sont les règles de la vidéo.

## Le repli : l'ancien dessin

Avec `surfacesPeintes` à `NO`, sur un écran à cadence variable, le plein écran n'est que pour l'image : la connexion se fait dans la fenêtre, qui passe en plein écran à la première image, avant la plongée. À la fin, elle en sort d'abord, la dernière image immobile et seule, puis l'image se referme dans le bloc. En session, presque rien ne change tout seul au-dessus de la vidéo. Restent les avis brefs et le rappel des raccourcis, qui paraissent et s'en vont. Les mesures s'arrêtent à l'ouverture de la barre et repartent une fois tout fermé, les chiffres gardés à l'écran se taisent, comptes à rebours, durée d'enregistrement et niveau du micro se figent. Ce qui suit un clic change encore, et une surface s'ouvre et se ferme en fondu.

## Mesures (M4 Max, hors écran, 3840 × 2160)

| | Coût |
|---|---|
| Aucune surface ouverte | rien : ni peinture, ni passe de plus |
| Barre et statistiques ouvertes, à chaque image | + 0,16 ms de puce graphique, dont 0,1 pour le flou |
| Pendant l'ouverture | + 0,20 ms |
| Une seconde de mesures, statistiques ouvertes | 7 ms de fil principal en tout, par tranches de 1,6 ms au plus |
| Ouverture : tout peindre | 11 ms, par tranches de 4,3 ms au plus ; la surface paraît ensuite |
| Attente de la souris, statistiques ouvertes, 1 000 envois par seconde | médiane 0,01 ms, 99 % sous 2,1 ms ; ancien affichage : 0,01 et jusqu’à 1,6, selon la charge du Mac |
| Rien de neuf | 0,2 ms par relevé, quatre relevés |

Le bloc avec ses textes (3 024 × 1 700) : 0,86 ms de puce graphique par image, 0,60 sans eux. Pendant la connexion, le peintre relève la page 60 fois par seconde, 1 à 2 ms de fil principal à chaque fois. Un échec ou la fin, une fois peints, ne coûtent plus rien.

Temps de processeur, code optimisé, Mac pas tout à fait au repos. Entre deux tranches, la souris et le clavier passent. `LayerScan` repère ce qui a changé sans rien dessiner : SwiftUI remplace le contenu d’une couche au lieu de le modifier. Ses textes font exception : une fois la vue détachée de la fenêtre, leur couche n’a plus de contenu à comparer. Le relevé garde donc une empreinte de chacun, relue sans cesse pour ceux qui viennent de changer, et à tour de rôle pour les autres. Cinquante changements au hasard donnent la même image qu’une peinture entière, à un pixel de bord près.

## Pas encore fait

- Encore au-dessus de la vidéo : la couche du bloc pendant les premières images du fondu, la question de macOS à la fin d'un prêt, et ce que macOS pose lui-même.
- L'accueil mis en plein écran par la personne elle-même : ses vues SwiftUI restent au-dessus du bloc.
- La session prise par un autre appareil : la vue SwiftUI se montre, sans aucune couche Metal dessous.
- L'arrivée des éléments d'un panneau, l'un après l'autre, pendant l'ouverture.
- Les infobulles sont des fenêtres de macOS, qui feraient composer l'image : retirées quand ce tracé est allumé, leur texte reste au lecteur d'écran. À tracer dans l'image.
- Sur écran : tout cela reste à voir. Clics, lecteur d’écran et conduite sans souris sont vérifiés, dans une fenêtre hors des écrans.

Les filtres de SwiftUI (flou, teinte) ne se dessinent pas dans une texture : l'image floue de la fin d'un emprunt est préparée d'avance.

Essais : `apps/macos/tests/peintre` (le peintre seul, à chaque PR), `apps/macos/tests/peinture` (la vraie interface, hors écran, app construite d'abord ; `KYBERNOW_STAGE=1` : la connexion, la plongée, l'échec et la fin seulement), `apps/macos/tests/surimpression` (sur écran, avec l'accord de son utilisateur ; `suite.sh` joue `temoin` à 60 puis 160 images par seconde, `integree` et `transparente`, les deux derniers 20 s (`--immediat` : image non synchronisée, arrêt au premier signe), avec l'enveloppe de l'app).
