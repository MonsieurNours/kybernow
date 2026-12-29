// Le clavier des groupes : la même règle pour un choix, un menu, une liste.

/** La place suivante qui accepte le focus dans le sens `d`, en boucle ; −1 s'il n'y en a pas. */
export function step(free: boolean[], from: number, d: number): number {
  const n = free.length
  for (let k = 1; k <= n; k++) {
    const i = (((from + d * k) % n) + n) % n
    if (free[i]) return i
  }
  return -1
}

/** Ce qui peut recevoir le focus dans une surface : jamais ce qu'une page a retiré de la tabulation. */
export const FOCUSABLE = [':is(button,input,select,textarea):not(:disabled,[type=hidden])', 'a[href]', 'summary', '[tabindex]', '[contenteditable]:not([contenteditable=false])', 'audio[controls]', 'video[controls]']
  .map((s) => `${s}:not([tabindex^="-"])`)
  .join()

export const focusable = (el: HTMLElement) => [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => x.getClientRects().length > 0 && !x.closest('[inert]'))

/** Garde la tabulation dans `el` : du dernier au premier, et l'inverse ; un focus perdu y revient. */
export function trap(el: HTMLElement, e: KeyboardEvent) {
  if (e.key !== 'Tab') return
  const all = focusable(el)
  const i = all.indexOf(document.activeElement as HTMLElement)
  const inside = el.contains(document.activeElement) && document.activeElement !== el
  if (all.length && inside && i < 0) return // un élément hors de la tabulation (choix impossible) : le navigateur sait où aller
  if (all.length && i >= 0 && (e.shiftKey ? i > 0 : i < all.length - 1)) return
  e.preventDefault()
  ;(e.shiftKey ? all.at(-1) : all[0])?.focus()
}

export type Direction = 'left' | 'right' | 'up' | 'down'

/** La commande la plus proche dans ce sens : en face d'abord, de côté ensuite. Rien au bout. */
export function nearest<T extends { getBoundingClientRect(): DOMRect }>(all: T[], from: DOMRect, d: Direction): T | null {
  const across = d === 'left' || d === 'right'
  const sign = d === 'left' || d === 'up' ? -1 : 1
  let best: T | null = null
  let least = Infinity
  for (const el of all) {
    const r = el.getBoundingClientRect()
    const [a0, a1, b0, b1] = across ? [from.left, from.right, r.left, r.right] : [from.top, from.bottom, r.top, r.bottom]
    const ahead = ((b0 + b1) / 2 - (a0 + a1) / 2) * sign
    // Le milieu doit être au-delà du bord : une commande plus large au même endroit n'est pas « à côté ».
    if (ahead <= Math.min(a1 - a0, b1 - b0) / 2) continue
    const gap = Math.max(0, sign > 0 ? b0 - a1 : a0 - b1)
    const [c0, c1, e0, e1] = across ? [from.top, from.bottom, r.top, r.bottom] : [from.left, from.right, r.left, r.right]
    const aside = Math.max(0, e0 - c1, c0 - e1)
    const drift = Math.abs((e0 + e1) / 2 - (c0 + c1) / 2)
    const cost = gap + aside * 3 + drift * 0.3
    if (cost < least) {
      least = cost
      best = el
    }
  }
  return best
}
