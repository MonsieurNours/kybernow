# Comparing an app with the mockups

This bench photographs every screen of the 0.90 mockups and of the app, then says what differs: where, by how much, and on which element. An app is merged into `refonte-0.90` only when its bench is green. Français : [README.md](README.md).

You need Node 22 or later and Chrome (or `BANC_CHROME=<path>`). Nothing else to install. Commands and messages are in French.

```bash
cd tests/maquettes && node banc.mjs etat
```

## Day to day

1. **See what to build.** `node banc.mjs liste iphone phone` lists the screens; `node banc.mjs ecran phone.eteint` describes one: every text, its place, font, colours and radii, and the path of the image.
2. **Add the screen to the app's showcase** ("vitrine"): its real views, filled with `vitrine/donnees.json`. The contract fits on one page: [vitrine/CONTRAT.md](vitrine/CONTRAT.md). Example: `apps/windows/setup/ui/src/lib/vitrine.ts`.
3. **Try.** `node banc.mjs essaie iphone phone.eteint --seul --langue=fr --theme=sombre` captures, compares and writes the report in a few seconds. Pass a built app with `--app=<path>`.
4. **Open the report** (its path comes last): side by side, overlaid, alternating, difference. Fix the first line first: one shift often causes the ones below it.
5. **Before the PR**, run everything, with no filter: `node banc.mjs essaie iphone`, then `node banc.mjs mouvement iphone --capture`.

Exit codes: 0 everything matches, 1 differences, 2 a capture is missing or a name is unknown.

## What passes and what does not

- Position and size: 1 logical point at most. Flat colours: the same, within 1 level out of 255 (4 through translucent glass). Cut or missing text, wrong weight, radii, cut corners, shadows and extra elements are refused.
- Font smoothing differs between systems. It is measured across the whole screen, removed, and shown. It is the only tolerance.
- An area the app cannot reproduce goes into [exclusions.json](exclusions.json) with its reason. No reason, no exclusion. `langue` and `theme` limit it to one shot.
- Menus drawn by the system (`"comparaison": "textes"`) are compared by their entries only, from the app's own `.json` list.

## Files

`catalogue/*.json` holds the screens and the gestures that lead to them; `catalogue/hors-ecran.jsonc` the texts the mockups never show, and why ("jamais dessiné" means never drawn: ask for a design first); `appareils.json` the devices and the screens of each app (`style`: one more rule for an effect the system cannot do, with its reason; Android compares the session panels with the mockup without its blur, so everything else is strict again and nothing is excluded); `mouvements.json` the animations; `empreintes.json` the fingerprint of the approved mockups. Images and reports go to `.sortie/`, outside git.

`node banc.mjs couverture` finds what the mockups show and the catalogue misses. `node banc.mjs cadence <film>` measures the frame rate. `node banc.mjs livraison <packages>` refuses any file that contains the showcase. Self tests: `node --test tests/maquettes/essais/*.test.mjs`.
