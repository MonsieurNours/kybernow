// Les textes de la fenêtre : ceux des maquettes (catalogue commun `system`), et à côté, dans i18n/, ceux qu'elles n'ont
// pas : échecs, autre relais. Le catalogue commun est produit depuis les maquettes : rien ne s'y ajoute à la main.
import { lang, tx } from '$cristal/texts'
import { fill, lookup, type Params } from '../../../../cristal/lib/format'
import en from './i18n/en.json'
import fr from './i18n/fr.json'

export { lang }
export const s = (key: string, params: Params = {}): string => tx('system', key, params)
export const t = (key: string, params: Params = {}): string => fill(lookup(lang() === 'fr' ? fr : en, key) ?? key, params, lang() === 'fr')
