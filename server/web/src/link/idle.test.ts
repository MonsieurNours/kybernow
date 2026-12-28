// « Vous êtes toujours là ? » côté page (docs/sessions-inactives.md) : ce que la page montre et ce qu'elle
// confirme à la Station, heure avancée à la main.
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { LiveSession } from './livesession.svelte'

const sent: { ms: number; shown: number | null }[] = []
let now = 0
let beats = 0

async function session(phase = 'live') {
  const { SessionIdle } = await import('./idle.svelte')
  const s = { phase, g: null, b: null, heartbeat: { idle: (ms: number, shown: number | null) => sent.push({ ms, shown }), now: () => beats++ } }
  const idle = new SessionIdle(s as unknown as LiveSession)
  idle.presence.imageShown()
  now = 28 * 60_000
  return { idle, s }
}

beforeEach(() => {
  sent.length = 0
  now = beats = 0
  vi.stubGlobal('navigator', { userAgent: '', languages: ['fr'], language: 'fr' })
  vi.stubGlobal('document', { documentElement: {}, addEventListener() {} })
  vi.spyOn(performance, 'now').mockImplementation(() => now)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

test("l'avis se montre, se compte, se confirme, et s'en va à la première action", async () => {
  const { idle } = await session()
  idle.apply({ id: 3, minutes: 30, ends_in: 120 })
  expect(idle.notice).toMatchObject({ id: 3, minutes: 28, left: 120 })
  expect(sent.at(-1)).toEqual({ ms: 28 * 60_000, shown: 3 })
  now += 15_000
  idle.tick()
  expect(idle.clock).toBe('1:45')
  idle.stay()
  expect(idle.notice).toBeNull()
  expect(sent.at(-1)).toEqual({ ms: 0, shown: null })
  expect(beats).toBe(1)
  // La réponse partie juste avant ne le fait pas revenir.
  idle.apply({ id: 3, minutes: 30, ends_in: 100 })
  expect(idle.notice).toBeNull()
})

test("sans image, l'avis n'est pas confirmé : la fin attend", async () => {
  const { idle } = await session('connecting')
  idle.apply({ id: 3, minutes: 30, ends_in: 120 })
  expect(idle.notice).toBeNull()
  expect(sent).toEqual([])
})

test("un enregistrement : pas de décompte ; réglage coupé : plus d'avis ; la fin", async () => {
  const { idle } = await session()
  idle.apply({ id: 3, minutes: 30, held: true })
  expect(idle.notice?.left).toBeNull()
  expect(idle.text).toContain('enregistre')
  idle.apply(null)
  expect(idle.notice).toBeNull()
  idle.apply({ minutes: 30, ended: true })
  expect(idle.ended).toBe(true)
  const { SessionIdle } = await import('./idle.svelte')
  expect(SessionIdle.endText('host', { minutes: 30 })).toBe('Session fermée après 30 minutes sans activité.')
})
