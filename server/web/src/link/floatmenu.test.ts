// La place du bouton flottant : celle gardée avant la 0.90 (le centre du bouton) donne la place la plus proche. `npm test`.
import { expect, it } from 'vitest'
import { buttonPlace, floatMenu } from './floatmenu.svelte'

it('place du bouton : neuve, d’avant la 0.90, illisible', () => {
  Object.assign(floatMenu.places, { neuf: { x: 1, y: 0.4 }, coin: { fx: 0.03, fy: 0.04 }, bord: { fx: 0.98, fy: 0.5 }, faux: { x: 7, y: 'a' } })
  expect(buttonPlace('neuf')).toEqual({ x: 1, y: 0.4 })
  expect(buttonPlace('coin')).toEqual({ x: 0, y: 0 })
  expect(buttonPlace('bord')).toEqual({ x: 1, y: 0.5 })
  expect(buttonPlace('faux')).toEqual({ x: 0, y: 0 })
  expect(buttonPlace('jamais vu')).toEqual({ x: 0, y: 0 })
})
