// La page à l'écran suit l'adresse (routes.ts). Le navigateur garde l'historique ; une page en
// remplace une autre dans le sens de la barre (docs/mouvement.md, « Passer »).
import { flushSync } from 'svelte'
import { swap } from '../../../../brand/v3/produits/web/mouvement.js'
import { resolve, SPACES, spaceOf } from './routes'

export { SPACES, spaceOf, type Space } from './routes'

export const nav = $state({ path: resolve(location.hash).path })

export const href = (path: string) => `#/${path}`
export const go = (path: string) => {
  location.hash = `/${path}`
}

const depth = (p: string) => SPACES.findIndex((s) => s.id === spaceOf(p)) * 10 + p.split('/').length

/** Une ancienne adresse d'onglet : son sujet, dans la page qui les réunit, une fois la page lue. */
let looking: ReturnType<typeof setTimeout> | undefined
function reveal(section: string, tries = 160) {
  clearTimeout(looking)
  if (!section) return
  const el = document.getElementById(section)
  if (!el) {
    if (tries) looking = setTimeout(() => reveal(section, tries - 1), 50)
    return
  }
  const r = el.getBoundingClientRect()
  if (r.top < 64 || r.bottom > innerHeight) el.scrollIntoView({ block: 'start' })
}

/** À appeler une fois : suit l'adresse et joue le passage dans `main()`. */
export function follow(main: () => HTMLElement | null | undefined): () => void {
  const change = () => {
    const { path: next, section } = resolve(location.hash)
    if (next === nav.path) return reveal(section)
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
    reveal(section)
  }
  const now = resolve(location.hash)
  nav.path = now.path
  reveal(now.section)
  window.addEventListener('hashchange', change)
  return () => window.removeEventListener('hashchange', change)
}
