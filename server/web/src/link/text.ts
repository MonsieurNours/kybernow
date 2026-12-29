// Les textes du client web : ceux des écrans de la 0.90 (`ecrans/games`, « web »), et les catalogues d'ici pour le reste.
import { load, tx } from '$cristal/texts'
import { i18n } from '../lib/i18n/index.svelte'

type Params = Record<string, string | number>
export const w = (key: string, params?: Params) => tx('games', `web.${key}`, params)
export const loadTexts = (lang = i18n.lang) => load(['games', 'link'], lang)
/** Ce que disent la barre et ses panneaux : lu avec la session. */
export const loadSessionTexts = (lang = i18n.lang) => load(['session', 'settings'], lang)
