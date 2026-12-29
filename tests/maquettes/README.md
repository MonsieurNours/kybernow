# Comparer une app aux maquettes

Ce banc photographie chaque écran des maquettes 0.90 et de l'app, puis dit ce qui diffère : où, de combien, et sur quel élément. Une app n'est fusionnée dans `refonte-0.90` que si le sien est vert. English: [README.en.md](README.en.md).

Il faut Node 22 ou plus et Chrome (ou `BANC_CHROME=<chemin>`). Rien d'autre à installer.

```bash
cd tests/maquettes && node banc.mjs etat
```

## Au quotidien

1. **Voir ce qu'il faut coder.** `node banc.mjs liste iphone phone` donne les écrans, `node banc.mjs ecran phone.eteint` le contenu d'un écran : chaque texte, sa place, sa police, ses couleurs, ses rayons, et le chemin de l'image.
2. **Ajouter l'écran à la vitrine de l'app** : ses vraies vues, avec `vitrine/donnees.json`. Le contrat tient en une page : [vitrine/CONTRAT.md](vitrine/CONTRAT.md). Modèle : `apps/windows/setup/ui/src/lib/vitrine.ts`.
3. **Essayer.** `node banc.mjs essaie iphone phone.eteint --seul --langue=fr --theme=sombre` photographie, compare et écrit le rapport, en quelques secondes. Une app compilée se donne avec `--app=<chemin>`.
4. **Ouvrir le rapport** (le chemin est à la fin) : côte à côte, superposées, alternées, différence. Passer sur une ligne montre l'endroit. Corriger d'abord la première ligne : un décalage en entraîne souvent d'autres plus bas.
5. **Avant la PR**, tout, sans filtre : `node banc.mjs essaie iphone`, puis `node banc.mjs mouvement iphone --capture`. Joindre le bilan et les zones exclues.

| Sortie | Sens |
|---|---|
| 0 | tout est conforme |
| 1 | des écarts |
| 2 | une capture manque, une app ou un écran est inconnu |

## Ce qui passe, ce qui ne passe pas

- Position et taille : 1 point logique au plus. Aplats : la même couleur, à 1 niveau sur 255 près (4 à travers un verre translucide). Textes coupés, absents, d'une autre graisse, rayons, coins coupés, ombres, éléments en trop : refusés.
- Le lissage des lettres, propre à chaque système, est mesuré sur l'ensemble de l'écran, retiré, et affiché. C'est la seule tolérance.
- Une zone que l'app ne peut pas reproduire (barre d'état, sélecteur du système, vidéo) s'écrit dans [exclusions.json](exclusions.json) avec sa raison (et sa langue, si l'écart n'existe que dans l'une) ; le rapport la hachure. Pas de raison, pas d'exclusion.
- Les menus dessinés par le système (`"comparaison": "textes"`) ne se comparent que par leurs entrées ; il faut le relevé `.json` de l'app.

## Les fichiers

| | |
|---|---|
| `catalogue/*.json` | les écrans : un nom, une phrase, les gestes qui y mènent. `depuis` part d'un autre écran |
| `catalogue/hors-ecran.jsonc` | les textes que les maquettes ne montrent pas, et pourquoi. « jamais dessiné » : demander un dessin avant de coder |
| `appareils.json` | densité et système de chaque appareil, écrans de chaque app. `style` : une règle de plus pour un effet que le système ne sait pas faire, avec sa `raison` (Android compare les panneaux de session à la maquette sans son flou : le reste redevient strict, sans rien exclure) |
| `mouvements.json` | les animations et leurs instants |
| `empreintes.json` | l'empreinte des maquettes validées, et une vignette de contrôle par écran |
| `.sortie/` | images, captures et rapports : hors de git, refaits à la demande. Tout le catalogue pèse environ 7 Go ; `node banc.mjs menage` l'efface |

**Un état manque ?** `node banc.mjs couverture` cherche les textes jamais vus, le contenu jamais défilé, les gestes sans effet et les doublons. Ajoutez une ligne au catalogue, puis `node banc.mjs empreintes`. Les maquettes elles-mêmes ne changent pas sans l'accord de l'auteur : le banc le signale.

**Cadence** : `node banc.mjs cadence film.mov --cible=120`, ou un JSON des instants où l'app a affiché une image (plus sûr). Le banc compare des instants figés ; la fluidité, elle, se mesure sur l'appareil.

**Publication** : `node banc.mjs livraison <paquets>` refuse tout fichier qui contient la vitrine.

**Essais du banc** : `node --test tests/maquettes/essais/*.test.mjs`. Vingt défauts semés exprès doivent être trouvés, trois rendus sains doivent passer. `BANC_GPU=0` force le rendu logiciel, celui de la CI. `BANC_TRAVAILLEURS=4` ménage le Mac.
