// Les textes des écrans de la 0.90 (apps/core/src/i18n/ecrans, docs/i18n.md), lus tels quels.
// Seule la langue affichée est en mémoire : `load` prend les domaines dont la page a besoin.
//
//   await load(['link', 'session'], 'fr')     avant le montage, puis à chaque changement de langue
//   tx('link', 'home.connect')                 « Se connecter »
//   tx('link', 'titles.sur', { n: nom })       les variables

import { fill, listAt, lookup, type Params } from './format'

export type Domain = 'link' | 'session' | 'settings' | 'games' | 'system' | 'installer' | 'admin' | 'relay' | 'linkos' | 'guide'
export type Lang = 'fr' | 'en'
type Tree = { [key: string]: string | Tree }

const files = import.meta.glob<Tree>('../../core/src/i18n/ecrans/*.json', { import: 'default' })

let current = $state.raw<{ lang: Lang; trees: Partial<Record<Domain, Tree>> }>({ lang: 'fr', trees: {} })
let asked = 0

export async function load(domains: Domain[], lang: Lang) {
  const n = ++asked
  const trees = Object.fromEntries(await Promise.all(domains.map(async (d) => [d, await files[`../../core/src/i18n/ecrans/${d}.${lang}.json`]()] as const)))
  // Deux changements de langue de suite : le dernier demandé gagne.
  if (n === asked) current = { lang, trees }
}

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
