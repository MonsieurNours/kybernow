// KYBERNOW_VITRINE : montre un écran précis avec les données des maquettes 0.90, pour le banc de comparaison
// (tests/maquettes). Chargé seulement par Vite en développement (main.ts) : absent des livraisons.

import { load } from '$cristal/texts'
import { theme } from '$cristal'
import { host } from './bridge'
import { app, type Screen } from './state.svelte'

type Donnees = { personne: string; version: string; installee: string; relais: string; codes: { appairage: string } }

const VALUES = {
  fr: { gpu: 'NVIDIA GeForce RTX 3080 Ti', driver: 'Installé', network: 'Relié par câble', ports: 'Libres', display: '2560 × 1440 à 144 Hz', power: 'Performances élevées', audio: 'Haut-parleurs virtuels trouvés' },
  en: { gpu: 'NVIDIA GeForce RTX 3080 Ti', driver: 'Installed', network: 'Connected by cable', ports: 'Available', display: '2560 × 1440 at 144 Hz', power: 'High performance', audio: 'Virtual speakers found' },
}
/** L'appareil, nommé comme dans les phrases des maquettes. */
const PHONE = { fr: { sujet: 'L’iPhone de Camille', apres: 'l’iPhone de Camille', court: 'l’iPhone' }, en: { sujet: 'Camille’s iPhone', apres: 'Camille’s iPhone', court: 'The iPhone' } }

let lang: 'fr' | 'en' = 'fr'
let d: Donnees

const ORDER = ['files', 'cert', 'service', 'vdd', 'gamepad', 'audio', 'micro', 'firewall', 'admin', 'power', 'finish']
/** La copie, arrêtée à `percent`, l'étape `now` en cours. */
function copy(percent: number, now: string) {
  app.started = true
  app.percent = percent
  app.finished = percent >= 100
  for (const id of ORDER) {
    if (id === now && percent < 100) {
      app.tasks[id] = 'running'
      break
    }
    app.tasks[id] = 'done'
  }
}
const go = (screen: Screen) => (app.screen = screen)
function ready() {
  app.checked = true
  for (const [id, value] of Object.entries(VALUES[lang])) app.checks[id] = { status: 'ok', value }
}
const access = (percent = 9.1, now = 'files') => {
  copy(percent, now)
  go('access')
}
const local = (password: string, percent = 23.3, now = 'vdd') => {
  access(percent, now)
  app.access = 'local'
  app.password = password
}
const linked = (percent: number, now: string) => {
  copy(percent, now)
  app.account = 'ok'
  app.person = d.personne
}

const SCREENS: Record<string, (() => void) | undefined> = {
  'installer.bienvenue.controle': () => {},
  'installer.bienvenue': ready,
  'installer.bienvenue.detail': () => ((app.detail = true), ready()),
  'installer.bienvenue.options': () => ((app.showOptions = true), ready()),
  'installer.bienvenue.options.bas': () => ((app.showOptions = true), ready()),
  'installer.acces': () => access(),
  'installer.acces.copie2': () => access(63, 'audio'),
  'installer.acces.copie3': () => access(98.3, 'admin'),
  'installer.acces.copie': () => access(100, ''),
  'installer.acces.compte': () => (access(13.3), (app.account = 'waiting')),
  'installer.acces.compte.ok': () => (linked(27.3, 'vdd'), go('access')),
  'installer.acces.local': () => local('', 13.3, 'files'),
  'installer.acces.local.court': () => local('abc'),
  'installer.acces.local.moyen': () => local('soleil-bleu'),
  'installer.acces.local.bon': () => local('soleil-bleu-14', 28),
  'installer.acces.local.fort': () => local('soleil-bleu-14-janvier'),
  'installer.appareil': () => (linked(44.5, 'gamepad'), go('device')),
  'installer.appareil.demande': () => {
    linked(79.2, 'firewall')
    app.request = { id: '', name: PHONE[lang].sujet, code: d.codes.appairage }
    app.compare = PHONE[lang].court
    go('device')
  },
  'installer.appareil.ok': () => {
    SCREENS['installer.appareil.demande']!()
    app.percent = 58.8
    app.device = PHONE[lang].sujet
  },
  'installer.fini': () => {
    linked(100, '')
    app.device = PHONE[lang].apres
    app.picture = new URL('../../../../../docs/refonte-0.90/cristal/img/jeu.webp', import.meta.url).href
    go('done')
  },
  'installer.fini.sans': () => (linked(100, ''), go('done')),
  // Au repos sur la bienvenue ; le geste part au signal (vitrine/CONTRAT.md, règle 5).
  'mouvement.installateur': ready,
  'admin2.inst.mac': () => go('permissions'),
  'admin2.inst.macOk': () => ((app.granted = { screen: true, accessibility: true, microphone: true }), go('permissions')),
  'admin2.inst.des': () => go('removal'),
  'admin2.inst.desOk': () => go('removed'),
  'admin2.inst.bloque': () => {
    ready()
    app.blocked = { required: '551', current: '537' }
    go('blocked')
  },
  'admin2.inst.deja': () => {
    ready()
    app.existing = { version: d.installee, streamPort: 0, consolePort: 0, settings: true, attached: true, removed: false, options: { virtualDisplay: true, gamepads: true, startWithWindows: true } }
    go('existing')
  },
  'admin2.inst.echec': () => {
    copy(60, 'vdd')
    app.tasks.vdd = 'failed'
    app.failure = { task: 'vdd', message: 'SudoVDA: 0xE000020B ERROR_REBOOT_REQUIRED', reboot: true }
    go('failed')
  },
}

/** À appeler avant le montage. Rend la fonction qui annonce que l'écran est prêt. */
export async function prepare(q: URLSearchParams): Promise<() => Promise<void>> {
  const id = q.get('vitrine') ?? ''
  lang = q.get('langue') === 'en' ? 'en' : 'fr'
  theme.now = q.get('theme') === 'clair' ? 'light' : 'dark'
  document.documentElement.dataset.theme = theme.now
  document.documentElement.lang = lang
  await load(['installer'], lang)
  d = (await (await fetch('/_vitrine/donnees.json')).json())[lang]
  app.version = d.version
  // Les maquettes nomment le relais officiel.
  host.mac = /inst\.(mac|des)/.test(id)
  SCREENS[id]?.()
  // admin2 pose la fenêtre de 1000 sur 680 sur un bureau de 1440 sur 900.
  if (id.startsWith('admin2.')) document.head.append(Object.assign(document.createElement('style'), { textContent: DESKTOP }))
  return async () => {
    if (id === 'installer.fini') await new Promise((r) => Object.assign(new Image(), { onload: r, onerror: r, src: app.picture }))
    await document.fonts.ready
    // Au clavier, l'app pose le focus dans le champ ; la maquette aussi, dans ces écrans.
    if (id.startsWith('installer.acces.local')) document.querySelector<HTMLInputElement>('.password input')?.focus()
    if (id === 'installer.acces.local.bon') shown()
    if (id.endsWith('.bas')) document.querySelector('.options ul')?.scrollTo(0, 9999)
// Le banc compte à partir du signal ; un geste des maquettes prend une image de plus.
    if (id.startsWith('mouvement.')) setTimeout(() => document.querySelector<HTMLButtonElement>('.body .primary')?.click(), 8)
    document.documentElement.dataset.vitrine = SCREENS[id] ? 'prete' : 'inconnue'
  }
}

/** Mot de passe montré : le dernier geste était sur « Afficher », le champ n'a plus le focus. */
function shown() {
  document.querySelector<HTMLButtonElement>('.password > .bare')?.click()
  ;(document.activeElement as HTMLElement | null)?.blur()
}

const DESKTOP = `
body { background: radial-gradient(90% 120% at 12% 0%, #dfe7ec 0%, transparent 60%), #c6d1d8 }
[data-theme='dark'] body { background: radial-gradient(90% 120% at 12% 0%, #3a4a59 0%, transparent 60%), #182028 }
.window { inset: auto !important; left: 50% !important; top: 50% !important; width: 1000px; height: 680px; translate: -50% -50%; border-radius: 10px; box-shadow: 0 0 0 1px var(--kn-line-strong), 0 28px 70px -14px rgb(0 0 0 / .5) }
`
