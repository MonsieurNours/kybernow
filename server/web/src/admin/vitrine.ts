// KYBERNOW_VITRINE : montre un écran précis des maquettes 0.90 pour le banc de comparaison (tests/maquettes).
// Chargé seulement par Vite en développement (main.ts), absent des livraisons. Les vraies pages, posées sur de
// fausses réponses d'Admin ; rien ne sort de la page.
import { setAppearance } from '$cristal'
import { setLangChoice } from '../lib/i18n/index.svelte'

type Json = Record<string, any>
type Scene = { path?: string; api?: (d: Json) => Json; then?: (tools: Tools) => unknown; focus?: boolean }
type Tools = { click: (text: string | RegExp, scope?: string) => Promise<void>; type: (label: string, value: string) => Promise<void>; settle: () => Promise<void>; tel: boolean; low: boolean }

export async function prepare(q: URLSearchParams): Promise<() => Promise<void>> {
  const lang = q.get('langue') === 'en' ? 'en' : 'fr'
  const { NOW, scenes, answers } = await import('./vitrine-scenes')
  // Une date fixe, qui avance quand même : les horloges des pages restent les leurs.
  const from = Date.now()
  const Real = Date
  window.Date = class extends Real {
    constructor(...a: any[]) {
      super(...((a.length ? a : [NOW + Real.now() - from]) as [number]))
    }
    static now = () => NOW + Real.now() - from
  } as DateConstructor
  Object.defineProperty(navigator, 'languages', { value: [lang === 'fr' ? 'fr-FR' : 'en-GB'] })
  await setLangChoice(lang)
  setAppearance(q.get('theme') === 'clair' ? 'light' : 'dark')
  const all = await (await fetch('/_vitrine/donnees.json')).json()
  const id = q.get('vitrine') ?? ''
  const base = id.replace(/^admin2\.tel\./, 'admin2.').replace(/\.bas$/, '')
  const scene = (scenes(all[lang], lang) as Record<string, Scene>)[base]
  if (!scene) document.documentElement.dataset.vitrine = 'inconnue'
  const table: Json = { ...answers(all[lang], lang), ...scene?.api?.(answers(all[lang], lang)) }
  // Les essais (tests/comportement.mjs) changent les réponses en route et lisent ce qui est parti.
  const sent: unknown[] = []
  Object.assign(window, { vitrine: { table, sent } })
  window.fetch = async (input, init) => {
    const url = new URL(typeof input === 'string' ? input : input instanceof URL ? input.href : input.url, location.href)
    if (init?.method && init.method !== 'GET') sent.push([init.method, url.pathname, init.body ? JSON.parse(String(init.body)) : null])
    // Une Station figée : elle ne répond jamais.
    if (table[url.pathname] === 'muette') return new Promise((_, no) => init?.signal?.addEventListener('abort', () => no(new DOMException('', 'AbortError'))))
    const answer = typeof table[url.pathname] === 'function' ? table[url.pathname](table) : table[url.pathname]
    const { __status, ...body } = Array.isArray(answer) ? { __status: 0 } : (answer ?? { __status: 404, error: 'vitrine' })
    return new Response(JSON.stringify(Array.isArray(answer) ? answer : body), { status: __status || 200, headers: { 'content-type': 'application/json' } })
  }
  window.open = () => null
  // Les maquettes n'ont pas encore les quatre groupes à lire à l'ami (Prints.svelte) : la photo les cache, un essai vérifie
  // qu'ils sont là (tests/comportement.mjs). À retirer quand les maquettes les montreront.
  document.head.insertAdjacentHTML('beforeend', '<style id="sans-groupes">.prints { display: none !important }</style>')
  location.hash = `/${scene?.path ?? ''}`
  const settle = () => new Promise<void>((r) => setTimeout(r, 40))
  const tools: Tools = {
    tel: id.startsWith('admin2.tel.'),
    low: id.endsWith('.bas'),
    settle,
    async click(text, scope = 'body') {
      const el = [...document.querySelectorAll<HTMLElement>(`${scope} :is(button, a, summary, [role=switch], label)`)].find((b) => (typeof text === 'string' ? b.textContent!.trim() === text || b.getAttribute('aria-label') === text : text.test(b.textContent! + (b.getAttribute('aria-label') ?? ''))))
      if (!el) throw new Error(`vitrine : pas de commande « ${text} »`)
      el.click()
      await settle()
    },
    async type(label, value) {
      const l = [...document.querySelectorAll('label')].find((x) => x.textContent!.trim() === label)
      const input = l && ((l as HTMLLabelElement).control as HTMLInputElement | null)
      if (!input) throw new Error(`vitrine : pas de champ « ${label} »`)
      input.value = value
      input.dispatchEvent(new Event('input', { bubbles: true }))
      await settle()
    },
  }
  return async () => {
    await document.fonts.ready
    for (let i = 0; i < 6; i++) await settle()
    await scene?.then?.(tools)
    await settle()
    await Promise.all([...document.images].map((i) => i.decode().catch(() => {})))
    if (!scene?.focus) (document.activeElement as HTMLElement | null)?.blur()
    // La maquette montre la question avec l'anneau sur l'action ; elle s'ouvre sur « Annuler » (Confirm.svelte), un Maj + Tab y mène.
    else document.querySelector<HTMLElement>('[role=group] .act button')?.focus({ preventScroll: true })
    if (id.endsWith('.bas') && document.documentElement.scrollHeight > innerHeight + 7) scrollTo(0, document.documentElement.scrollHeight)
    if (scene) document.documentElement.dataset.vitrine = 'prete'
  }
}
