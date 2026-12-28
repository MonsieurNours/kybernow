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

/** Ce qui peut recevoir le focus dans une surface. */
export const FOCUSABLE = 'button:not([disabled]):not([tabindex="-1"]),input:not([disabled]),a[href],[tabindex="0"]'

/** Garde la tabulation dans `el` : du dernier au premier, et l'inverse. */
export function trap(el: HTMLElement, e: KeyboardEvent) {
  if (e.key !== 'Tab') return
  const all = [...el.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((x) => x.getClientRects().length > 0)
  if (!all.length) {
    e.preventDefault()
    return
  }
  const i = all.indexOf(document.activeElement as HTMLElement)
  if (e.shiftKey ? i <= 0 : i === all.length - 1) {
    e.preventDefault()
    all[e.shiftKey ? all.length - 1 : 0].focus()
  }
}
