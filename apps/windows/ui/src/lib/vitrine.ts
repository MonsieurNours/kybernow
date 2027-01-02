// KYBERNOW_VITRINE : un écran précis des maquettes 0.90, avec leurs données, pour le banc de comparaison
// (tests/maquettes/vitrine/CONTRAT.md). Il remplit le vrai modèle de l'app, puis montre ses vrais écrans.
// Chargé seulement par Vite en développement (main.ts) : absent des livraisons.

import { setAppearance } from '$cristal'
import { load, tx } from '$cristal/texts'
import { setLang } from './i18n/index.svelte'
import { available } from '../cristal/available.svelte'
import { demo } from '../cristal/demo'
import { homeAt } from '../../../../../brand/v3/produits/web/plongee.js'

type Ordi = { id: string; nom: string; systeme: string; enLigne: boolean; affichage: string; teinte: 'spectre' | 'glacier'; liste: string; image: string }
export type Langue = { console: { name: string }; personne: string; courriel: string; listes: { maison: string; studio: string }; ordinateurs: Garni[]; titres: Record<string, Titre>; appareils: { id: string; name: string; kind: string }[] }

const images = import.meta.glob('../../../../../docs/refonte-0.90/cristal/img/{jeu,jeu2,pro,pro2}.webp', { eager: true, query: '?url', import: 'default' }) as Record<string, string>
export const image = (nom: string) => Object.entries(images).find(([p]) => p.endsWith(`/${nom}`) || p.endsWith(`/${nom}.webp`))?.[1] ?? null

/** Ce qu'un écran change au modèle, puis les gestes qui y mènent. */
/** `prepare` : ce que l'app répondra ; une fonction reçoit les arguments. `pret` : ce qu'on attend avant le geste. */
export type Reponses = Record<string, unknown>
export type Decor = { r: Reponses; m: Modele; d: Langue; fr: boolean; image: (nom: string) => string | null }
export type Ecran = { prepare?: (x: Decor) => void; pret?: string; repos?: number; console?: boolean; rangee?: 'reading' | 'empty'; choisi?: string; modele?: (m: Modele) => void; gestes?: (g: Gestes) => Promise<void> | void }
export type Modele = { computers: Record<string, unknown>[]; accounts: Record<string, unknown>[] }
export type Gestes = { clic: (sel: string) => void; dit: (nom: string, charge: unknown) => void; attend: (ms: number) => Promise<void>; modele: Modele }

const ordi = (m: Modele, id: string) => m.computers.find((c) => c.id === id)!
const profil = (p: string) => (m: Modele) => void ((ordi(m, 'main').settings as Record<string, unknown>).profile = p)
const etape = (g: Gestes, phase: string) => g.dit('session-status', { id: 'main', phase, detail: null })
export const relie = async (g: Gestes) => {
  g.clic('.hero [data-act=connect]')
  await g.attend(0)
}
const ouvre = async (g: Gestes) => {
  await relie(g)
  g.dit('session-picture', 'main')
}
/** La connexion part, puis échoue : ce que l'ordinateur est devenu, et la raison. */
export const echoue = (raison: string, devient: Record<string, unknown>): Ecran => ({
  gestes: async (g) => {
    await relie(g)
    Object.assign(ordi(g.modele, 'main'), devient)
    g.dit('computers', structuredClone(g.modele.computers))
    await g.attend(0)
    g.dit('session-ended', { id: 'main', summary: { error: raison, median_ms: null, p95_ms: null, seconds: 0 } })
  },
})
/** Une connexion relancée depuis une page d'échec, à l'étape `phase`. */
const relance = (phase: string, encore?: (g: Gestes) => void | Promise<void>): Ecran => ({
  gestes: async (g) => {
    await echoue('-', {}).gestes!(g)
    await g.attend(400)
    g.clic('.page .kn-bt.primary')
    await g.attend(0)
    etape(g, phase)
    await encore?.(g)
  },
})

/** Le réveil est demandé, par un autre ordinateur. */
const endort = (m: Modele) => void Object.assign(ordi(m, 'attic'), { waking: true, wake_note: `${tx('link', 'titles.wake.par', { p: m.computers[1].name as string })} ${tx('link', 'titles.wake.attente')}` })
const ECRANS: Record<string, Ecran | undefined> = {
  'link.sans.accueil': {},
  'link.sans.accueil.bureau': { modele: profil('bureau') },
  'link.sans.accueil.max': { modele: profil('max') },
  'link.sans.accueil.auto': { modele: profil('auto') },
  'link.sans.accueil.mac': { choisi: 'studio' },
  'link.sans.travail': { choisi: 'montage' },
  'link.sans.eteint': { choisi: 'attic' },
  'link.sans.eteint.demande': { choisi: 'attic', modele: (m) => endort(m) },
  'link.sans.compte': { gestes: (g) => g.clic('.account button') },
  'link.sans.plus': { gestes: (g) => g.clic('.plus button') },
  // Deuxième étape : l'ordinateur a préparé l'écran.
  'link.sans.connexion': {
    gestes: async (g) => {
      await relie(g)
      await g.attend(400)
      etape(g, 'connecting')
    },
  },
  'link.sans.fin': {
    gestes: async (g) => {
      await ouvre(g)
      g.dit('session-shown', 'main')
      await g.attend(60)
      g.dit('session-ended', { id: 'main', summary: { error: null, median_ms: 9, p95_ms: 13, seconds: 60, requested: true } })
    },
  },
  'ajouter.ordi.x1': echoue('-', { online: false, wake: [] }),
  'ajouter.ordi.x2': echoue('-', { online: false }),
  'ajouter.ordi.x3': {
    gestes: async (g) => {
      await relie(g)
      etape(g, 'first_images')
      await g.attend(0)
      g.dit('session-ended', { id: 'main', summary: { error: tx('link', 'start.noPicture.theStationRestartedButThat'), median_ms: null, p95_ms: null, seconds: 0 } })
    },
  },
  'ajouter.ordi.c1': relance('connecting'),
  'ajouter.ordi.c3': relance('first_images', async (g) => {
    await g.attend(400)
    g.dit('session-station-restarting', { id: 'main' })
  }),
  'bienvenue.ordi.v0': { modele: (m) => void ((m.computers.length = 0), (m.accounts.length = 0)) },
}

/** Les jeux et les apps d'un ordinateur des données de démonstration, comme le cœur les rend (`titles_view`). */
type Titre = { nom: string; origine: string; origineNom: string; app: boolean; jaquette: string }
type Garni = Ordi & { titres: string[]; favoris: string[]; quand: Record<string, string> }
function rangee(o: Garni, titres: Record<string, Titre>, favoris: Set<string>) {
  const [premier, ...suite] = o.titres
  const ordre = [premier, ...suite.filter((k) => favoris.has(k)), ...suite.filter((k) => !favoris.has(k))]
  const apps = ordre.every((k) => titres[k].app)
  const sources = ['steam', 'epic', 'gog', 'ubisoft', 'app'].filter((x) => ordre.some((k) => titres[k].origine === x))
  return {
    shelf: 'ready',
    heading: tx('link', apps ? 'titles.apps' : 'titles.mixte'),
    can_launch: true,
    resume: premier,
    note: null,
    sources: sources.map((key) => ({ key, text: tx('link', `titles.sources.${key}`) })),
    titles: ordre.map((k) => ({ id: k, name: titres[k].nom, game: !titres[k].app, source: titres[k].origine, source_text: titres[k].origineNom, image: `/_vitrine/${titres[k].jaquette}`, favourite: favoris.has(k), when: o.quand[k], drawn: { initials: '', tint: 0, from: '#4A3FA8', to: '#231C5E' } })),
  }
}

/** L'ouverture de l'app, `t` millisecondes après sa première image. */
const demarre = (kind: 'normal' | 'first', t: number): Ecran => ({
  modele: kind === 'first' ? (m) => void ((m.computers.length = 0), (m.accounts.length = 0)) : undefined,
  prepare: kind === 'first' ? ({ r }) => void (r.welcome_state = { show: true, card: false, card_final: false, relay: '' }) : undefined,
  pret: kind === 'first' ? '.page h1' : undefined,
  repos: 0,
  gestes: async (g) => {
    const { opening, view } = demo
    const b = view!.block
    await g.attend(400)
    const at = { ...b.place }
    b.startup(kind, at, at)
    pose(t)
    opening!.phase = kind
    await g.attend(0)
    // Le banc fige les animations de la page : l'accueil est posé où le moteur le met à cet instant.
    const { opacity, shift } = homeAt(kind === 'first', t)
    Object.assign(document.querySelector<HTMLElement>('.ui')!.style, { animation: 'none', opacity, translate: `0 ${shift}px` })
  },
})
/** Le bloc avance de `t` millisecondes, puis s'arrête. */
function pose(t: number) {
  const raw = (demo.view as unknown as { raw: { tick: (now: number) => unknown; last: number | null } }).raw
  const tick = Object.getPrototypeOf(raw).tick
  raw.last = null
  for (let x = 0; x < t; x += 10) tick.call(raw, x)
  raw.tick = () => tick.call(raw, t)
  demo.view!.draw()
}
/** Une lecture qui dure : le trait passe dans la coupe du bloc éteint. */
const lent = (phase: 'slow' | 'long', beam: number): Ecran => ({
  repos: 300,
  gestes: async (g) => {
    const { opening, view } = demo
    await g.attend(400)
    await view!.picture(null)
    view!.block.setLife(0, 0)
    view!.block.beam(beam, 0)
    opening!.phase = phase
    while (!document.querySelector('.reading p')) await g.attend(17)
    document.querySelector('.reading')!.getAnimations().forEach((a) => a.finish())
  },
})

// ── Cet appareil comme écran ────────────────────────────────────────────────
const choisit = async (g: Gestes, ...clics: string[]) => {
  for (const c of ['.plus button', '.plus-menu [role=menuitem]:last-child', ...clics]) {
    g.clic(c)
    await g.attend(700)
  }
}
const recue = (g: Gestes, screen: boolean, reste = 60_400) => {
  const n = g.modele.computers[0].name as string
  const [quoi, a] = [screen ? 'ecran' : 'suite', document.documentElement.lang === 'fr' ? 'l’iPhone de Camille' : 'Camille’s iPhone']
  const D = (k: string) => tx('link', `titles.request.${k}`, { n, a })
  g.dit('near', { ask: { id: '1', computer: 'main', name: n, screen, place: 'right', title: D(quoi), text: D(`${quoi}T`), origin: D('par'), until: Date.now() + reste, adds: false, never: 'Ne plus demander' }, computers: ['main', 'montage', 'studio'] })
}
/** L'écran s'ouvre ; la barre « Arrêter » est celle de la session, posée par-dessus. */
async function devient(g: Gestes, cote: 0 | 1) {
  const n = g.modele.computers[0].name as string
  // Vite : l'accueil est caché pendant la session, et l'avis ne dure que 3,4 s.
  g.dit('near-open', { id: 'near', computer: 'main', name: n, place: cote ? 'right' : 'left' })
  await g.attend(400)
  g.dit('near-picture', image('pro2'))
  g.dit('session-picture', 'near')
  await g.attend(300)
  g.dit('session-shown', 'near')
  const { mount } = await import('svelte')
  const { default: AsDisplay } = await import('../session/AsDisplay.svelte')
  const sur = document.body.appendChild(document.createElement('div'))
  sur.style.cssText = 'position:fixed;inset:0;z-index:0;pointer-events:none;background:#000 center/cover'
  sur.style.backgroundImage = `url(${image('pro2')})`
  // La page de l'accueil est cachée pendant la session.
  document.querySelector<HTMLElement>('#app .kn')!.style.visibility = 'hidden'
  mount(AsDisplay, { target: sur, props: { text: tx('link', `titles.useAsDisplay.shown.${cote}`, { n }), stop: tx('link', 'titles.useAsDisplay.stop'), leaving: false, stirred: 0, onstop: () => {}, onrect: () => {}, onidle: () => {} } })
  await g.attend(700)
  return () => sur.remove()
}
Object.assign(ECRANS, {
  'link.ecran': { gestes: (g) => choisit(g) },
  'link.ecran.gauche': { gestes: (g) => choisit(g, '.near-offer .side [role=radio]') },
  'link.ecran.mac': { gestes: (g) => choisit(g, '.near-offer [data-id=studio]') },
  'link.ecran.actif': { gestes: async (g) => void (await devient(g, 1)) },
  'link.ecran.actif.gauche': { gestes: async (g) => void (await devient(g, 0)) },
  'link.ecran.fini': {
    gestes: async (g) => {
      ;(await devient(g, 1))()
      document.querySelector<HTMLElement>('#app .kn')!.style.visibility = ''
      g.dit('session-ended', { id: 'near', summary: { error: null }, near: { text: tx('link', 'titles.useAsDisplay.fin', { n: g.modele.computers[0].name as string }), image: image('pro2'), failed: false } })
      await g.attend(1500)
    },
  },
  'link.demande.ecran': { gestes: async (g) => (recue(g, true), await g.attend(700)) },
  'link.demande.suite': { gestes: async (g) => (recue(g, false), await g.attend(700)) },
  'link.demande.refus': {
    gestes: async (g) => {
      recue(g, false)
      await g.attend(700)
      g.clic('.near-ask .no button')
      await g.attend(700)
    },
  },
  'link.demande.expire': {
    gestes: async (g) => {
      recue(g, false, 1000)
      await g.attend(1000)
      g.dit('near', { ask: null, computers: [] })
      await g.attend(700)
    },
  },
  'link.demande.toujours': {
    gestes: async (g) => {
      recue(g, true)
      await g.attend(700)
      g.clic('.near-ask .acts button:nth-of-type(2)')
      await g.attend(0)
      g.dit('near-kept', g.modele.computers[0].name)
      await devient(g, 1)
    },
  },
} satisfies Record<string, Ecran>)

const eteint = { choisi: 'attic' }
const tout = (suite?: (g: Gestes) => void | Promise<void>): Ecran => ({
  gestes: async (g) => {
    g.clic('.titles .head button')
    await g.attend(700)
    await suite?.(g)
  },
})
const cherche = (q: string) => () => {
  const i = document.querySelector<HTMLInputElement>('.all input')!
  i.value = q
  i.dispatchEvent(new Event('input', { bubbles: true }))
}
for (const t of [0, 160, 320, 480, 640]) ECRANS[`demarrage.ordi.normal.${t}`] = demarre('normal', t)
for (const t of [0, 140, 280, 420, 560]) ECRANS[`demarrage.ordi.premier.${t}`] = demarre('first', t)
Object.assign(ECRANS, { 'demarrage.ordi.lent.0': demarre('normal', 0), 'demarrage.ordi.lent.2200': lent('slow', 200 / 1800), 'demarrage.ordi.lent.8300': lent('long', 1500 / 1800), 'demarrage.ordi.lent.9760': demarre('normal', 160), 'demarrage.ordi.lent.10240': demarre('normal', 640) })
const jaquette = (nom: string) => `.titles button[title="${nom}"]`
const etoile = (g: Gestes) => document.querySelector(jaquette('Col de Minuit'))?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })) ?? g
// Les mêmes écrans, avec la rangée des titres.
for (const [k, e] of Object.entries(ECRANS)) if (k.startsWith('link.sans.')) ECRANS[k.replace('.sans.', '.')] = e
Object.assign(ECRANS, {
  'link.lecture': { rangee: 'reading' },
  'link.vide': { rangee: 'empty' },
  'link.eteint': eteint,
  'link.eteint.titre': { ...eteint, gestes: async (g: Gestes) => {
      g.clic('.titles .resume button')
      await g.attend(0)
      endort(g.modele)
      g.dit('computers', structuredClone(g.modele.computers))
    },
  },
  'link.tout': tout(),
  'link.tout.source': tout((g) => {
    g.clic('.all .src [role=radio]:nth-of-type(2)')
    ;(document.activeElement as HTMLElement | null)?.blur()
  }),
  'link.tout.recherche': tout(cherche('col')),
  'link.tout.rien': tout(cherche('zzz')),
  'link.tout.travail': { ...tout(), choisi: 'montage' },
  'link.tout.studio': { ...tout(), choisi: 'studio' },
  ...Object.fromEntries(
    Object.entries({ '': [], '.titre': ['col'], '.reglage': ['codec'], '.rien': ['zzz'], '.un': ['quinconce'], '.suivant': ['ArrowDown', 'ArrowDown'], '.bas': ['ArrowUp'] }).map(([k, pas]) => [
      `link.palette${k}`,
      {
        console: true,
        gestes: async (g: Gestes) => {
          g.clic('.search button')
          await g.attend(700)
          const i = document.querySelector<HTMLInputElement>('.palette input')!
          for (const p of pas) {
            if (p.startsWith('Arrow')) i.dispatchEvent(new KeyboardEvent('keydown', { key: p, bubbles: true, cancelable: true }))
            else ((i.value = p), i.dispatchEvent(new Event('input', { bubbles: true })))
            await g.attend(500)
          }
        },
      },
    ]),
  ),
  'link.favori': { gestes: (g: Gestes) => void etoile(g) },
  'link.favori.enleve': {
    gestes: async (g: Gestes) => {
      etoile(g)
      await g.attend(200)
      etoile(g)
    },
  },
  'link.connexion.titre': {
    gestes: async (g: Gestes) => {
      g.clic(jaquette('Col de Minuit'))
      await g.attend(400)
      etape(g, 'connecting')
    },
  },
} satisfies Record<string, Ecran>)

export async function prepare(q: URLSearchParams): Promise<(app: unknown) => void> {
  const id = q.get('vitrine') ?? ''
  const fr = q.get('langue') !== 'en'
  Object.assign(ECRANS, (await import('../journey/vitrine')).ECRANS)
  const ecran = ECRANS[id]
  document.documentElement.lang = fr ? 'fr' : 'en'
  setLang(fr ? 'fr' : 'en')
  ;(window as unknown as { __KN_LANG: string }).__KN_LANG = fr ? 'fr' : 'en'
  setAppearance(q.get('theme') === 'clair' ? 'light' : 'dark')
  for (const k of Object.keys(available) as (keyof typeof available)[]) available[k] = true

  const d = (await (await fetch('/_vitrine/donnees.json')).json())[fr ? 'fr' : 'en'] as Langue
  const settings = { profile: 'jeu', codec: null, yuv444: null, mbps: null, reliable: null, max_4k: false, custom: null, displays: 'auto', vsync: true, mouse: 'auto', gamepad: 'xbox360', clipboard: true, audio: 'auto', battery: 'alleger', hdr: false }
  const modele: Modele = {
    computers: d.ordinateurs.map((o) => ({
      id: o.id,
      name: o.nom,
      host: '',
      port: 0,
      user: '',
      fingerprint: null,
      address: '',
      os: o.systeme,
      gpu: null,
      settings: { ...settings, profile: o.liste === 'studio' ? 'bureau' : 'jeu' },
      last: null,
      wake: [{ mac: '', broadcast: null, kind: 'ethernet', armed: true, name: '' }],
      online: o.enLigne,
      info: { hostname: '', os: o.systeme, gpu: null, station: null, virtual_display: { available: true, max_screens: 2 } },
      preview: image(o.image),
      line: o.affichage,
      account: o.liste === 'studio' ? { account: 'c', relay: '', station: o.id, name: o.nom, rights: ['session', 'admin'], owner: { kind: 'organization', id: 'studio', name: d.listes.studio }, mine: false, online: true } : null,
    })),
    accounts: [{ key: 'c', name: d.personne, email: d.courriel, relay: '' }],
  }
  await load(['link', 'games', 'settings'], fr ? 'fr' : 'en')
  ecran?.modele?.(modele)
  localStorage.clear()
  localStorage.setItem('kybernow.selected', ecran?.choisi ?? 'main')
  localStorage.setItem('kybernow.palette', JSON.stringify(['ti:main:valrouge', 'pc:studio', 'rg:pc:image:codec']))
  localStorage.setItem('kybernow.tints', JSON.stringify(Object.fromEntries(d.ordinateurs.map((o) => [o.id, o.teinte]))))

  const ecoutes = new Map<string, ((e: { payload: unknown }) => void)[]>()
  const dit = (nom: string, charge: unknown) => ecoutes.get(nom)?.forEach((f) => f({ payload: charge }))
  const reponses: Record<string, unknown> = {
    common_values: { manual_mbps: { min: 5, step: 5, max: 500, max_pyrowave: 2500, lg_tv_max: 100 }, max_sessions: 4, max_guests: 3, default_relay: 'share.kybernow.app', address_example: '192.168.1.24', admin_port: 31544 },
    snapshot: { computers: modele.computers, discovered: [], this_pc: { name: 'PC', gpu: '', hevc: true, hdr: false, width: 2560, height: 1440, refresh: 120, os: 'Windows 11' }, sessions: [], version: '' },
    lend_friends: [],
    ps_state: { accounts: [], consoles: ecran?.console ? [{ id: 'ps-1', host_id: '1', name: d.console.name, model: 'PS5', status: 'standby', accounts: [], address: '', running_app: null, chosen: null, free_accounts: 0, custom: false, hdr: false, waking: false, reaching: false, in_session: false, found: null }] : [], found: [], searched: true },
    account_list: modele.accounts,
    welcome_state: { show: false, card: false, card_final: false, relay: '' },
    app_info: { version: '', channel: 'stable', language: fr ? 'fr' : 'en', lang: fr ? 'fr' : 'en', update: null, battery: 'alleger' },
    home_hdr: false,
    near_state: { ask: null, computers: modele.computers.filter((c) => c.online).map((c) => c.id), waits: null },
    connect: { screens: 1, windowed: false },
  }
  // Ces planches montrent l'accueil sans la recherche ni les listes d'équipe, comparées avec `link.*`.
  if (/^(bienvenue|pret)/.test(id)) {
    available.palette = false
    modele.computers.splice(0, Infinity, ...modele.computers.filter((c) => !c.account))
  }
  ecran?.prepare?.({ r: reponses, m: modele, d, fr, image })
  const favoris = new Map(d.ordinateurs.map((o) => [o.id, new Set(o.favoris)]))
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === 'titles_view' || cmd === 'titles_favourite') {
      if (id.startsWith('link.sans.') || !/^(link|bienvenue|compte|demarrage)\./.test(id)) return null
      const o = d.ordinateurs.find((x) => x.id === args?.id)!
      if (ecran?.rangee) return { shelf: ecran.rangee, heading: '', can_launch: true, resume: null, note: null, sources: [], titles: [] }
      const f = favoris.get(o.id)!
      if (cmd === 'titles_favourite') f[args?.on ? 'add' : 'delete'](args?.title as string)
      return rangee(o, d.titres, f)
    }
    if (cmd === 'displays_info') {
      const c = modele.computers.find((x) => x.id === args?.id)
      return { enabled: true, shown: 'auto', count: 1, virtual_display: true, hdr: { shown: false, available: false, reason: null, kind: null }, hdr_on: false, plan: { custom: false, base: {}, width: 2560, height: 1440, refresh: 120, mbps: 55, label: '' }, line: c?.line }
    }
    const rep = reponses[cmd]
    return (typeof rep === 'function' ? await rep(args) : rep) ?? null
  }
  Object.assign(window, {
    __TAURI__: {
      core: { invoke },
      event: { listen: async (nom: string, f: (e: { payload: unknown }) => void) => (ecoutes.set(nom, [...(ecoutes.get(nom) ?? []), f]), () => {}) },
      window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) },
    },
  })

  // Les parcours, lus d'avance : ici, leur première lecture n'est pas ce qu'on compare.
  if (/^(ajouter|bienvenue|compte|pret|console|link\.(ecran|demande))/.test(id)) await import('../journey')
  if (id.startsWith('link.palette')) {
    // Les pages des réglages et leurs textes d'abord : la vitrine n'attend pas leur première lecture.
    const { page } = await import('../settings/page.svelte')
    page.mock = fr ? { moi: 'Ce Mac', lemoi: 'ce Mac' } : { moi: 'This Mac', lemoi: 'this Mac' }
    await Promise.all([import('../settings'), load(['settings'], fr ? 'fr' : 'en')])
  }
  return async () => {
    if (!ecran) {
      document.documentElement.dataset.vitrine = 'inconnue'
      return
    }
    const attend = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))
    const la = async (sel: string) => {
      for (let i = 0; i < 200 && !document.querySelector(sel); i++) await attend(17)
    }
    await document.fonts.ready
    await la(ecran.pret ?? (id.startsWith('bienvenue') ? '.page h1' : '.hero .line, .hero .wake'))
    await Promise.all([...document.images].map((i) => i.decode().catch(() => {})))
    // Au repos avant le geste : l'accueil ne rejoue pas son arrivée pendant la photo.
    await attend(/^(ajouter|compte|pret|console)/.test(id) ? 60 : 330)
    await ecran.gestes?.({ clic: (sel) => document.querySelector<HTMLElement>(sel)?.click(), dit, attend, modele })
    // Le banc clique à la souris dans les maquettes : pas d'anneau de focus. Ici, le geste est fait par le code.
    await attend(ecran.repos ?? (/^(ajouter|bienvenue|compte|pret|console)/.test(id) ? 620 : 50))
    // Un champ de texte garde le sien, à la souris aussi.
    if (/^(ajouter|compte|pret|console)/.test(id) || !document.activeElement?.matches('input')) (document.activeElement as HTMLElement | null)?.blur()
    document.documentElement.dataset.vitrine = 'prete'
  }
}
