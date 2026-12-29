# Cristal for pages

English · [Français](README.md)

The Svelte components of version 0.90, shared by every KyberNow page: Windows app, installers, Admin, web client. A component is written here and nowhere else. The Apple counterpart is `apps/apple/Cristal`; Linux and LG draw their screens in Rust and do not use it.

| What | Where |
|---|---|
| Base and shared styles | `cristal.css`, under the `.kn` class: a page with the old design is untouched |
| Components | `lib/*.svelte`, exported by `$cristal`; the live block by `$cristal/block`, the small block by `$cristal/thumb`, the texts by `$cristal/texts`: their files ship with the page as soon as they are imported |
| Colours, fonts, icons, motion, block | `brand/v3/produits/web`, never copied |
| Screen texts | `lib/texts.svelte.ts` reads `apps/core/src/i18n/ecrans`; only the displayed language is in memory |
| Theme | `lib/theme.svelte.ts`: Windows, light or dark, set on `data-theme` |
| In-session controls | `session/`, given by `session/index.ts`: the bar, the column, the panels, the notices, the centre card |
| The sheet | `Planche.svelte`, every component; `npm run dev` in `apps/windows/ui`, then `/planche.html`. Hard cases: `/epreuve.html`. Not in releases |

## Using it in a page

1. Vite: `alias: { $cristal: <repo>/apps/cristal }`, `dedupe: ['svelte']`, `server.fs.allow: [<repo>]`. TypeScript: the `paths` of `apps/windows/ui/tsconfig.app.json`.
2. Before mounting: `brand/v3/produits/web/kybernow.css`, `$cristal/cristal.css`, `setAppearance('system')`, `await load(['link'], 'en')`.
3. The root carries `class="kn"` and `data-tint`.

## In-session controls

`session/Deck.svelte` draws everything placed over the picture. It knows neither the app nor the network: the app gives it facts (`facts`, types in `session/facts.ts`) and receives requests (`ask`). A panel whose facts are missing doesn't open; a row without a fact doesn't show.

- The page is transparent and covers the picture. `onshape` tells the app what it takes up: the rest lets the mouse through. `onidle`: nothing left on screen, the page can sleep.
- `glass="native"`: the app blurs the picture under the glass itself. Without it, the page does (`backdrop-filter`).
- `handle`: the place of the floating button; the bar then opens as a column.
- `touch`: a drawer on the right edge (at the bottom on an upright phone), where each panel is a page; `handle` is then the grip.
- A page that carries the whole session (web client) also takes `SessionEdge` (line at the top edge), `SessionFloating` (floating button), `SessionGrip` (handle) and `session/touch.css`. It puts everything inside a `.kn`. The Windows app draws these parts itself.
- The `session/session.css` sheet starts with `cristal.css`: don't import it separately.

The full example: `apps/windows/ui/src/session`, `desk.svelte.ts` for a real app, `demo.svelte.ts` for the showcase.

## Rules

- Anything that opens goes through `Surface`: it is born from its command, holds the keyboard, gives it back, and leaves once closed. Never animate an entrance yourself. `place` puts it (`dialog`, `menu`, `sheet`) in the window, never in the page; it always has a name (`label` or `labelledby`).
- `load` adds texts to those already read. A name goes through the variables of `tx`, never pasted into a text: an asterisk in it does not become bold.
- An unavailable choice says why (`why`), with the keyboard as with the mouse.
- Nothing is written as a `<style>` or a `style` attribute: pages hold under a `style-src 'self'` CSP.
- Create `Block` with the page, never right before a session. Lists and cards: `BlockThumb`.
- Windows high contrast: a shape made of a shadow or a fill gets a border back (`forced-colors`, in each component).

## Checking

```bash
node --test "apps/cristal/tests/*.test.mjs"
```

```bash
node apps/cristal/tests/fidelite.mjs
```

```bash
node apps/cristal/tests/comportement.mjs
```

The first covers the rules (texts, keyboard, tokens used) without a browser. The second places each component next to the mock-up's in Chrome and compares sizes, colours, fonts, shadows and radii, at rest, hovered and focused. The third plays in Chrome what the components guarantee: keyboard, focus given back, long page, 320 points, high contrast, CSP, weight.
