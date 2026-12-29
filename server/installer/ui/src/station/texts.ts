// Les textes de la fenêtre : ceux des maquettes (catalogue commun `installer`), et à côté, dans i18n/, ceux qu'elles
// n'ont pas : ports, autre relais, choix et tâches du Mac, mise à jour, désinstallation. Le catalogue commun est produit depuis les maquettes
// (brand/v3/tools/textes.mjs) : rien ne s'y ajoute à la main.

import { lang, tx as common, type Domain } from '$cristal/texts'
import { fill, lookup, type Params } from '../../../../../apps/cristal/lib/format'
import en from './i18n/en.json'
import fr from './i18n/fr.json'

export { lang }

export function tx(domain: Domain, key: string, params: Params = {}): string {
  const own = domain === 'installer' ? lookup(lang() === 'fr' ? fr : en, key) : undefined
  return own === undefined ? common(domain, key, params) : fill(own, params, lang() === 'fr')
}
