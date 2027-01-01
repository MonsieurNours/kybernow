# Les surfaces d'une session sur Mac

[English](surimpressions-mac.en.md)

Le 29/12/2026, un écran 4K à 160 Hz s'est bloqué pendant une session. La cause n'est pas prouvée sur cet écran. Le cas qui y ressemble trait pour trait est connu ailleurs, sur le même macOS et un écran du même genre : une vue SwiftUI **qui change** au-dessus d'une couche Metal, en plein écran à cadence variable, bloque le pilote d'écran. La même vue immobile ne bloque rien, le flou n'y est pour rien. Notre écran s'est figé pendant qu'une vue SwiftUI s'animait.

**Principe.** macOS ne doit voir qu'une couche, celle de la vidéo. La barre, les panneaux et les avis sont tracés dans la même passe Metal.

## Comment

1. Les vues SwiftUI restent dans la fenêtre, dans une enveloppe (`PaintVeil`) qui détache leurs couches : macOS ne les reçoit plus, alors qu'à l'opacité 0 il les recevrait encore. Clics, clavier et VoiceOver s'adressent à elles.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) peint la vue dans une texture quand elle change : une demande, puis un quart de seconde sans rien de neuf, et il s'arrête ; un dernier regard une demi-seconde plus tard.
3. Avis, cartes, chiffres gardés à l'écran et raccourcis se trouvent d'après ce qui se voit dans la vue : une surface nouvelle passe d'elle-même dans l'image. Le bouton flottant et les consoles prennent le même chemin.
4. `VideoRenderer` pose la texture au pixel près, avec l'image de la vidéo. Le front à 45°, son trait de lumière et le flou des maquettes (26 points) sont calculés dans cette passe.
5. Le pointeur de l'ordinateur, en mode jeu, est posé à sa dernière place connue avec chaque image. Au départ d'une session, l'image du bloc s'efface dans la vidéo : sa couche attend au-dessus, le temps que deux images la portent, puis s'en va.
6. La vidéo mène. L'image affichée n'est redessinée que si la vidéo n'en a pas donné depuis un soixantième de seconde.

Éteint d'office tant que l'essai sur écran n'a pas eu lieu. Un secours sans ligne dans les réglages, lu au départ d'une session : `defaults write <app> surfacesPeintes -bool YES` l'allume, `NO` rend l'ancien affichage. Au lancement, `-surfacesPeintes YES` vaut pour cette fois. Le journal dit au départ de chaque session lequel sert, sur quel écran et à quelle cadence. Si l'image s'arrête (écran bloqué), la vue de cet écran se montre de nouveau ; le bouton flottant reste dans l'image du sien.

## Présenter l'image

Chaque image part dès qu'elle est prête (`present`, sans heure ni durée minimale), avec trois tampons au plus ; une image plus récente remplace celle qui attend. C'est ce qu'Apple conseille sur un écran à cadence variable pour le moindre retard. Un écart fixe (`present(afterMinimumDuration:)`) lisserait la cadence, mais retiendrait des images : écarté.

La synchronisation reste allumée en plein écran sur un écran à cadence variable, même si le réglage l'éteint : l'écran attend l'image, elle n'attend donc rien. Seule une image arrivée moins d'un balayage après la précédente (6,25 ms à 160 Hz) patiente jusqu'à sa fin. Éteinte, elle envoie des images hors du pas de l'écran, ce que macOS note « Invalid actual_host_time ». Le journal dit l'état appliqué. Dans une fenêtre et sur un écran fixe, le réglage vaut tel quel.

Le pointeur de l'ordinateur part avec les images de la vidéo. Seul, il ne fait redessiner l'image que si la vidéo se tait depuis une fois et demie son rythme : sinon l'écran variable recevrait des images serrées, puis espacées.

## Le plein écran n'est que pour l'image

Sur un écran à cadence variable, la connexion se fait dans la fenêtre : pendant qu'elle avance, des textes SwiftUI changent au-dessus du bloc, une couche Metal. À la première image, le texte s'efface, la fenêtre passe en plein écran, puis l'on plonge. À la fin, la fenêtre sort du plein écran, la dernière image immobile et seule (barre et panneaux partent d'un coup), puis l'image se referme dans le bloc. Les consoles font de même. Sur un écran fixe, rien ne change : plein écran dès le clic.

## L'ancien dessin, en attendant

En plein écran sur un écran à cadence variable, avec l'ancien dessin, presque rien ne change tout seul au-dessus de la vidéo. Restent les avis brefs et le rappel des raccourcis, qui paraissent et s'en vont. Les mesures s'arrêtent à l'ouverture de la barre et repartent une fois tout fermé, les chiffres gardés à l'écran se taisent, comptes à rebours, durée d'enregistrement et niveau du micro se figent. Ce qui suit un clic change encore, et une surface s'ouvre et se ferme en fondu. Ailleurs, rien ne change.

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

Temps de processeur, code optimisé, Mac pas tout à fait au repos. Entre deux tranches, la souris et le clavier passent. `LayerScan` repère ce qui a changé sans rien dessiner : SwiftUI remplace le contenu d’une couche au lieu de le modifier. Cinquante changements au hasard donnent la même image qu’une peinture entière, à un pixel de bord près.

## Pas encore fait

- Encore au-dessus de la vidéo : la couche du bloc pendant les premières images du fondu, la question de macOS à la fin d'un prêt, et ce que macOS pose lui-même.
- La connexion, l'image coupée et la fin : aucune vidéo ne bouge, la vue SwiftUI se montre comme avant.
- L'arrivée des éléments d'un panneau, l'un après l'autre, pendant l'ouverture.
- Les infobulles sont des fenêtres de macOS, qui feraient composer l'image : retirées quand ce tracé est allumé, leur texte reste au lecteur d'écran. À tracer dans l'image.
- Dans une fenêtre, ou si l'on passe soi-même en plein écran pendant la connexion, les étapes SwiftUI restent au-dessus du bloc.
- Sur écran : tout cela reste à voir. Clics, lecteur d’écran et conduite sans souris sont vérifiés, dans une fenêtre hors des écrans.

Essais : `apps/macos/tests/peintre` (le peintre seul, à chaque PR), `apps/macos/tests/peinture` (la vraie interface, hors écran, app construite d'abord), `apps/macos/tests/surimpression` (sur écran, avec l'accord de son utilisateur ; `suite.sh` joue `temoin` à 60 puis 160 images par seconde, `integree` et `transparente`, les deux derniers 20 s (`--immediat` : image non synchronisée, arrêt au premier signe), avec l'enveloppe de l'app).
