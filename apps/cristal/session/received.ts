import { flushSync } from 'svelte'
import { swap } from '../../../brand/v3/produits/web/mouvement.js'

/** Une page remplace l'autre au même endroit : l'ancienne part, la surface change de taille, la neuve entre (1 : plus loin). */
export function turn(el: HTMLElement | undefined, change: () => void, direction: 1 | -1, items = ':scope > *') {
  if (!el) return change()
  swap(el, () => flushSync(change), { direction, items })
}

/** Le débit sur le curseur : chaque cran compte autant en bas qu'en haut. */
export const toPlace = (mbps: number, max: number) => Math.round((Math.log(mbps / 5) / Math.log(max / 5)) * 1000)
export const toMbps = (place: number, max: number) => Math.max(5, Math.round((5 * (max / 5) ** (place / 1000)) / 5) * 5)

/** Fait défiler le panneau, jamais l'image derrière lui, pour que `x` s'y lise en entier. */
export function reveal(x: Element | null | undefined, still = false) {
  const c = x?.closest('.ks-corps')
  if (!x || !c) return
  const a = x.getBoundingClientRect()
  const z = c.getBoundingClientRect()
  const low = a.bottom - z.bottom + 20
  const high = a.top - z.top - 8
  const d = high < 0 ? high : low > 0 ? Math.min(low, high) : 0
  c.scrollTo({ top: c.scrollTop + d, behavior: still ? 'auto' : 'smooth' })
}
