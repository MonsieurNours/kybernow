# Cristal pour les pages

[English](README.en.md) · Français

Les composants Svelte de la version 0.90, communs aux pages de KyberNow : app Windows, installateurs, Admin, client web. Un composant ne s'écrit qu'ici. Le pendant des apps Apple est `apps/apple/Cristal` ; Linux et LG dessinent leurs écrans en Rust et n'en ont pas l'usage.

| Quoi | Où |
|---|---|
| Base et styles communs | `cristal.css`, sous la classe `.kn` : une page à l'ancien dessin n'est pas touchée |
| Composants | `lib/*.svelte`, donnés par `index.ts` |
| Couleurs, polices, pictos, mouvement, bloc | `brand/v3/produits/web`, jamais recopiés |
| Textes des écrans | `lib/texts.svelte.ts` lit `apps/core/src/i18n/ecrans` ; seule la langue affichée est en mémoire |
| Thème | `lib/theme.svelte.ts` : Windows, clair ou sombre, posé sur `data-theme` |
| La planche | `Planche.svelte`, tous les composants ; `npm run dev` dans `apps/windows/ui`, puis `/planche.html`. Absente des livraisons |

## S'en servir dans une page

1. Vite : `alias: { $cristal: <dépôt>/apps/cristal }`, `dedupe: ['svelte']`, `server.fs.allow: [<dépôt>]`. TypeScript : les `paths` de `apps/windows/ui/tsconfig.app.json`.
2. Avant le montage : `brand/v3/produits/web/kybernow.css`, `$cristal/cristal.css`, `setAppearance('system')`, `await load(['link'], 'fr')`.
3. La racine porte `class="kn"` et `data-tint`.

## Règles

- Ce qui s'ouvre passe par `Surface` : elle naît de sa commande, garde le clavier, le rend, et se retire à la fin de sa fermeture. Ne pas animer une entrée soi-même.
- `Block` se crée avec la page, jamais juste avant une session. Listes et cartes : `BlockThumb`.
- Contrastes élevés de Windows : une forme faite d'une ombre ou d'un aplat reprend un bord (`forced-colors`, dans chaque composant).

## Vérifier

```bash
node --test "apps/cristal/tests/*.test.mjs"
```

```bash
node apps/cristal/tests/fidelite.mjs
```

Le premier essaie les règles (textes, clavier, jetons cités) sans navigateur. Le second pose chaque composant à côté de celui des maquettes, dans Chrome, et compare tailles, couleurs, polices, ombres et rayons.
