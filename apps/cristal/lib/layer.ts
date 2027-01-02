// Ce qui se montre par-dessus la page : la couche supérieure du navigateur (`popover`), donc toujours dans la
// fenêtre, quelle que soit la longueur de la page ou l'endroit du composant ; la page derrière ne répond plus.

/** Une zone qui parle (avis) : jamais rendue inerte, elle doit rester annoncée derrière un dialogue. */
const LIVE = '[data-kn-live]'
/** Ce que la surface du dessus a rendu inerte. */
const sealed: HTMLElement[] = []
const stack: { el: HTMLElement; layer: Layer }[] = []
/** Les avis : ils repassent devant quand une surface s'ouvre. */
const notices = new Set<HTMLElement>()

export type Layer = {
  /** Ce qui garde le clavier. */
  surface: HTMLElement
  key: (e: KeyboardEvent) => void
}

/** Ceux qui suivent le nombre de surfaces ouvertes. */
const watchers = new Set<(open: number) => void>()
/** Combien de surfaces sont ouvertes, maintenant puis à chaque changement ; rend de quoi ne plus suivre. */
export function surfaces(told: (open: number) => void): () => void {
  watchers.add(told)
  told(stack.length)
  return () => void watchers.delete(told)
}

const isOpen = (el: HTMLElement) => {
  try {
    return el.matches(':popover-open')
  } catch {
    return false
  }
}
/** Un navigateur sans `popover` garde la couche en `fixed`, avec sa place dans la pile. */
export function show(el: HTMLElement) {
  if (el.showPopover && !isOpen(el)) el.showPopover()
}
export function hide(el: HTMLElement) {
  if (el.hidePopover && isOpen(el)) el.hidePopover()
}
export function showNotice(el: HTMLElement) {
  hide(el)
  show(el)
  notices.add(el)
}
export function hideNotice(el: HTMLElement) {
  notices.delete(el)
  hide(el)
}

/**
 * Rend inerte tout ce qui n'est pas la surface du dessus, et rien d'autre : ouverte depuis une surface posée ailleurs
 * dans la page, elle a ses parents dans ce que l'autre avait rendu inerte. À refaire à chaque changement de la pile.
 */
function seal() {
  for (const e of sealed.splice(0)) e.inert = false
  const take = (e: Element) => {
    // Déjà inerte sans nous : la page l'a voulu, on n'y touche pas.
    if (!(e instanceof HTMLElement) || e.inert || e.matches(`${LIVE},script,style,link,template`)) return
    if (e.querySelector(LIVE)) {
      for (const c of e.children) take(c)
      return
    }
    e.inert = true
    sealed.push(e)
  }
  for (let n: Element | null = stack.at(-1)?.el ?? null; n && n !== document.body; n = n.parentElement) for (const s of n.parentElement?.children ?? []) if (s !== n) take(s)
}

/** Le focus peut s'être perdu (bouton devenu impossible, clic à côté) : la touche va à la surface du dessus. */
function lost(e: KeyboardEvent) {
  const top = stack.at(-1)?.layer
  if (top && !top.surface.contains(e.target as Node)) top.key(e)
}

/** Montre une surface et lui donne la page ; rend de quoi la rendre, à appeler dès que la fermeture commence. */
export function take(el: HTMLElement, layer: Layer): () => void {
  show(el)
  for (const n of notices) showNotice(n)
  if (!stack.length) document.addEventListener('keydown', lost, true)
  const mine = { el, layer }
  stack.push(mine)
  seal()
  for (const w of watchers) w(stack.length)
  return () => {
    const i = stack.indexOf(mine)
    if (i < 0) return
    stack.splice(i, 1)
    seal()
    for (const w of watchers) w(stack.length)
    if (!stack.length) document.removeEventListener('keydown', lost, true)
  }
}

/** Où poser un menu : sous sa commande, au bord le plus proche, au-dessus s'il manque de place. Mesures de la fenêtre. */
export function beside(command: DOMRect, size: { width: number; height: number }, area: { width: number; height: number }, gap = 8) {
  const under = area.height - command.bottom - 2 * gap
  const over = command.top - 2 * gap
  const below = size.height <= under || under >= over
  const right = command.left + command.width / 2 > area.width / 2
  const x = right ? command.right - size.width : command.left
  const height = Math.max(0, below ? under : over)
  return {
    x: Math.max(gap, Math.min(x, area.width - size.width - gap)),
    y: below ? command.bottom + gap : command.top - gap - Math.min(size.height, height),
    height,
  }
}
