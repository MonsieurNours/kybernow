# Les surfaces d'une session sur Mac

[English](surimpressions-mac.en.md)

Le 29/12/2026, un écran 4K à 160 Hz s'est bloqué pendant une session. La cause n'est pas prouvée. La piste suivie : une vue posée sur la vidéo fait passer l'écran de l'image directe à une image composée par macOS, et change sa cadence.

**Principe.** macOS ne doit voir qu'une couche, celle de la vidéo. La barre, les panneaux et les avis sont tracés dans la même passe Metal.

## Comment

1. Les vues SwiftUI restent dans la fenêtre, à l'opacité 0. Clics, clavier et VoiceOver s'adressent à elles.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) peint la vue dans une texture quand elle change : une demande, puis deux peintures identiques de suite, et il s'arrête.
3. `VideoRenderer` pose la texture au pixel près, avec l'image de la vidéo. Le front à 45°, son trait de lumière et le flou des maquettes (26 points) sont calculés dans cette passe.
4. La vidéo mène. L'image affichée n'est redessinée que si la vidéo n'en a pas donné depuis un soixantième de seconde.

Éteint d'office tant que l'essai sur écran n'a pas eu lieu : `-surfacesPeintes YES`.

## Mesures (M4 Max, hors écran, 3840 × 2160)

| | Coût |
|---|---|
| Aucune surface ouverte | rien : ni peinture, ni passe de plus |
| Barre et statistiques ouvertes, à chaque image | + 0,16 ms de puce graphique, dont 0,1 pour le flou |
| Pendant l'ouverture | + 0,20 ms |
| Une peinture de la barre et des statistiques | 27 ms de processeur, sur le fil principal (Mac chargé, app Debug) |

La peinture est trop lente : pendant ces 27 ms, les entrées attendent. À réduire avant d'allumer.

## Pas encore fait

- Les autres surfaces : avis, chiffres gardés à l'écran, bouton flottant, prêt, raccourcis, PlayStation, bloc. Quand l'une d'elles paraît, la couche SwiftUI revient.
- L'arrivée des éléments d'un panneau, l'un après l'autre, pendant l'ouverture.
- Les infobulles sont des fenêtres de macOS : à tracer nous-mêmes ou à retirer pendant une session.
- Sur écran : clics, VoiceOver, et si une vue à l'opacité 0 laisse l'image directe.

Essais : `apps/macos/tests/peinture` (hors écran), `apps/macos/tests/surimpression` (sur écran, avec l'accord de son utilisateur).
