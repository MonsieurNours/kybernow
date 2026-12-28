# Cristal for pages

English · [Français](README.md)

The Svelte components of version 0.90, shared by every KyberNow page: Windows app, installers, Admin, web client. A component is written here and nowhere else. The Apple counterpart is `apps/apple/Cristal`; Linux and LG draw their screens in Rust and do not use it.

| What | Where |
|---|---|
| Base and shared styles | `cristal.css`, under the `.kn` class: a page with the old design is untouched |
| Components | `lib/*.svelte`, exported by `index.ts` |
| Colours, fonts, icons, motion, block | `brand/v3/produits/web`, never copied |
| Screen texts | `lib/texts.svelte.ts` reads `apps/core/src/i18n/ecrans`; only the displayed language is in memory |
| Theme | `lib/theme.svelte.ts`: Windows, light or dark, set on `data-theme` |
| The sheet | `Planche.svelte`, every component; `npm run dev` in `apps/windows/ui`, then `/planche.html`. Not in releases |

## Using it in a page

1. Vite: `alias: { $cristal: <repo>/apps/cristal }`, `dedupe: ['svelte']`, `server.fs.allow: [<repo>]`. TypeScript: the `paths` of `apps/windows/ui/tsconfig.app.json`.
2. Before mounting: `brand/v3/produits/web/kybernow.css`, `$cristal/cristal.css`, `setAppearance('system')`, `await load(['link'], 'en')`.
3. The root carries `class="kn"` and `data-tint`.

## Rules

- Anything that opens goes through `Surface`: it is born from its command, holds the keyboard, gives it back, and leaves once closed. Never animate an entrance yourself.
- Create `Block` with the page, never right before a session. Lists and cards: `BlockThumb`.
- Windows high contrast: a shape made of a shadow or a fill gets a border back (`forced-colors`, in each component).

## Checking

```bash
node --test "apps/cristal/tests/*.test.mjs"
```

```bash
node apps/cristal/tests/fidelite.mjs
```

The first covers the rules (texts, keyboard, tokens used) without a browser. The second places each component next to the mock-up's in Chrome and compares sizes, colours, fonts, shadows and radii.
