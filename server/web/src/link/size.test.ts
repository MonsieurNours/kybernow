// « Définition » du client web : comme cet écran, 4K au plus, sur mesure.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fit, h264Mode, screenMode, sizeChosen } from './size'

const on = (width: number, height: number, dpr: number, landscape = true) => {
  vi.stubGlobal('screen', { width, height })
  vi.stubGlobal('window', { devicePixelRatio: dpr })
  vi.stubGlobal('matchMedia', () => ({ matches: landscape }))
}
afterEach(() => vi.unstubAllGlobals())

describe('définition', () => {
  it('comme cet écran, tourné comme lui', () => {
    on(820, 1180, 2)
    expect(screenMode(120, { size: 'match', custom: null })).toEqual({ width: 2360, height: 1640, refresh: 120 })
    on(820, 1180, 2, false)
    expect(screenMode(60, { size: null, custom: null })).toEqual({ width: 1640, height: 2360, refresh: 60 })
  })
  it('au-delà de la 4K : entière seulement si on le demande', () => {
    on(2560, 1440, 2)
    expect(sizeChosen({ size: null, custom: null })).toBe('max4k')
    expect(screenMode(60, { size: null, custom: null })).toMatchObject({ width: 3840, height: 2160 })
    expect(screenMode(60, { size: 'match', custom: null })).toMatchObject({ width: 5120, height: 2880 })
  })
  it('sur mesure, paire et dans les limites', () => {
    on(1180, 820, 2)
    expect(screenMode(60, { size: 'custom', custom: { width: 1771, height: 1230 } })).toMatchObject({ width: 1770, height: 1230 })
    expect(fit(10, 99999)).toEqual({ width: 640, height: 4320 })
    expect(fit(640, 10)).toEqual({ width: 640, height: 480 })
    expect(sizeChosen({ size: 'custom', custom: null })).toBe('match')
  })
  it('H.264 : 4096 de large au plus, comme les apps', () => {
    expect(h264Mode({ width: 5120, height: 2880, refresh: 60 })).toEqual({ width: 4096, height: 2304, refresh: 60 })
    expect(h264Mode({ width: 3840, height: 2160, refresh: 120 })).toEqual({ width: 3840, height: 2160, refresh: 120 })
  })
})
