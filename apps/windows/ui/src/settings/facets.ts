// Les symboles des produits dans un grand schéma.
import { mark } from '../../../../../brand/v3/produits/web/symboles.js'
import type { Tint } from '$cristal'

/** Un symbole posé dans un dessin SVG, son coin en (x, y) ; sans le trait de la coupe, comme dans la maquette. */
export const placed = (product: 'station' | 'link', tint: Tint, x: number, y: number) =>
  (mark(product, tint, { size: '100' }) as string).replace(/<path fill="none"[^>]*>/g, '').replace('<svg ', `<svg x="${x - 2}" y="${y - 2}" `)
