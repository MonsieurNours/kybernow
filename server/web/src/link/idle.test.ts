// « Vous êtes toujours là ? » côté page (docs/sessions-inactives.md) : ce que la page montre et ce qu'elle
// confirme à la Station, heure avancée à la main.
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { LiveSession } from './livesession.svelte'

const sent: { ms: number; shown: number | null }[] = []
let now = 0
let beats = 0

async function session(phase = 'live') {
  const { SessionIdle } = await import('./idle.svelte')
  ;(await import('../lib/i18n/index.svelte')).i18n.lang = 'fr'
  const s = { phase, hostname: 'PC du salon', g: null, b: null, heartbeat: { idle: (ms: number, shown: number | null) => sent.push({ ms, shown }), now: () => beats++ } }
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
  expect(idle.presence.asked).toBe(true)
  idle.stay()
  expect(idle.presence.asked).toBe(false)
  expect(idle.notice).toBeNull()
  expect(sent.at(-1)).toEqual({ ms: 0, shown: null })
  expect(beats).toBe(1)
  // La réponse partie juste avant ne le fait pas revenir.
  idle.apply({ id: 3, minutes: 30, ends_in: 100 })
  expect(idle.notice).toBeNull()
})

test("onglet caché : prévenue par le titre et la notification permise, l'avis l'attend au retour", async () => {
  const { idle, s } = await session()
  const page = document as unknown as { visibilityState: string; title: string }
  page.visibilityState = 'hidden'
  page.title = 'PC du salon · KyberNow Link'
  const made: { title: string; closed: boolean; onclick?: () => void }[] = []
  class FakeNotification {
    static permission = 'granted'
    static requestPermission = vi.fn()
    closed = false
    constructor(public title: string) {
      made.push(this)
    }
    close() {
      this.closed = true
    }
  }
  vi.stubGlobal('Notification', FakeNotification)
  vi.stubGlobal('window', { focus: vi.fn() })
  idle.apply({ id: 3, minutes: 30, ends_in: 120 })
  idle.apply({ id: 3, minutes: 30, ends_in: 115 })
  expect(page.title).toMatch(/^PC du salon.*vous êtes toujours là/)
  expect(made).toHaveLength(1)
  expect(FakeNotification.requestPermission).not.toHaveBeenCalled()
  expect(sent.at(-1)?.shown).toBe(3)
  // Même une image arrêtée en arrière-plan : la session oubliée se ferme.
  s.phase = 'connecting'
  idle.tick()
  expect(idle.notice).not.toBeNull()
  // De retour sans image : l'avis ne se voit pas, la fin attend.
  page.visibilityState = 'visible'
  idle.look()
  expect(sent.at(-1)?.shown).toBeNull()
  expect(page.title).toBe('PC du salon · KyberNow Link')
  expect(made[0].closed).toBe(true)
  // De retour avec l'image : l'avis est dessus, le titre redevient le sien.
  page.visibilityState = 'hidden'
  s.phase = 'live'
  idle.apply({ id: 3, minutes: 30, ends_in: 60 })
  page.visibilityState = 'visible'
  idle.look()
  expect(idle.notice?.left).toBe(60)
  expect(page.title).toBe('PC du salon · KyberNow Link')
  // Un clic sur la notification vaut « Rester ».
  page.visibilityState = 'hidden'
  idle.look()
  made.at(-1)!.onclick!()
  expect(idle.notice).toBeNull()
  // Notification pas permise : le titre seul, sans rien demander.
  FakeNotification.permission = 'default'
  now += 28 * 60_000
  const before = made.length
  idle.apply({ id: 4, minutes: 30, ends_in: 120 })
  expect(made).toHaveLength(before)
  expect(page.title).toMatch(/toujours là/)
  expect(FakeNotification.requestPermission).not.toHaveBeenCalled()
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
