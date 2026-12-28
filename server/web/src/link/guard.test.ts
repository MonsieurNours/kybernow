// La garde et la molette : ce qui part vraiment au moteur, selon le navigateur, la cible et la Station
// (`wheel.test.ts` : le calcul seul).
import { afterEach, beforeEach, expect, test, vi } from 'vitest'

const CHROME_WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36'
const CHROME_LINUX = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36'
const FIREFOX_WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:150.0) Gecko/20100101 Firefox/150.0'

class FakeWheel {
  static DOM_DELTA_PIXEL = 0
  static DOM_DELTA_LINE = 1
  static DOM_DELTA_PAGE = 2
  constructor(
    public type: string,
    public init: { deltaX: number; deltaY: number; deltaMode: number },
  ) {}
}

const sent: { deltaX: number; deltaY: number; deltaMode: number }[] = []
const canvas = { dispatchEvent: (e: FakeWheel) => sent.push(e.init) } as unknown as HTMLElement
const touchLayer = {} as HTMLElement
let wheel: (e: unknown) => void

/** Installe la garde comme le fait Session.svelte, dans ce navigateur, face à cette Station. */
async function install(userAgent: string, platform: string, mouse = true) {
  vi.resetModules()
  vi.stubGlobal('navigator', { userAgent, languages: ['fr'], language: 'fr' })
  const { installInputGuard } = await import('./guard')
  installInputGuard({
    isVideo: (t) => t === canvas || t === touchLayer,
    canvas: () => canvas,
    onRelease: () => {},
    allowed: () => ({ keyboard: true, mouse }),
    platform: () => platform,
  })
}

/** Ce que le navigateur donne ; rend vrai si l'événement d'origine va au moteur tel quel. */
function scroll(deltaX: number, deltaY: number, { deltaMode = 0, target = canvas as unknown } = {}): boolean {
  let passes = true
  wheel({ isTrusted: true, target, deltaMode, deltaX, deltaY, preventDefault() {}, stopImmediatePropagation: () => (passes = false) })
  return passes
}

beforeEach(() => {
  sent.length = 0
  const noop = { addEventListener() {}, removeEventListener() {} }
  vi.stubGlobal('window', { ...noop, innerHeight: 800, addEventListener: (type: string, fn: never) => type === 'wheel' && (wheel = fn) })
  vi.stubGlobal('document', { ...noop, documentElement: {}, body: {} })
  vi.stubGlobal('WheelEvent', FakeWheel)
})
afterEach(() => vi.unstubAllGlobals())

test('Chrome sous Windows : dix crans font dix crans', async () => {
  await install(CHROME_WINDOWS, 'linux')
  expect(scroll(0, 100)).toBe(false)
  expect(sent).toEqual([{ deltaX: 0, deltaY: expect.closeTo(120), deltaMode: 0, bubbles: true, cancelable: true }])
})

test('Chrome sous Linux : la molette passe telle quelle, sans copie', async () => {
  await install(CHROME_LINUX, 'linux')
  expect(scroll(30, 120)).toBe(true)
  expect(sent).toEqual([])
})

test('la couche tactile : renvoyée à la toile', async () => {
  await install(CHROME_LINUX, 'linux')
  expect(scroll(0, 120, { target: touchLayer })).toBe(false)
  expect(sent).toMatchObject([{ deltaX: 0, deltaY: 120 }])
})

test('Firefox : les lignes en pixels', async () => {
  await install(FIREFOX_WINDOWS, 'macos')
  scroll(0, 3, { deltaMode: 1 })
  scroll(0, 100)
  expect(sent).toMatchObject([{ deltaY: 120, deltaMode: 0 }])
})

test('Station Windows : l’horizontale retournée, la verticale non', async () => {
  await install(CHROME_LINUX, 'windows')
  expect(scroll(120, 60)).toBe(false)
  expect(sent).toMatchObject([{ deltaX: -120, deltaY: 60 }])
  // Rien à l'horizontale : rien à retourner.
  expect(scroll(0, 120)).toBe(true)
})

test('Stations Linux et Mac : positif vers la droite', async () => {
  for (const platform of ['linux', 'macos']) {
    await install(CHROME_WINDOWS, platform)
    scroll(100, 0)
  }
  expect(sent).toMatchObject([{ deltaX: expect.closeTo(120) }, { deltaX: expect.closeTo(120) }])
})

test('sans la souris, ou hors de l’image : rien ne part', async () => {
  await install(CHROME_WINDOWS, 'linux', false)
  expect(scroll(0, 100)).toBe(false)
  await install(CHROME_WINDOWS, 'linux')
  expect(scroll(0, 100, { target: {} })).toBe(true)
  expect(sent).toEqual([])
})
