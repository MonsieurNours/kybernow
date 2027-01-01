// Les textes d'Admin : ceux des écrans de la 0.90 (`ecrans/admin`), communs avec le relais, et ceux que les
// maquettes ne montrent pas (`cristal` dans les catalogues d'ici).
import { load, tx } from '$cristal/texts'
import { i18n } from '../lib/i18n/index.svelte'

type Params = Record<string, string | number>
/** Un texte des écrans d'Admin : `a('home.title')`. */
export const a = (key: string, params?: Params) => tx('admin', key, params)
export const loadTexts = (lang = i18n.lang) => load(['admin', 'link'], lang)
