import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { places } from './places'

let now = 10_000
beforeEach(() => vi.spyOn(performance, 'now').mockImplementation(() => now))
afterEach(() => vi.restoreAllMocks())
const ids = (l: { id: string }[]) => l.map((x) => x.id).join('')

it('une demande qui arrive ne prend pas le clic déjà parti', () => {
  const line = places<{ id: string; age: number }>((x) => x.age)
  const [a, b] = [{ id: 'a', age: 1 }, { id: 'b', age: 0 }]
  line.of([a])
  expect(line.steady()).toBe(false)
  now += 800
  expect(line.steady()).toBe(true)
  // Relue sans rien de neuf : le clic compte toujours.
  line.of([a])
  expect(line.steady()).toBe(true)
  // Une autre arrive, après celle déjà là ; puis la première s'en va.
  expect(ids(line.of([b, a]))).toBe('ab')
  expect(line.steady()).toBe(false)
  now += 800
  expect(ids(line.of([b]))).toBe('b')
  expect(line.steady()).toBe(false)
})
