// Ctrl + clic, Maj + clic : le modificateur part avant le clic, et une fois
// (docs/link-ui.md, « Modificateurs et clics »).
import { expect, test } from 'vitest'
import { missingModifiers, otherSide } from './keyswap'

const none = { ctrlKey: false, shiftKey: false, altKey: false }
const held = (...codes: string[]) => (c: string) => codes.includes(c)

test('ce qui manque, la gauche', () => {
  expect(missingModifiers(none, false, held(), false)).toEqual([])
  expect(missingModifiers({ ...none, ctrlKey: true, shiftKey: true }, false, held(), false)).toEqual(['ControlLeft', 'ShiftLeft'])
})

test("déjà tenu, d'un côté ou de l'autre", () => {
  expect(missingModifiers({ ...none, ctrlKey: true }, false, held('ControlLeft'), false)).toEqual([])
  expect(missingModifiers({ ...none, ctrlKey: true }, false, held('ControlRight'), false)).toEqual([])
})

test('AltGr n’est pas Ctrl', () => {
  expect(missingModifiers({ ...none, ctrlKey: true, altKey: true }, true, held(), false)).toEqual([])
})

test('face à un Mac, Ctrl part en ⌘', () => {
  expect(missingModifiers({ ...none, ctrlKey: true }, false, held(), true)).toEqual(['MetaLeft'])
  expect(missingModifiers({ ...none, ctrlKey: true }, false, held('MetaRight'), true)).toEqual([])
})

test('l’autre côté', () => {
  expect(otherSide('ControlLeft')).toBe('ControlRight')
  expect(otherSide('ShiftRight')).toBe('ShiftLeft')
  expect(otherSide('KeyA')).toBe('KeyA')
})
