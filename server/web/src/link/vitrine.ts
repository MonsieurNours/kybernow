// KYBERNOW_VITRINE : montre un écran précis des maquettes 0.90 pour le banc (tests/maquettes). Chargé seulement par Vite
// en développement (main.ts), absent des livraisons. Les vraies pages, posées sur de fausses réponses d'Admin.
import { setAppearance } from '$cristal'
import picture from '../../../../docs/refonte-0.90/cristal/img/jeu.webp?url'
import { setLangChoice } from '../lib/i18n/index.svelte'
import { loadSessionTexts } from './text'

type Json = Record<string, any>
const pause = (ms = 40) => new Promise<void>((r) => setTimeout(r, ms))

export async function prepare(q: URLSearchParams): Promise<() => Promise<void>> {
  const lang = q.get('langue') === 'en' ? 'en' : 'fr'
  const T = (fr: string, en: string) => (lang === 'fr' ? fr : en)
  Object.defineProperty(navigator, 'languages', { value: [lang === 'fr' ? 'fr-FR' : 'en-GB'] })
  Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36' })
  localStorage.clear()
  await setLangChoice('auto')
  setAppearance(q.get('theme') === 'clair' ? 'light' : 'dark')
  const low = !!q.get('vitrine')?.endsWith('.bas')
  const id = (q.get('vitrine') ?? '').replace(/\.bas$/, '')
  const both = (await (await fetch('/_vitrine/donnees.json')).json()) as Json
  const d = both[lang] as Json
  // Pendant la session : les commandes communes, sur la session de démonstration des maquettes (celle de l'app Windows).
  if (id.startsWith('session.') || id === 'web.session') {
    await loadSessionTexts(lang)
    await (await import('./vitrine-session')).show(q, both)
    return new Promise(() => {})
  }
  const image = await (await fetch(picture)).blob()
  // Le moteur de Kyber n'est pas là : ce que ce navigateur lirait. Sans réponse, son serveur d'image est arrêté.
  const codecs = [{ codec: 'hevc', yuv444: true, hardware: true }, { codec: 'h264', yuv444: false, hardware: true }].slice(id === 'web.decode' ? 1 : 0)
  ;(globalThis as Json).vitrineCodecs = () => (id === 'web.moteur' ? Promise.reject(new Error('vitrine')) : Promise.resolve(codecs))
  localStorage.setItem('kybernow.ecran.prefs', JSON.stringify({ profile: 'jeu', ...(id === 'web.decode' ? { codec: 'hevc' } : {}) }))
  // L'écran est celui de la page, à 60 Hz.
  Object.defineProperty(screen, 'width', { value: innerWidth })
  Object.defineProperty(screen, 'height', { value: innerHeight })
  const table: Json = {
    '/api/web/ticket': { token: 'x' },
    '/api/stream/prepare': { virtual_display: true, kyber_port: 1, heartbeat_seconds: 5 },
    '/api/stream/heartbeat': { active: true, end: false },
    '/api/session': { configured: true, authenticated: !['web.mdp', 'web.faux'].includes(id), hostname: d.ordinateurs[0].nom, platform: 'windows', version: d.version },
    '/api/login': { __status: 401, error: '' },
    '/api/status': { activity: { live: null, last: null } },
    '/api/stream/info': { os: d.ordinateurs[0].systeme, virtual_display: { available: true } },
  }
  window.fetch = async (input) => {
    const url = new URL(typeof input === 'string' ? input : input instanceof URL ? input.href : input.url, location.href)
    if (url.pathname === '/api/stream/preview') return new Response(image, { headers: { 'content-type': 'image/webp' } })
    // La connexion s'arrête à la deuxième étape : le moteur ne vient jamais.
    const { __status, ...body } = table[url.pathname] ?? { __status: 404, error: 'vitrine' }
    return new Response(JSON.stringify(body), { status: __status || 200, headers: { 'content-type': 'application/json' } })
  }
  const click = async (text: string) => {
    const el = [...document.querySelectorAll<HTMLElement>('button, a')].find((b) => b.textContent!.trim() === text)
    if (!el) throw new Error(`vitrine : pas de commande « ${text} »`)
    el.click()
    await pause()
  }
  const settings = () => click(T('Réglages', 'Settings'))
  const ACTS: Record<string, () => unknown> = {
    'web.connexion': () => click(T('Se connecter', 'Connect')),
    'web.faux': async () => {
      const input = document.querySelector<HTMLInputElement>('input[name=password]')!
      input.value = 'motdepasse'
      input.dispatchEvent(new Event('input', { bubbles: true }))
      await click(T('Continuer', 'Continue'))
    },
    'web.reglages': settings,
    'web.nav': () => click(T('Ce que ce navigateur sait faire', 'What this browser can do')),
  }
  return async () => {
    await document.fonts.ready
    for (let i = 0; i < 8; i++) await pause()
    // Avant le mot de passe, la Station ne donne aucune image : la vraie page n'a que le bloc. La maquette en montre une.
    if (['web.mdp', 'web.faux'].includes(id)) await (await import('./dive.svelte')).show(URL.createObjectURL(image))
    await ACTS[id]?.()
    await pause()
    if (!['web.reglages', 'web.nav'].includes(id)) (document.activeElement as HTMLElement | null)?.blur()
    if (low) for (const e of document.querySelectorAll('.rows')) e.scrollTop = Math.ceil(e.scrollTop + document.querySelector('.set.last')!.getBoundingClientRect().bottom + 36 - innerHeight)
    document.documentElement.dataset.vitrine = 'prete'
  }
}
