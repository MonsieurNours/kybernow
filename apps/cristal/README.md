# Cristal pour les pages

[English](README.en.md) · Français

Les composants Svelte de la version 0.90, communs aux pages de KyberNow : app Windows, installateurs, Admin, client web. Un composant ne s'écrit qu'ici. Le pendant des apps Apple est `apps/apple/Cristal` ; Linux et LG dessinent leurs écrans en Rust et n'en ont pas l'usage.

| Quoi | Où |
|---|---|
| Base et styles communs | `cristal.css`, sous la classe `.kn` : une page à l'ancien dessin n'est pas touchée |
| Composants | `lib/*.svelte`, donnés par `$cristal` ; le bloc vivant par `$cristal/block`, le bloc en petit par `$cristal/thumb`, les textes par `$cristal/texts` : leurs fichiers partent avec la page dès qu'on les importe |
| Couleurs, polices, pictos, mouvement, bloc | `brand/v3/produits/web`, jamais recopiés |
| Textes des écrans | `lib/texts.svelte.ts` lit `apps/core/src/i18n/ecrans` ; seule la langue affichée est en mémoire |
| Thème | `lib/theme.svelte.ts` : Windows, clair ou sombre, posé sur `data-theme` |
| Commandes en session | `session/`, donné par `session/index.ts` : la barre, la colonne, les panneaux, les avis, la fenêtre du centre |
| La planche | `Planche.svelte`, tous les composants ; `npm run dev` dans `apps/windows/ui`, puis `/planche.html`. Les cas difficiles : `/epreuve.html`. Absentes des livraisons |

## S'en servir dans une page

1. Vite : `alias: { $cristal: <dépôt>/apps/cristal }`, `dedupe: ['svelte']`, `server.fs.allow: [<dépôt>]`. TypeScript : les `paths` de `apps/windows/ui/tsconfig.app.json`.
2. Avant le montage : `brand/v3/produits/web/kybernow.css`, `$cristal/cristal.css`, `setAppearance('system')`, `await load(['link'], 'fr')`.
3. La racine porte `class="kn"` et `data-tint`.

## Les commandes en session

`session/Deck.svelte` dessine tout ce qui se pose sur l'image. Il ne connaît ni l'app ni le réseau : l'app lui donne des faits (`facts`, types dans `session/facts.ts`) et reçoit des demandes (`ask`). Un panneau dont les faits manquent ne s'ouvre pas ; une ligne sans fait ne se montre pas.

- La page est transparente et couvre l'image. `onshape` dit à l'app ce qu'elle occupe : le reste laisse passer la souris. `onidle` : plus rien à l'écran, la page peut dormir.
- `glass="native"` : l'app floute elle-même l'image sous le verre. Sans, la page le fait (`backdrop-filter`).
- `handle` : la place du bouton flottant ; la barre s'ouvre alors en colonne.
- `touch` : un tiroir au bord droit (en bas, téléphone debout), dont chaque panneau est une page ; `handle` est alors la poignée.
- Une page qui porte toute la session (client web) prend aussi `SessionEdge` (trait du bord haut), `SessionFloating` (bouton flottant), `SessionGrip` (poignée) et `session/touch.css`. Elle pose le tout dans un `.kn`. L'app Windows trace ces pièces elle-même.
- La feuille `session/session.css` commence par `cristal.css` : ne pas l'importer à part.

L'exemple complet : `apps/windows/ui/src/session`, `desk.svelte.ts` pour une vraie app, `demo.svelte.ts` pour la vitrine.

## Règles

- Ce qui s'ouvre passe par `Surface` : elle naît de sa commande, garde le clavier, le rend, et se retire à la fin de sa fermeture. Ne pas animer une entrée soi-même. `place` la pose (`dialog`, `menu`, `sheet`), dans la fenêtre et jamais dans la page ; elle a toujours un nom (`label` ou `labelledby`).
- `load` ajoute des textes à ceux déjà lus. Un nom passe par les variables de `tx`, jamais collé dans un texte : une étoile n'y devient pas du gras.
- Un choix impossible dit pourquoi (`why`), au clavier comme à la souris.
- Rien ne s'écrit en `<style>` ni en attribut `style` : les pages tiennent sous une CSP `style-src 'self'`.
- `Block` se crée avec la page, jamais juste avant une session. Listes et cartes : `BlockThumb`.
- Contrastes élevés de Windows : une forme faite d'une ombre ou d'un aplat reprend un bord (`forced-colors`, dans chaque composant).

## Vérifier

```bash
node --test "apps/cristal/tests/*.test.mjs"
```

```bash
node apps/cristal/tests/fidelite.mjs
```

```bash
node apps/cristal/tests/comportement.mjs
```

Le premier essaie les règles (textes, clavier, jetons cités) sans navigateur. Le second pose chaque composant à côté de celui des maquettes, dans Chrome, et compare tailles, couleurs, polices, ombres et rayons, au repos, au survol et au focus. Le troisième joue dans Chrome ce que les composants garantissent : clavier, focus rendu, page longue, 320 points, contrastes élevés, CSP, poids.
