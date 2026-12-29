import { afterEach, beforeEach, expect, it, vi } from 'vitest'

/** Une sortie d'essai : ce qui part, à quel niveau, et ce qui est coupé. */
let log: string[] = []
let contexts = 0
class FakeContext {
  state = 'running'
  currentTime = 0
  destination = {}
  constructor() { contexts++ }
  suspend() { this.state = 'suspended'; log.push('repos'); return Promise.resolve() }
  resume() { this.state = 'running'; return Promise.resolve() }
  decodeAudioData(b: { name: string }) { return Promise.resolve(b) }
  createGain() { return { gain: { value: 1, setValueAtTime() {}, linearRampToValueAtTime() {} }, connect() {} } }
  createBufferSource() {
    let out: { gain: { value: number } }
    const s = { buffer: null as unknown as { name: string }, onended: null, connect(g: typeof out) { out = g; return g }, start() { log.push(`${s.buffer.name} ${out.gain.value.toFixed(2)}`) }, stop() { log.push(`coupe ${s.buffer.name}`) } }
    return s
  }
}
let page: EventTarget
let store: Map<string, string>
let m: typeof import('./sounds.svelte')
const settle = () => vi.advanceTimersByTimeAsync(0)

beforeEach(async () => {
  vi.useFakeTimers()
  vi.resetModules()
  log = []
  contexts = 0
  page = new EventTarget()
  store = new Map()
  vi.stubGlobal('addEventListener', page.addEventListener.bind(page))
  vi.stubGlobal('removeEventListener', page.removeEventListener.bind(page))
  vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v), removeItem: (k: string) => store.delete(k) })
  vi.stubGlobal('AudioContext', FakeContext)
  vi.stubGlobal('fetch', async (url: string) => ({ ok: true, arrayBuffer: async () => ({ name: /(\w+)\.flac/.exec(url)![1] }) }))
  m = await import('./sounds.svelte')
  m.useSounds(['pass', 'back', 'knock', 'clap', 'snag'])
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})
const click = async () => { page.dispatchEvent(new Event('click')); await settle() }

it('allumés d’office, muets avant le premier clic', async () => {
  expect(m.sounds.on).toBe(true)
  m.play('pass')
  expect([contexts, log]).toEqual([0, []])
  await click()
  await click()
  m.play('pass')
  expect([contexts, log]).toEqual([1, ['pass 1.00']])
})

it('jamais deux à la fois : le nouveau coupe l’ancien', async () => {
  await click()
  m.play('pass')
  m.play('snag')
  expect(log).toEqual(['pass 1.00', 'coupe pass', 'snag 1.00'])
})

it('en session : Toc toc et Clap seuls, 12 dB plus bas ; micro allumé, rien', async () => {
  await click()
  let mic = false
  m.inSession({ mic: () => mic })
  for (const s of ['pass', 'back', 'snag', 'clap'] as const) m.play(s)
  expect(log).toEqual(['clap 0.25'])
  mic = true
  m.play('knock')
  expect(log).toEqual(['clap 0.25'])
  m.inSession(null)
  m.play('back')
  expect(log.at(-1)).toBe('back 1.00')
})

it('le micro s’allume : le son déjà parti s’arrête', async () => {
  await click()
  m.play('pass')
  m.hush()
  m.hush()
  expect(log).toEqual(['pass 1.00', 'coupe pass'])
})

it('Toc toc : une fois par demande, trois secondes d’écart', async () => {
  await click()
  const knock = m.knocker()
  knock(['a'])
  knock(['a'])
  knock(['a', 'b'])
  expect(log).toEqual(['knock 1.00'])
  await vi.advanceTimersByTimeAsync(3000)
  knock(['a', 'b'])
  expect(log.filter((l) => l.startsWith('knock'))).toHaveLength(1)
  knock(['a', 'b', 'c'], true)
  knock(['a', 'b', 'c'])
  expect(log.filter((l) => l.startsWith('knock'))).toHaveLength(1)
  knock(['d'])
  expect(log.filter((l) => l.startsWith('knock'))).toHaveLength(2)
})

it('coupés : gardé dans le navigateur, et aucune sortie ouverte', async () => {
  m.setSounds(false)
  expect(store.get('kybernow.sounds')).toBe('off')
  await click()
  m.play('pass')
  expect([contexts, log]).toEqual([0, []])
  // Rallumés : le clic qui le demande suffit.
  m.setSounds(true)
  await settle()
  m.play('pass')
  expect(log).toEqual(['pass 1.00'])
  expect(store.has('kybernow.sounds')).toBe(false)
})

it('la sortie est rendue après cinq secondes, et revient', async () => {
  await click()
  m.play('pass')
  await vi.advanceTimersByTimeAsync(5000)
  expect(log).toEqual(['pass 1.00', 'repos'])
  m.play('back')
  await settle()
  expect(log.at(-1)).toBe('back 1.00')
})
