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
