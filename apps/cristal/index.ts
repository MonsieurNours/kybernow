// Les composants de la 0.90 pour les pages Svelte. Mode d'emploi : README.md.
// Une page ne livre que ce qu'elle importe : le bloc vivant ($cristal/block), le bloc en petit ($cristal/thumb) et
// les textes ($cristal/texts) ont leur entrée, parce que leurs fichiers partent avec la page dès qu'on les cite.
export { default as Button } from './lib/Button.svelte'
export { default as Choice } from './lib/Choice.svelte'
export { default as CodeTiles } from './lib/CodeTiles.svelte'
export { default as Dot, type DotState } from './lib/Dot.svelte'
export { default as Expand } from './lib/Expand.svelte'
export { default as Field } from './lib/Field.svelte'
export { default as Icon } from './lib/Icon.svelte'
export { default as Logo } from './lib/Logo.svelte'
export { default as Mark } from './lib/Mark.svelte'
export { default as MenuItem } from './lib/MenuItem.svelte'
export { default as Notice, type NoticeText } from './lib/Notice.svelte'
export { default as Rich } from './lib/Rich.svelte'
export { default as Surface } from './lib/Surface.svelte'
export { default as Toggle } from './lib/Toggle.svelte'
export { setAppearance, theme, type Appearance, type Theme } from './lib/theme.svelte'
export type { IconName, Product, Tint } from '../../brand/v3/produits/web/symboles.js'
