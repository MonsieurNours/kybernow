// La barre de session dans la largeur de la session (docs/link-ui.md, « Barre étroite », « Menu « Plus » »), et la
// hauteur que prend un panneau ouvert dessous. Sans page ni Tauri : essayé par `node --test` (scripts/bar-fit.test.mjs).

/** La forme de la barre : étroite, le nombre de commandes passées dans « Plus », et le cran auquel elle est serrée. */
export type BarShape = { compact: boolean; overflow: number; tight: number }

/** Le dernier cran de la barre serrée (Bar.svelte, classes `t1` à `t6`). */
export const TIGHTEST = 6

/**
 * La forme suivante d'une barre de `width` points dans une session de `room` points, qui a `items` commandes que
 * « Plus » peut prendre ; nulle quand elle tient, ou qu'il n'y a plus rien à réduire. D'abord étroite, puis « Plus »
 * commande par commande, puis serrée cran par cran (8 points de marge de chaque côté).
 */
export function nextShape(s: BarShape, items: number, width: number, room: number): BarShape | null {
  if (!s.compact) return width > room - 12 ? { ...s, compact: true } : null
  if (width <= room - 16) return null
  if (s.overflow < items) return { ...s, overflow: s.overflow + 1 }
  if (s.tight < TIGHTEST) return { ...s, tight: s.tight + 1 }
  return null
}

/**
 * `run`, une fois à la fois : un appel pendant qu'il tourne le refait une fois à la fin. Deux mesures en même temps
 * resserreraient la barre plus qu'il ne faut.
 */
export function oneAtATime(run: () => Promise<void>): () => Promise<void> {
  let again = false
  let running: Promise<void> | null = null
  const loop = async () => {
    try {
      while (again) {
        again = false
        await run()
      }
    } finally {
      running = null
    }
  }
  return () => {
    again = true
    running ??= loop()
    return running
  }
}

/**
 * Le bas d'un menu ou d'un panneau, contenu caché compris : sa hauteur à l'écran est bornée par la fenêtre de la barre,
 * qui grandit d'après ce bas. Mesurer ce qui se voit la laisserait à sa taille de départ, le panneau coupé.
 */
export const contentBottom = (top: number, e: { scrollHeight: number; offsetHeight: number; clientHeight: number }) =>
  top + e.scrollHeight + e.offsetHeight - e.clientHeight
