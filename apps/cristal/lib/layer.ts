// Ce qui se montre par-dessus la page : la couche supérieure du navigateur (`popover`), donc toujours dans la
// fenêtre, quelle que soit la longueur de la page ou l'endroit du composant ; la page derrière ne répond plus.

/** Une zone qui parle (avis) : jamais rendue inerte, elle doit rester annoncée derrière un dialogue. */
const LIVE = '[data-kn-live]'
const sealed = new Map<HTMLElement, number>()
const stack: Layer[] = []
/** Les avis : ils repassent devant quand une surface s'ouvre. */
const notices = new Set<HTMLElement>()

export type Layer = {
  /** Ce qui garde le clavier. */
  surface: HTMLElement
  key: (e: KeyboardEvent) => void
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

/** Rend inerte tout ce qui n'est pas la couche ; rend de quoi tout remettre. */
function seal(layer: HTMLElement): () => void {
  const mine: HTMLElement[] = []
  const take = (e: Element) => {
    if (!(e instanceof HTMLElement) || e.matches(`${LIVE},script,style,link,template`)) return
    if (e.querySelector(LIVE)) {
      for (const c of e.children) take(c)
      return
    }
    const n = sealed.get(e)
    if (n === undefined && e.inert) return
    sealed.set(e, (n ?? 0) + 1)
    e.inert = true
    mine.push(e)
  }
  for (let n: Element | null = layer; n && n !== document.body; n = n.parentElement) for (const s of n.parentElement?.children ?? []) if (s !== n) take(s)
  return () => {
    for (const e of mine.splice(0)) {
      const left = (sealed.get(e) ?? 1) - 1
      if (left) sealed.set(e, left)
      else {
        sealed.delete(e)
        e.inert = false
      }
    }
  }
}

/** Le focus peut s'être perdu (bouton devenu impossible, clic à côté) : la touche va à la surface du dessus. */
function lost(e: KeyboardEvent) {
  const top = stack.at(-1)
  if (top && !top.surface.contains(e.target as Node)) top.key(e)
}

/** Montre une surface et lui donne la page ; rend de quoi la rendre, à appeler dès que la fermeture commence. */
export function take(el: HTMLElement, layer: Layer): () => void {
  show(el)
  for (const n of notices) showNotice(n)
  const unseal = seal(el)
  if (!stack.length) document.addEventListener('keydown', lost, true)
  stack.push(layer)
  return () => {
    unseal()
    const i = stack.indexOf(layer)
    if (i < 0) return
    stack.splice(i, 1)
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
