/** Les flèches d'un groupe de choix écrits à la main : elles y passent toutes, une valeur impossible comprise, qui ne se
 *  prend pas. Comme `Choice` ; ici la tabulation reste sur la valeur choisie, sinon sur la première. */
export function arrows(e: KeyboardEvent & { currentTarget: HTMLElement }) {
  const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>('[role=radio]')]
  const from = items.indexOf(document.activeElement as HTMLElement)
  if (!d || from < 0) return
  e.preventDefault()
  const to = items[(from + d + items.length) % items.length]
  to.focus()
  if (to.ariaDisabled !== 'true' && !to.ariaHasPopup) to.click()
}
