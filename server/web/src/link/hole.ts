// L'ouverture du bloc en images (docs/plongee.md, « Niveau 2 », étape 3) : la bande que les deux moitiés découvrent.
import type { Place } from '../../../../brand/v3/produits/web/plongee.js'

/** La règle `clip-path` d'une page percée de cette bande. `top` : ce dont la page a défilé ; `end` : sa hauteur. */
export function hole(opening: number, { x, y, side }: Place, page: { width: number; height: number; top?: number; end?: number }): string {
  const { width: w, height: h, top = 0, end = h } = page
  const r = Math.SQRT1_2
  const f = opening ** 1.7
  const g = opening ** 1.2
  const [cx, cy] = [x + (w / 2 - x) * g, y + (h / 2 - y) * g]
  const corners = [[0, 0], [w, 0], [w, h], [0, h]]
  const far = (sign: 1 | -1) => Math.max(...corners.map(([a, b]) => Math.abs(a - cx + sign * (b - cy)))) * r + 4
  const half = f * far(1)
  const long = 0.659 * side * (1 + (Math.max(1.45, far(-1) / (0.659 * side)) - 1) * f)
  const at = (a: number, b: number) => `${(cx + (a + b) * r).toFixed(1)}px ${(cy + (b - a) * r + top).toFixed(1)}px`
  const all = Math.max(end, h + top)
  return `polygon(evenodd, 0 0, ${w}px 0, ${w}px ${all}px, 0 ${all}px, 0 0, ${at(long, -half)}, ${at(long, half)}, ${at(-long, half)}, ${at(-long, -half)}, ${at(long, -half)})`
}
