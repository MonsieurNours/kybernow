// Les écrans `session.*` du banc : le catalogue des maquettes (tests/maquettes/catalogue/session.json) dit
// la situation et les gestes, rejoués ici sur les vrais composants. Développement seulement.

import type { NoticeFacts } from '$cristal/session'
import { followNotice } from './follow'
import { asked, cancelled, takenBack } from './loan'
import { mount } from 'svelte'
import { setAppearance } from '$cristal'
import { load, tx } from '$cristal/texts'
import type { Panel } from '$cristal/session'
import catalogue from '../../../../../tests/maquettes/catalogue/session.json'
import moves from '../../../../../tests/maquettes/mouvements.json'
import { Demo, type Data } from './demo.svelte'
import Vitrine from './Vitrine.svelte'

type Screen = { depuis?: string; params?: string; etapes?: string[]; repos?: number; choix?: { menu?: string } }
const screens = catalogue.ecrans as unknown as Record<string, Screen>

/** Un écran qui part d'un autre rejoue d'abord ses gestes, comme le banc. */
function unfold(id: string): Screen | null {
  const e = screens[id]
  if (!e) return null
  if (!e.depuis) return e
  const base = unfold(e.depuis)
  if (!base) return null
  const { repos, ...rest } = base
  return { ...rest, ...e, etapes: [...(base.etapes ?? []), ...(repos ? [`attend:${repos}`] : []), ...(e.etapes ?? [])] }
}

const PANELS: Record<string, Panel> = { ordi: 'computer', stats: 'stats', image: 'picture', son: 'sound', commandes: 'controls', partage: 'share', fin: 'leave' }
const images = import.meta.glob('../../../../../docs/refonte-0.90/cristal/img/{jeu,jeu2,pro2}.webp', { eager: true, query: '?url', import: 'default' }) as Record<string, string>
const image = (n: string) => Object.entries(images).find(([p]) => p.endsWith(`/${n}.webp`))![1]

/** Les gestes de la maquette, dits à la vraie page : par ses boutons quand ils existent, par ses fonctions sinon. */
function play(d: Demo, step: string) {
  const press = (sel: string, i = 0) => {
    const el = document.querySelectorAll<HTMLElement>(sel)[i]
    if (!el) throw new Error(`rien à toucher : ${sel} (${step})`)
    el.click()
  }
  const button = (parent: string, text: string) => {
    const el = [...document.querySelectorAll<HTMLElement>(`${parent} button`)].find((b) => b.textContent?.trim() === text)
    if (!el) throw new Error(`pas de bouton « ${text} » (${step})`)
    el.click()
  }
  const has = (x: string) => step.includes(x)
  const pan = /data-a=pan\]\[data-v=(\w+)\]/.exec(step)
  if (pan) return press(`.ks-barre [data-pan=${PANELS[pan[1]]}]`)
  if (has('[data-a=fin]')) return press('.ks-barre .ks-fin')
  if (has('data-a=onglet')) return press('.ks-ong [role=radio]', has('preter') ? 1 : 2)
  if (has('scrollTop=')) return document.querySelectorAll('.ks-corps').forEach((c) => (c.scrollTop = +/scrollTop=(\d+)/.exec(step)![1]))
  if (has("situation('faible'")) return d.situation('faible', true)
  if (has('ks-avis button')) return press(has('pr') ? '.ks-avis .ks-bt.pr' : '.ks-avis button')
  const format = /format:(\w+)/.exec(step)
  if (format) return button('.ks-corps', { h264: 'H.264', pyrowave: 'PyroWave' }[format[1]]!)
  if (has("format='pyrowave'")) return void (d.format = 'pyrowave')
  if (has('etat.debit=80')) return void (d.rate = 80)
  if (has('etat.adapt=false')) return void (d.adaptive = false)
  if (has('etat.muet=true')) return void (d.muted = true)
  if (has('etat.manette=true')) return void ((d.pad = true), d.arrival())
  if (has('arrivee()')) return d.arrival()
  if (has("modal('raccourcis')")) return d.toggleShortcuts(true)
  if (has("panneau('stats')")) return d.hooks.open('stats')
  if (has('fermer()')) return d.hooks.close()
  if (has('ouvrir()')) return d.hooks.open()
  const ask: [string, Parameters<Demo['ask']>[0]][] = [
    ['data-a=codePartage', { do: 'code' }],
    ['data-a=codePret', { do: 'lend-code' }],
    ['data-a=accepte', { do: 'answer', id: '', yes: true }],
    ['data-a=arrete', { do: 'stop-sharing' }],
    ['data-a=enreg', { do: 'record' }],
    ['data-a=stopEnreg', { do: 'record' }],
    ['data-a=demandeEcran', { do: 'extra-device', value: d.data.appareils[0].id }],
    ['data-a=retireEcran', { do: 'extra-remove' }],
    ['data-a=envoie', { do: 'elsewhere-device', value: d.data.appareils[0].id }],
    ['data-a=reprendFen', { do: 'window-back' }],
    ['data-v="quoi:fen"', { do: 'elsewhere-what', value: 'window' }],
    ['data-a=lien', { do: 'copy' }],
    ['data-a=reveille', { do: 'other', value: 'attic' }],
    ['data-a=ouvreOrdi', { do: 'other', value: 'studio' }],
    ['data-a=plein', { do: 'fullscreen' }],
    ['data-v=micro', { do: 'mic', on: true }],
    ['data-v=cam', { do: 'camera', on: true }],
    ['data-v=directe', { do: 'direct', on: false }],
    ['manVue:ds', { do: 'pad-seen', pad: '1', value: 'ds' }],
    ['manVue:xbox', { do: 'pad-seen', pad: '1', value: 'xbox' }],
  ]
  const found = ask.find(([k]) => has(k))
  if (found) return d.ask(found[1])
  if (has('ctrl+alt+maj+m')) {
    d.ask({ do: 'mouse', value: 'game' })
    return d.hooks.notify({ text: d.facts.bar.controls!, icon: 'commandes' })
  }
  throw new Error(`geste inconnu : ${step}`)
}

/** Les animations qui partent d'un écran de session ; `mouvement.<nom>`, sans son instant. */
const MOVES = moves.mouvements as Record<string, { depuis: string; geste: string }>
const moveOf = (id: string) => MOVES[id.replace(/^mouvement\./, '').replace(/@\d+$/, '')]
/** Les avis du prêt posés sur l'image (`pret.*`) : ceux que la session montre vraiment. */
const LOANS: Record<string, () => NoticeFacts> = {
  'pret.hote.session.demande': () => asked({ name: 'Sam', app: 'Mac', away: true, slot: false, ends: Date.now() + 120_000 }, () => {}, () => {}),
  'pret.hote.session.creneau': () => asked({ name: 'Sam', app: '', away: false, slot: true, ends: Date.now() + 118_000 }, () => {}, () => {}),
  'pret.hote.session.annule': cancelled,
  'pret.ami.ordi.preavis': () => takenBack('Camille', Date.now() + 118_000),
}
export const isSession = (id: string) => id in LOANS || id.startsWith('session.') || (id.startsWith('mouvement.') && !!moveOf(id)?.depuis.startsWith('session.'))

const blur = () => (document.activeElement as HTMLElement | null)?.blur()
function quiet() {
  blur()
  addEventListener('focusin', blur)
}

export async function showSession(id: string, q: URLSearchParams, data: { fr: Data; en: Data }) {
  const root = document.documentElement
  if (id in LOANS) {
    const fr = q.get('langue') !== 'en'
    root.lang = fr ? 'fr' : 'en'
    setAppearance('dark')
    await load(['session', 'settings'], fr ? 'fr' : 'en')
    document.getElementById('app')!.className = 'kn'
    const d = new Demo(fr, fr ? data.fr : data.en, { work: false, narrow: false, game: false, still: true })
    await new Promise<void>((ready) => mount(Vitrine, { target: document.getElementById('app')!, props: { demo: d, picture: image(id.includes('.ami.') ? 'jeu2' : 'jeu'), bright: false, ready } }))
    await Promise.all([...document.fonts].map((f) => f.load().catch(() => {})))
    // Le temps s'arrête : la maquette est photographiée au premier instant.
    const now = Date.now()
    Date.now = () => now
    d.hooks.notify(LOANS[id]())
    await new Promise((r) => setTimeout(r, 900))
    root.dataset.vitrine = 'prete'
    return
  }
  const move = id.startsWith('mouvement.') ? moveOf(id) : null
  const e = unfold((move?.depuis ?? id).replace(/^session\./, ''))
  const p = new URLSearchParams(e?.params)
  const state = p.get('etat') ?? 'normal'
  if (!e || state === 'ecrans') return void (root.dataset.vitrine = 'inconnue')
  const fr = q.get('langue') !== 'en'
  root.lang = fr ? 'fr' : 'en'
  setAppearance('dark')
  await load(['session', 'settings'], fr ? 'fr' : 'en')
  const narrow = p.get('appareil') === 'etroit'
  // Au toucher : le tiroir du client web.
  const touch = { tablette: [2360, 1640, 120], telephone: [2622, 1206, 120], debout: [2622, 1206, 120] }[p.get('appareil') ?? ''] as [number, number, number] | undefined
  const use = p.get('usage')
  const game = state.startsWith('partie')
  const still = p.has('fige')
  document.getElementById('app')!.className = 'kn'
  const d = new Demo(fr, fr ? data.fr : data.en, { touch, work: use === 'travail' || use === 'clair', narrow, game, still })
  if (e.choix?.menu === 'bouton') d.menu = 'button'
  await new Promise<void>((ready) => mount(Vitrine, { target: document.getElementById('app')!, props: { demo: d, picture: image(game ? 'jeu2' : use === 'jeu' ? 'jeu' : 'pro2'), bright: use === 'clair', ready } }))
  // Comme l'app (bar.ts) : ses polices avant la première ouverture.
  await Promise.all([...document.fonts].map((f) => f.load().catch(() => {})))
  await Promise.all([...document.images].map((i) => i.decode().catch(() => {})))

  const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))
  if (state.startsWith('taille')) {
    const s = (k: string, v = {}) => tx('session', `taille.${k}`, v)
    const failed = state === 'tailleNon'
    if (failed || e.etapes?.length) {
      if (failed) d.hooks.notify(followNotice({ kind: 'failed', title: null, text: s('theComputerCouldntUseThis', { n: '1708\u00a0×\u00a01068' }), buttons: [], command: '' }, () => {}))
    } else d.hooks.notify(followNotice({ kind: 'question', title: s('matchTheDisplayToThis'), text: s('theGameChangesResolutionIt'), buttons: [s('keep'), s('match')], command: '' }, () => {}))
    await wait(900)
    root.dataset.vitrine = 'prete'
    return
  }
  if (state !== 'normal') d.situation(state, still)
  if (state === 'manette') {
    document.querySelector<HTMLElement>('.ks-ml')?.click()
    // La maquette est photographiée avant que le panneau descende jusqu'à la manette.
    setTimeout(() => document.querySelectorAll('.ks-corps').forEach((c) => (c.scrollTop = 0)), 690)
  }
  await wait(700)
  let before = 'attend'
  for (const step of e.etapes ?? []) {
    const kind = step.split(':')[0]
    if (kind === 'attend') await wait(+step.slice(7))
    else {
      if (before !== 'attend') await wait(500)
      play(d, step)
    }
    before = kind
  }
  if (move) {
    // Au repos, puis le geste ; le banc tient l'horloge et compte à partir de l'annonce.
    await wait(e.repos ?? 900)
    // Il avance de 17 ms en 17 ms : le geste tombe juste à la fin d'un pas, sans dixième d'avance.
    await wait(17 - (performance.now() % 17))
    play(d, move.geste)
    if (move.geste.startsWith('clic:')) quiet()
    root.dataset.vitrine = 'prete'
    return
  }
  // Le banc laisse encore 1 200 ms après l'annonce.
  const rest = e.repos ?? 900
  if (rest >= 1200) await wait(rest - 1200)
  else setTimeout(() => d.freeze(), rest)
  // L'anneau du focus : Chrome le montre tant qu'aucune souris n'a servi, comme dans la maquette.
  // Une page du panneau « Ordinateur » vient d'arriver : la maquette y pose le focus, il se compare.
  if (e.etapes?.some((x) => x.startsWith('clic:')) && !e.etapes.at(-1)!.includes('demandeEcran')) {
    quiet()
  }
  root.dataset.vitrine = 'prete'
}
