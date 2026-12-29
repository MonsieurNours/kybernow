import { expect, it } from 'vitest'
import { hole } from './hole'

const page = { width: 1280, height: 720 }
const place = { x: 262, y: 302, side: 330 }
/** Les quatre coins de la bande percée. */
const band = (rule: string) => rule.split(', ').slice(6, 10).map((p) => p.split(' ').map(parseFloat)) as [number, number][]
const inside = ([x, y]: [number, number], b: [number, number][]) => b.every(([ax, ay], i) => {
  const [bx, by] = b[(i + 1) % 4]
  return ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) * side(b) >= 0
})
const side = (b: [number, number][]) => Math.sign((b[1][0] - b[0][0]) * (b[2][1] - b[0][1]) - (b[1][1] - b[0][1]) * (b[2][0] - b[0][0]))

it('fermé, rien ne se voit au travers ; ouvert, toute la session', () => {
  const [a, b] = band(hole(0, place, page))
  expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeLessThan(0.1)
  const all = band(hole(1, place, page))
  for (const corner of [[0, 0], [1280, 0], [1280, 720], [0, 720]] as [number, number][]) expect(inside(corner, all)).toBe(true)
})

it('à mi-chemin, la bande passe par le bloc et laisse les coins couverts', () => {
  const half = band(hole(0.4, place, page))
  expect(inside([400, 325], half)).toBe(true)
  expect(inside([1270, 710], half) && inside([10, 710], half)).toBe(false)
})
