// L'état de la fenêtre. La copie commence au clic sur « Installer » et avance derrière la page du compte : rien n'est
// annoncé avant d'être fait, et l'app ne s'ouvre qu'une fois en place.
import { onEvent, send, type Arch, type BackendEvent, type CheckStatus, type RelayAnswer, type TaskStatus } from './bridge'

export type Screen = 'welcome' | 'account' | 'last' | 'update' | 'older' | 'progress' | 'finished' | 'installed' | 'uninstall' | 'removed' | 'open' | 'stuck' | 'space' | 'failed'
export const DEFAULT_RELAY = 'share.kybernow.app'
export const CHECKS = ['windows', 'arch', 'gpu', 'display', 'network', 'webview'] as const
/** « 0.90 », et non « 0.90.0 » : le correctif ne se dit que s'il y en a un. */
export const short = (v: string) => v.replace(/\.0$/, '')

export const app = $state({
  screen: 'welcome' as Screen,
  checks: {} as Record<string, { status: CheckStatus; value: string; note: string }>,
  checked: false,
  /** « Installer » cliqué pendant les contrôles : la copie part dès qu'ils sont finis. */
  asked: false,
  arch: 'x64' as Arch,
  /** Celle que pose cet installateur. */
  version: __APP_VERSION__ as string,
  /** Version déjà là : une mise à jour, ou une réparation. */
  existing: null as string | null,
  running: false,
  dir: '',
  drive: 'C:',
  free: 0,
  needed: 0,
  detail: false,
  options: false,
  desktop: false,
  login: true,
  started: false,
  finished: false,
  repair: false,
  percent: 0,
  task: '' as string,
  failure: null as { task: string; message: string } | null,
  keep: true,
  removing: false,
  account: {
    phase: 'choose' as 'choose' | 'page' | 'done' | 'failed',
    relay: DEFAULT_RELAY,
    signup: false,
    person: '',
    cancelled: false,
  },
  relayAnswer: null as RelayAnswer | null,
})

/** `a` vient après `b` : la version installée est plus récente que celle de cet installateur. */
function newer(a: string, b: string) {
  const n = (v: string) => v.split(/[.+-]/).map((x) => parseInt(x) || 0)
  const [x, y] = [n(a), n(b)]
  const i = [0, 1, 2].find((k) => (x[k] ?? 0) !== (y[k] ?? 0))
  return i !== undefined && (x[i] ?? 0) > (y[i] ?? 0)
}

/** Rien ne ferme la fenêtre pendant la copie. */
export const busy = () => (app.started && !app.finished && !app.failure) || app.removing

const tasks: Record<string, TaskStatus> = {}
function handle(e: BackendEvent) {
  switch (e.type) {
    case 'check':
      if (e.status !== 'running') app.checks[e.id] = { status: e.status, value: e.value, note: e.note }
      break
    case 'checksDone':
      Object.assign(app, { checked: true, arch: e.arch, existing: e.existing, running: e.running, desktop: e.desktop, login: e.login, dir: e.dir, drive: e.drive, free: e.free, needed: e.needed })
      if (app.screen === 'welcome' || app.screen === 'space') app.screen = e.free > 0 && e.free < e.needed ? 'space' : !e.existing ? 'welcome' : e.existing === app.version ? 'installed' : newer(e.existing, app.version) ? 'older' : 'update'
      if (app.asked && app.screen === 'welcome') install()
      app.asked = false
      break
    case 'task':
      tasks[e.id] = e.status
      if (e.status === 'running') app.task = e.id
      break
    case 'progress':
      app.percent = Math.max(app.percent, Math.min(100, e.percent))
      break
    case 'done':
      app.finished = true
      app.percent = 100
      settle()
      break
    case 'failed':
      app.failure = { task: e.task, message: e.message }
      // La page du relais couvre la fenêtre : elle se referme, l'échec se lit.
      send({ cmd: 'accountViewHide' })
      app.screen = e.task === 'close' ? 'stuck' : 'failed'
      break
    case 'removed':
      app.removing = false
      app.screen = 'removed'
      break
    case 'relayProbed':
      app.relayAnswer = e
      break
    case 'accountSignedIn':
      app.account.person = e.name || e.email
      app.account.phase = 'done'
      send({ cmd: 'accountViewHide' })
      setTimeout(next, 900)
      break
    case 'accountFailed':
      app.account.cancelled = e.code === 'cancelled'
      app.account.phase = 'failed'
      send({ cmd: 'accountViewHide' })
      break
  }
}

export function start() {
  onEvent(handle)
  // L'analyse ne change rien : elle commence dès l'ouverture.
  send({ cmd: 'runChecks' })
}
export function check() {
  app.checks = {}
  app.checked = false
  send({ cmd: 'runChecks' })
}

function copy() {
  Object.assign(app, { started: true, finished: false, failure: null, percent: 0, task: 'files' })
  send({ cmd: 'install', desktop: app.desktop, login: app.existing ? null : app.login })
}
/** Première installation : la copie part, le compte se règle pendant ce temps. */
export function install() {
  if (!app.checked) return void (app.asked = true)
  copy()
  app.screen = 'account'
}
/** Mise à jour, réparation : l'app ouverte se ferme d'abord, et on le dit avant. */
export function update(sure = false) {
  if (app.running && !sure) return void (app.screen = 'open')
  copy()
  app.screen = 'progress'
}
export function retry() {
  copy()
  app.screen = app.existing ? 'progress' : 'last'
}

/** Compte connecté, ou « Continuer sans compte ». */
export function next() {
  // La copie a échoué entre-temps : sa page reste.
  if (app.failure) return
  send({ cmd: 'accountViewHide' })
  app.screen = 'last'
  settle()
}
/** Tout est en place : l'app s'ouvre sur les ordinateurs du réseau et du compte, et prend le relais. */
function settle() {
  if (!app.finished) return
  if (app.screen === 'progress') app.screen = 'finished'
  else if (app.screen === 'last') setTimeout(() => send({ cmd: 'launch' }), 500)
}

export function uninstall() {
  app.removing = true
  send({ cmd: 'uninstall', erase: !app.keep })
}
