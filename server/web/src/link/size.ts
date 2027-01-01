// La taille de l'écran que l'ordinateur crée pour cet appareil. Sans page : essayé tel quel.

export interface Mode {
  width: number
  height: number
  refresh: number
}

/** « Définition » (docs/link-ui.md) : comme cet écran, 4K au plus, ou sur mesure. */
export type Size = 'match' | 'max4k' | 'custom'
export interface SizeChoice {
  /** null : jamais choisie. Comme cet écran, sauf au-delà de la 4K. */
  size: Size | null
  custom: { width: number; height: number } | null
}

/** Paire, dans les limites de l'écran virtuel et de ce qu'un navigateur décode. */
export const fit = (width: number, height: number) => ({
  width: Math.min(7680, Math.max(640, Math.round(width) || 1920)) & ~1,
  height: Math.min(4320, Math.max(480, Math.round(height) || 1080)) & ~1,
})

/** L'H.264 s'arrête à 4096 de large sur la carte graphique de l'ordinateur (`apps/core/src/plan.rs`). */
export function h264Mode(m: Mode): Mode {
  const k = Math.min(1, 4096 / m.width, 4096 / m.height)
  return k === 1 ? m : { width: Math.floor(m.width * k) & ~1, height: Math.floor(m.height * k) & ~1, refresh: m.refresh }
}

const over4k = (w: number, h: number) => Math.max(w, h) > 3840 || Math.min(w, h) > 2160

/** Le choix qui vaut, pour la page des réglages. */
export function sizeChosen(c: SizeChoice): Size {
  if (c.size === 'custom' && !c.custom) return 'match'
  const own = screenMode(60, { size: 'match', custom: null })
  return c.size ?? (over4k(own.width, own.height) ? 'max4k' : 'match')
}

/** La taille à demander à l'ordinateur, en pixels réels et en nombres pairs. */
export function screenMode(refresh: number, c: SizeChoice): Mode {
  if (c.size === 'custom' && c.custom) return { ...fit(c.custom.width, c.custom.height), refresh }
  const dpr = window.devicePixelRatio || 1
  let w = Math.round(screen.width * dpr)
  let h = Math.round(screen.height * dpr)
  // Écran tourné : la largeur suit l'orientation actuelle.
  const landscape = typeof matchMedia === 'function' && matchMedia('(orientation: landscape)').matches
  if (landscape !== w >= h) [w, h] = [h, w]
  const scale = c.size === 'match' ? 1 : Math.min(1, 3840 / Math.max(w, h), 2160 / Math.min(w, h))
  w = Math.round((w * scale) / 2) * 2
  h = Math.round((h * scale) / 2) * 2
  return { width: w, height: h, refresh }
}
