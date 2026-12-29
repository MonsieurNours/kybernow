// L'état de la fenêtre de l'installateur (Windows et Mac), rempli par ses événements.
// Les écrans : docs/refonte-0.90/cristal/installer.js et portail.js (« inst »).

import { tx } from './texts'
import { host, mode, onEvent, resuming, send, type CheckStatus, type Event, type Existing, type TaskStatus } from './bridge'

export type Screen = 'welcome' | 'blocked' | 'existing' | 'access' | 'device' | 'progress' | 'failed' | 'done' | 'removal' | 'removed' | 'permissions' | 'update'

export const DEFAULT_RELAY = 'share.kybernow.app'
export const DOWNLOAD = { fr: 'https://www.kybernow.app/telecharger/', en: 'https://www.kybernow.app/en/download/' }

/** Les contrôles, dans l'ordre des maquettes ; à droite, leur nom dans les catalogues. */
export const CHECKS = { gpu: 'gpu', driver: 'driver', network: 'network', ports: 'ports', display: 'display', power: 'power', audio: 'sound' } as const
/** Les tâches de l'installateur, regroupées comme la personne les lit. */
export const PHASES: { id: string; tasks: string[] }[] = [
  { id: 'files', tasks: ['files', 'cert', 'service'] },
  { id: 'firewall', tasks: ['firewall'] },
  { id: 'display', tasks: ['vdd'] },
  { id: 'controllers', tasks: ['gamepad'] },
  { id: 'sound', tasks: ['audio', 'micro'] },
  { id: 'start', tasks: ['admin', 'power', 'finish'] },
]

/** Les mêmes sur Mac : ce que l'analyse et l'installation y font d'autre. */
const MAC_CHECKS = { chip: 'chip', macos: 'macos', network: 'network', ports: 'ports', displays: 'displays', audio: 'sound' } as const
const MAC_PHASES = ['kyber', 'cert', 'audio', 'startup', 'admin', 'firewall'].map((id) => ({ id: `mac.${id}`, tasks: [id] }))
export const checks = (): Record<string, string> => (host.mac ? MAC_CHECKS : CHECKS)
export const phases = () => (host.mac ? MAC_PHASES : PHASES)

export type Problem = 'driver' | 'network' | 'sound'

export const app = $state({
  screen: ({ install: 'welcome', first: 'access', uninstall: 'removal', permissions: 'permissions', update: 'update' } as const)[mode] as Screen,
  /** Banc d'essai : la version des maquettes. */
  version: '',
  // Bienvenue
  /** « Installer » cliqué avant la fin de l'analyse : la copie part dès qu'elle est finie, si rien ne s'y oppose. */
  eager: false,
  checks: {} as Record<string, { status: CheckStatus; value: string }>,
  checked: false,
  detail: false,
  showOptions: false,
  existing: null as Existing | null,
  keep: true,
  /** Réglages gardés dès le départ : l'accès existe déjà. */
  asIs: false,
  blocked: null as { required: string; current: string } | null,
  /** Mac : pourquoi la Station ne peut pas y tourner. */
  unfit: '',
  problems: [] as Problem[],
  steam: true,
  options: { virtualDisplay: true, gamepads: true, virtualAudio: true, startWithWindows: true, maxPerformance: true, keepReachable: true },
  ports: { stream: 0, console: 0 },
  // Installation (déjà faite au premier lancement sous Linux)
  started: mode === 'first',
  installing: false,
  percent: mode === 'first' ? 100 : 0,
  tasks: {} as Record<string, TaskStatus>,
  log: [] as string[],
  failure: null as { task: string; message: string; reboot: boolean } | null,
  finished: mode === 'first',
  needReboot: false,
  // Accès
  access: '' as '' | 'account' | 'local' | 'done',
  account: '' as '' | 'soon' | 'waiting' | 'ok',
  accountError: '' as '' | 'relay' | 'expired',
  accountPage: '',
  person: '',
  password: '',
  passwordError: '',
  /** Admin n'a pas encore pris le mot de passe choisi : on ne ferme pas. */
  passwordWait: false,
  relay: DEFAULT_RELAY,
  /** Le compte, proposé après coup à une Station dont on garde les réglages. */
  accountOnly: false,
  // Premier appareil
  /** Banc d'essai : la maquette nomme l'appareil autrement dans deux phrases. */
  compare: '',
  /** Ce que montre le bloc entrouvert : le fond d'écran de cet ordinateur, servi par l'installateur. */
  picture: '/fond',
  request: null as { id: string; name: string; code: string } | null,
  answering: false,
  trust: true,
  device: '',
  deviceError: '',
  /** Le premier appareil est passé : accepté, ou remis à plus tard. */
  deviceDone: false,
  // Accords de macOS
  granted: null as { screen: boolean; accessibility: boolean; microphone: boolean } | null,
  asked: false,
  // Mise à jour (fenêtre du Mac)
  update: { info: null as Extract<Event, { type: 'updateInfo' }> | null, phase: '' as '' | 'download' | 'install' | 'restart' | 'done' | 'failed', error: '' },
  // Retrait
  removing: false,
  kept: true,
})

export type RelayAnswer = Extract<Event, { type: 'relayProbed' }>
/** Les réponses attendues par un dialogue (ports, relais). */
export const replies: { ports?: (e: Extract<Event, { type: 'portsValidated' }>) => void; relay?: (e: RelayAnswer) => void } = {}

export function handle(e: Event) {
  switch (e.type) {
    case 'check':
      app.checks[e.id] = { status: e.status, value: e.detail }
      break
    case 'checksDone': {
      app.checked = true
      app.existing = e.existing
      app.blocked = e.existing ? null : e.blocked
      app.steam = e.steamSpeakers
      app.problems = [e.noDriver && 'driver', e.publicNetwork && 'network', !e.steamSpeakers && 'sound'].filter((p): p is Problem => !!p)
      app.ports = { stream: e.streamPort, console: e.consolePort }
      app.options.virtualAudio = e.steamSpeakers
      app.options.maxPerformance = e.powerNeedsTuning && !e.existing
      if (e.existing) Object.assign(app.options, e.existing.options)
      app.keep = !!e.existing?.settings
      if (app.started) break
      if (host.mac) {
        // Puce Intel, macOS trop ancien : la Station ne peut pas y tourner.
        app.unfit = Object.values(app.checks).find((c) => c.status === 'error')?.value ?? ''
        if (app.unfit) {
          app.screen = 'blocked'
          break
        }
      }
      // Après un redémarrage demandé par l'installation : elle reprend, l'accès reste à choisir.
      if (resuming && e.existing?.settings) {
        install()
        app.screen = 'access'
      } else if (app.blocked) app.screen = 'blocked'
      else if (e.existing?.settings) app.screen = 'existing'
      else {
        app.screen = 'welcome'
        if (app.eager) begin()
      }
      app.eager = false
      break
    }
    case 'portsValidated':
      replies.ports?.(e)
      break
    case 'task':
      app.tasks[e.id] = e.status
      break
    case 'progress':
      app.percent = Math.max(app.percent, Math.min(100, e.percent))
      break
    case 'log':
      app.log.push(e.line)
      break
    case 'failed':
      app.installing = app.removing = false
      app.failure = { task: e.task, message: e.message, reboot: e.reboot }
      send({ cmd: 'deviceWatch', on: false })
      app.screen = 'failed'
      break
    case 'done':
      app.installing = false
      app.finished = true
      app.percent = 100
      app.needReboot = e.needReboot
      if (app.screen === 'progress') advance()
      break
    case 'uninstalled':
      app.removing = false
      app.screen = 'removed'
      break
    case 'relayProbed':
      replies.relay?.(e)
      break
    case 'accountWaiting':
      break
    case 'accountPage':
      if (!app.account) break
      app.account = 'waiting'
      app.accountPage = e.url
      send({ cmd: 'openUrl', url: e.url })
      break
    case 'accountAttached':
      app.account = 'ok'
      app.accountError = ''
      app.person = e.owner || e.email || ''
      if (app.screen === 'access') setTimeout(() => app.screen === 'access' && app.account === 'ok' && afterAccess(), 1300)
      break
    case 'accountRelaySet':
      break
    case 'accountFailed':
      app.account = ''
      app.accountError = e.code === 'expired' ? 'expired' : 'relay'
      break
    case 'passwordSet':
      app.password = ''
      app.passwordWait = false
      break
    case 'passwordFailed':
      app.access = 'local'
      app.passwordWait = false
      app.passwordError = e.late ? tx('installer', 'access.local.late') : e.message
      send({ cmd: 'deviceWatch', on: false })
      // L'installation arrêtée se dit d'abord ; « Réessayer » repasse par cet écran.
      if (app.screen !== 'failed') app.screen = 'access'
      break
    case 'deviceRequest':
      app.request = { id: e.id, name: e.name, code: e.code }
      app.answering = false
      app.trust = true
      app.deviceError = ''
      break
    case 'deviceGone':
      if (!app.device) app.request = null
      break
    case 'deviceAdded':
      app.device = e.name
      app.deviceDone = true
      app.answering = false
      setTimeout(finish, 900)
      break
    case 'deviceFailed':
      app.answering = false
      app.deviceError = e.message
      break
    case 'permissions': {
      const first = !app.granted
      app.granted = { screen: e.screen, accessibility: e.accessibility, microphone: e.microphone === 'granted' }
      // Réinstallée par-dessus, macOS se souvient des trois accords : rien à montrer.
      if (first && mode === 'install' && allGranted()) permissionsDone()
      break
    }
    case 'updateInfo':
      app.update.info = e
      break
    case 'updateProgress':
      app.update.phase = e.phase
      app.percent = Math.max(app.percent, e.percent)
      break
    case 'updateDone':
      app.update.phase = 'done'
      break
    case 'updateFailed':
      app.update.phase = 'failed'
      app.update.error = e.message
      break
  }
}

export function start() {
  onEvent(handle)
  if (mode === 'install') check()
  else if (mode === 'permissions') send({ cmd: 'watchPermissions', on: true })
  else if (mode === 'update') send({ cmd: 'updateCheck' })
}

export function check() {
  app.checked = false
  app.checks = {}
  send({ cmd: 'runChecks' })
}

/** La copie commence ; Admin reçoit un mot de passe au hasard, remplacé par l'accès choisi ensuite. */
export function install() {
  const keep = app.keep && !!app.existing?.settings
  if (keep) app.ports = { stream: app.existing!.streamPort, console: app.existing!.consolePort }
  Object.assign(app, { started: true, installing: true, finished: false, failure: null, percent: 0, tasks: {}, log: [] })
  send({ cmd: 'install', user: 'kybernow', password: keep ? '' : secret(), streamPort: app.ports.stream, consolePort: app.ports.console, ...app.options, keepSettings: keep })
}

function secret() {
  const set = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789'
  return Array.from(crypto.getRandomValues(new Uint32Array(24)), (n) => set[n % set.length]).join('')
}

export function begin() {
  // Les ports, le pilote, une Station en place : rien ne part sans les connaître.
  if (!app.checked) {
    app.eager = true
    return
  }
  app.asIs = app.keep && !!app.existing?.settings
  install()
  app.screen = app.asIs ? 'progress' : 'access'
}

/** Reprendre après un échec : ce qui a été écrit (réglages, certificat) est gardé. */
export function retry() {
  const { task } = app.failure ?? { task: '' }
  if (task === 'uninstall') return remove()
  if (app.tasks.service === 'done' || app.tasks.admin === 'done') {
    app.existing ??= { version: '', streamPort: app.ports.stream, consolePort: app.ports.console, settings: true, attached: false, removed: false, options: { ...app.options } }
    app.existing.settings = true
    app.existing.streamPort = app.ports.stream
    app.existing.consolePort = app.ports.console
    app.keep = true
  }
  // Un mot de passe déjà choisi attend toujours Admin ; un compte se termine sur l'écran d'accès.
  const chosen = app.asIs || app.access === 'done' || app.account === 'ok'
  install()
  app.screen = chosen ? 'progress' : 'access'
}

export function connect() {
  app.access = 'account'
  app.account = 'soon'
  app.accountError = ''
  send({ cmd: 'accountStart', relay: app.relay })
}

/** « Avec un mot de passe » : la page du compte, si elle était ouverte, ne sert plus. */
export function useLocal() {
  if (app.account && app.account !== 'ok') send({ cmd: 'accountCancel' })
  app.account = ''
  app.accountError = ''
  app.access = 'local'
}

export function setPassword() {
  app.access = 'done'
  app.passwordWait = true
  app.passwordError = ''
  send({ cmd: 'localPassword', password: app.password })
  // Un autre relais choisi avant ce mot de passe reste celui de la Station.
  if (app.relay !== DEFAULT_RELAY) send({ cmd: 'accountLater', relay: app.relay })
  afterAccess()
}

export function afterAccess() {
  if (app.accountOnly) app.screen = 'done'
  // Sur Mac, les accords passent avant le premier appareil, et se donnent à l'app installée.
  else if (host.mac) advance()
  else toDevice()
}

/** La suite du parcours : la fin de la copie, les accords du Mac, le premier appareil, « C'est fait ». */
export function advance() {
  if (!app.finished) app.screen = 'progress'
  else if (host.mac && !app.asked) {
    app.screen = 'permissions'
    send({ cmd: 'watchPermissions', on: true })
  } else if (host.mac && !app.asIs && !app.deviceDone) toDevice()
  else app.screen = 'done'
}

export const allGranted = () => !!app.granted && app.granted.screen && app.granted.accessibility && app.granted.microphone

export function permissionsDone() {
  app.asked = true
  send({ cmd: 'watchPermissions', on: false })
  // La Station relit ses accords.
  send({ cmd: 'permissionsDone' })
  if (mode === 'permissions') send({ cmd: 'close' })
  else advance()
}

export function toDevice() {
  Object.assign(app, { request: null, answering: false, device: '', deviceError: '' })
  app.screen = 'device'
  send({ cmd: 'deviceWatch', on: true })
}

export function answer(accept: boolean) {
  if (!app.request || app.answering) return
  app.answering = accept
  app.deviceError = ''
  send({ cmd: 'deviceAnswer', id: app.request.id, name: app.request.name, accept, trust: app.trust })
  if (!accept) app.request = null
}

/** Vers « C'est fait », ou la suite de la copie si elle n'est pas finie. */
export function finish() {
  send({ cmd: 'deviceWatch', on: false })
  app.deviceDone = true
  advance()
}

export function remove() {
  app.failure = null
  app.removing = true
  app.screen = 'removal'
  send({ cmd: 'uninstall', keep: app.kept })
}

/** Force d'un mot de passe : 0, trop court ; 3, très bon. */
export const strength = (p: string) => ([...p].length < 10 ? 0 : [...p].length < 13 ? 1 : [...p].length < 17 ? 2 : 3)

/**
 * Admin tourne et enregistre le mot de passe choisi : l'installateur refuse de
 * se fermer (src/first.rs, `waiting`). Avant son démarrage, rien ne retient la
 * fenêtre : une installation arrêtée plus tôt se ferme tout de suite.
 */
export const holding = () => app.passwordWait && (app.finished || app.tasks.admin === 'done')

/** Où en est une ligne de la copie. */
export function phase(tasks: string[]): 'done' | 'now' | 'failed' | 'todo' {
  const s = tasks.map((t) => app.tasks[t])
  if (s.includes('failed')) return 'failed'
  if (s.includes('running')) return 'now'
  if (s.every((x) => x === 'done' || x === 'skipped' || x === 'warn')) return 'done'
  return s.some(Boolean) ? 'now' : 'todo'
}
