import { expect, it } from 'vitest'
import { typeset } from './index.svelte'

it('l’apostrophe des fichiers devient courbe entre deux lettres, et seulement là', () => {
  expect(typeset({ a: "L'image de l'ordinateur", b: { c: "d'{name}", d: "'mot'", e: '5\' de pause' } })).toEqual({ a: 'L’image de l’ordinateur', b: { c: 'd’{name}', d: "'mot'", e: "5' de pause" } })
})
