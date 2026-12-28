// Les pages d'Admin et leurs adresses (`#/acces/ajouter/code`). Le navigateur garde l'historique ; une page en
// remplace une autre dans le sens de la barre (docs/mouvement.md, « Passer »).
import { flushSync } from 'svelte'
import { swap } from '../../../../brand/v3/produits/web/mouvement.js'

export type Space = 'home' | 'access' | 'network' | 'security' | 'help'
export const SPACES: { id: Space; path: string }[] = [
  { id: 'home', path: '' },
  { id: 'access', path: 'acces' },
  { id: 'network', path: 'reseau' },
  { id: 'security', path: 'securite' },
  { id: 'help', path: 'depannage' },
]

/** Adresses des versions précédentes, qui peuvent rester en favori ou dans un guide. */
const LEGACY: Record<string, string> = {
  ensemble: '',
  dashboard: '',
  appareils: 'acces',
  devices: 'acces',
  'acces/appareils': 'acces',
  'acces/comptes': 'acces/utilisateurs',
  compte: 'acces/compte',
  utilisateurs: 'acces/utilisateurs',
  users: 'acces/utilisateurs',
  pret: 'acces/pret',
  'image-son': 'depannage/image',
  enregistrements: 'depannage/videos',
  systeme: 'depannage',
  'systeme/maj': 'depannage/ordinateur',
  'systeme/serveur': 'depannage/ordinateur',
  'systeme/journaux': 'depannage/journal',
  'systeme/avance': 'depannage/avance',
  'hors-de-chez-vous': 'reseau',
}

const clean = (hash: string) => {
  const p = hash.replace(/^#?\/?/, '').replace(/\/$/, '')
  return LEGACY[p] ?? p
}

export const nav = $state({ path: clean(location.hash) })
/** L'espace allumé dans la barre. `evenements` et `partage` sont des pages de l'accueil. */
export const spaceOf = (path: string): Space => (path === '' || path === 'evenements' || path === 'partage' ? 'home' : (SPACES.find((s) => s.path && s.path === path.split('/')[0])?.id ?? 'help'))

export const href = (path: string) => `#/${path}`
export const go = (path: string) => {
  location.hash = `/${path}`
}

const depth = (p: string) => SPACES.findIndex((s) => s.id === spaceOf(p)) * 10 + p.split('/').length

/** À appeler une fois : suit l'adresse et joue le passage dans `main()`. */
export function follow(main: () => HTMLElement | null | undefined): () => void {
  const change = () => {
    const next = clean(location.hash)
    if (next === nav.path) return
    const direction = depth(next) < depth(nav.path) ? -1 : 1
    const show = () => flushSync(() => (nav.path = next))
    const el = main()
    if (el) swap(el, show, { direction, items: '.a-int > *, .w-corps > *' })
    else show()
    window.scrollTo({ top: 0 })
    // Le titre de la nouvelle page prend le focus : un lecteur d'écran sait où il est.
    const title = main()?.querySelector<HTMLElement>('h1')
    if (title) {
      title.tabIndex = -1
      title.focus({ preventScroll: true })
    }
  }
  nav.path = clean(location.hash)
  window.addEventListener('hashchange', change)
  return () => window.removeEventListener('hashchange', change)
}
