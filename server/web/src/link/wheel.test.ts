// Un cran de molette du navigateur fait un cran sur l'ordinateur (le moteur divise par 120).
import { expect, test } from 'vitest'
import { wheelScale } from './wheel'

const notches = (delta: number, mode: number, windowsChromium: boolean) => (delta * wheelScale(mode, windowsChromium, 800)) / 120

test('Chrome et Edge sous Windows : 100 px par cran', () => {
  expect(notches(100, 0, true)).toBeCloseTo(1)
  expect(notches(-1000, 0, true)).toBeCloseTo(-10)
})

test('Chrome sous Linux : 120 px par cran ; Mac : les pixels tels quels', () => {
  expect(notches(120, 0, false)).toBe(1)
  expect(wheelScale(0, false, 800)).toBe(1)
})

test('Firefox : trois lignes par cran, sous Windows aussi', () => {
  expect(notches(3, 1, false)).toBe(1)
})

test('une page : sa hauteur', () => {
  expect(wheelScale(2, true, 800)).toBe(800)
})
