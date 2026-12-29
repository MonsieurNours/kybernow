// Les textes des écrans de la 0.90 (apps/core/src/i18n/ecrans, docs/i18n.md), lus tels quels.
// Seule la langue affichée est en mémoire : `load` prend les domaines dont la page a besoin.
//
//   await load(['link', 'session'], 'fr')     avant le montage, puis à chaque changement de langue
//   tx('link', 'home.connect')                 « Se connecter »
//   tx('link', 'titles.sur', { n: nom })       les variables

import { fill, listAt, lookup, type Params, type Tree } from './format'
import { shelf } from './shelf'

export type Domain = 'link' | 'session' | 'settings' | 'games' | 'system' | 'installer' | 'admin' | 'relay' | 'linkos' | 'guide'
export type Lang = 'fr' | 'en'

const files = import.meta.glob<Tree>('../../core/src/i18n/ecrans/*.json', { import: 'default' })

let current = $state.raw<{ lang: Lang; trees: Partial<Record<Domain, Tree>> }>({ lang: 'fr', trees: {} })

/** Ajoute des domaines à ceux déjà lus ; un changement de langue les relit tous. */
export const load = shelf<Domain, Lang, Tree>(
  (d, l) => files[`../../core/src/i18n/ecrans/${d}.${l}.json`](),
  () => current,
  (next) => (current = next),
)

export const lang = () => current.lang

export function tx(domain: Domain, key: string, params: Params = {}): string {
  const found = lookup(current.trees[domain], key)
  if (found === undefined) {
    if (import.meta.env.DEV) console.error(`texte absent : ${domain} › ${key}`)
    return key
  }
  return fill(found, params, current.lang === 'fr')
}

/** Une liste de choix rangée en objet numéroté. */
export const txs = (domain: Domain, key: string): string[] => listAt(current.trees[domain], key)

/** Un texte qui peut manquer (mots de recherche) : rien, sans erreur. */
export const known = (domain: Domain, key: string): string => lookup(current.trees[domain], key) ?? ''
