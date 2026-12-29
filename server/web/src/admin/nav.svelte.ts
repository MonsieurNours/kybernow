// La page à l'écran suit l'adresse (routes.ts). Le navigateur garde l'historique ; une page en
// remplace une autre dans le sens de la barre (docs/mouvement.md, « Passer »).
import { flushSync } from 'svelte'
import { swap } from '../../../../brand/v3/produits/web/mouvement.js'
import { resolve, SPACES, spaceOf } from './routes'

export { SPACES, spaceOf, type Space } from './routes'

const first = resolve(location.hash)
export const nav = $state({ path: first.path, /** L'endroit de la page que l'adresse demande. */ section: first.section })

export const href = (path: string) => `#/${path}`
export const go = (path: string) => {
  location.hash = `/${path}`
}

const depth = (p: string) => SPACES.findIndex((s) => s.id === spaceOf(p)) * 10 + p.split('/').length

/** À appeler une fois : suit l'adresse et joue le passage dans `main()`. */
export function follow(main: () => HTMLElement | null | undefined): () => void {
  const change = () => {
    const { path: next, section } = resolve(location.hash)
    nav.section = section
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
  Object.assign(nav, resolve(location.hash))
  window.addEventListener('hashchange', change)
  return () => window.removeEventListener('hashchange', change)
}
