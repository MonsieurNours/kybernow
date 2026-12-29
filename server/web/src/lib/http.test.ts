import { afterEach, describe, expect, it, vi } from 'vitest'
import { isQuiet, NetworkError, send } from './http'

describe('send', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.useRealTimers()
  })

  it('Station injoignable : une erreur traduite, pas celle du navigateur', async () => {
    vi.stubGlobal('fetch', () => Promise.reject(new TypeError('Failed to fetch')))
    const e = await send('GET', '/api/status').catch((e) => e)
    expect(e).toBeInstanceOf(NetworkError)
    expect(e.status).toBe(0)
    expect(e.message).not.toContain('Failed to fetch')
    expect(isQuiet(e)).toBe(true)
  })

  it('une annulation reste une annulation', async () => {
    vi.stubGlobal('fetch', () => Promise.reject(new DOMException('stop', 'AbortError')))
    const e = await send('GET', '/api/status').catch((e) => e)
    expect(e).toBeInstanceOf(DOMException)
  })

  // Une Station figée : la connexion s'ouvre, la réponse ne vient jamais.
  const frozen = (_: string, i: RequestInit) => new Promise((_r, no) => i.signal!.addEventListener('abort', () => no(new DOMException('stop', 'AbortError'))))
  for (const [method, timeout, ms] of [['GET', undefined, 15_000], ['POST', undefined, 180_000], ['GET', 5000, 5000]] as const)
    it(`Station figée (${method}, ${ms / 1000} s) : injoignable, pas une attente sans fin`, async () => {
      vi.useFakeTimers()
      vi.stubGlobal('fetch', frozen)
      let e: unknown = 'attend'
      void send(method, '/api/x', undefined, { timeout }).catch((x) => (e = x))
      await vi.advanceTimersByTimeAsync(ms - 1)
      expect(e).toBe('attend')
      await vi.advanceTimersByTimeAsync(1)
      expect(e).toBeInstanceOf(NetworkError)
    })

  it('sans délai (installer une mise à jour) : on attend la Station', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('fetch', frozen)
    let e: unknown = 'attend'
    void send('POST', '/api/update/install', undefined, { timeout: 0 }).catch((x) => (e = x))
    await vi.advanceTimersByTimeAsync(3_600_000)
    expect(e).toBe('attend')
  })

  it('une attente longue de l’appelant garde son délai', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('fetch', frozen)
    const wait = new AbortController()
    let e: unknown = 'attend'
    void send('POST', '/api/share/wait', {}, { signal: wait.signal }).catch((x) => (e = x))
    await vi.advanceTimersByTimeAsync(600_000)
    expect(e).toBe('attend')
    wait.abort()
    await vi.advanceTimersByTimeAsync(0)
    expect(e).toBeInstanceOf(DOMException)
  })

  it('écriture : en-tête de la console et JSON', async () => {
    let init: RequestInit | undefined
    vi.stubGlobal('fetch', (_: string, i: RequestInit) => {
      init = i
      return Promise.resolve(new Response('{"ok":true}', { status: 200 }))
    })
    const { data, json } = await send('POST', '/api/x', { a: 1 }, { keepalive: true })
    expect(json).toBe(true)
    expect(data).toEqual({ ok: true })
    const h = init!.headers as Record<string, string>
    expect(h['x-kyber-admin']).toBe('1')
    expect(h['content-type']).toBe('application/json')
    expect(init!.keepalive).toBe(true)
  })
})
