// Pont avec l'installateur Rust (window.ipc, fourni par la vue web) : server/installer/src/{events,account,first}.rs.
// Sur Mac, mêmes canaux et presque mêmes messages (src/mac/commands.rs) : la différence s'arrête ici.

export type CheckStatus = 'running' | 'ok' | 'warn' | 'error'
export type TaskStatus = 'running' | 'done' | 'skipped' | 'warn' | 'failed'

/** KyberNow Station déjà installée, ou retirée en gardant ses réglages (`removed`). */
export interface Existing {
  version: string
  streamPort: number
  consolePort: number
  /** Réglages trouvés : « Garder mes réglages » possible. */
  settings: boolean
  attached: boolean
  removed: boolean
  options: { virtualDisplay: boolean; gamepads: boolean; startWithWindows: boolean }
}

export type Permission = 'screen' | 'accessibility' | 'microphone'
/** La fenêtre ouverte : tout le parcours, ou un seul écran (icône de la Station, app « Désinstaller ») ;
 * `first` : le premier lancement sous Linux, où le paquet a déjà tout installé. */
export type Mode = 'install' | 'first' | 'update' | 'uninstall' | 'permissions'

export type Event =
  | { type: 'check'; id: string; status: CheckStatus; title: string; detail: string }
  | {
      type: 'checksDone'
      streamPort: number
      consolePort: number
      busy: { port: number; process: string | null } | null
      lanIp: string | null
      steamSpeakers: boolean
      powerNeedsTuning: boolean
      existing: Existing | null
      blocked: { required: string; current: string } | null
      noDriver: boolean
      publicNetwork: boolean
    }
  | { type: 'portsValidated'; streamError: string | null; consoleError: string | null }
  | { type: 'task'; id: string; status: TaskStatus }
  | { type: 'progress'; percent: number }
  | { type: 'log'; line: string }
  | { type: 'done'; lanIp: string | null; streamPort: number; consolePort: number; needReboot: boolean }
  | { type: 'failed'; task: string; message: string; reboot: boolean }
  | { type: 'uninstalled' }
  // Mac
  | { type: 'permissions'; screen: boolean; accessibility: boolean; microphone: 'granted' | 'denied' | 'undetermined' }
  | { type: 'updateInfo'; current: string; version: string | null; notes: string[]; page: string | null; session: string | null; refusal: string | null }
  | { type: 'updateProgress'; phase: 'download' | 'install' | 'restart'; percent: number }
  | { type: 'updateDone'; version: string }
  | { type: 'updateFailed'; message: string }
  // Compte
  | { type: 'relayProbed'; input: string; address: string; ok: boolean; version: string | null; accounts: boolean; error: string | null }
  | { type: 'accountWaiting' }
  | { type: 'accountPage'; url: string; relay: string; external: boolean }
  | { type: 'accountAttached'; relay: string; owner: string; email: string | null; organization: boolean; accept: boolean; remoteAccess: boolean }
  | { type: 'accountRelaySet'; relay: string }
  | { type: 'accountFailed'; code: string; message: string }
  // Mot de passe et premier appareil
  | { type: 'passwordSet' }
  | { type: 'passwordFailed'; message: string; late?: boolean }
  | { type: 'deviceRequest'; id: string; name: string; code: string }
  | { type: 'deviceGone' }
  | { type: 'deviceAdded'; name: string }
  | { type: 'deviceFailed'; message: string }

export type Command =
  | { cmd: 'runChecks' }
  | { cmd: 'validatePorts'; stream: number; console: number }
  | {
      cmd: 'install'
      user: string
      password: string
      streamPort: number
      consolePort: number
      virtualDisplay: boolean
      gamepads: boolean
      virtualAudio: boolean
      maxPerformance: boolean
      startWithWindows: boolean
      /** Mac : pas de veille pendant une session, réveil par le réseau. */
      keepReachable: boolean
      keepSettings: boolean
    }
  | { cmd: 'openUrl'; url: string }
  | { cmd: 'reboot'; resume: boolean }
  | { cmd: 'uninstall'; keep: boolean }
  | { cmd: 'minimize' | 'drag' | 'close' }
  | { cmd: 'watchPermissions'; on: boolean }
  | { cmd: 'requestPermission'; which: Permission }
  | { cmd: 'permissionsDone' | 'updateCheck' | 'updateStart' }
  | { cmd: 'relayProbe'; address: string }
  | { cmd: 'accountStart' | 'accountLater'; relay: string }
  | { cmd: 'accountCancel' }
  | { cmd: 'localPassword'; password: string }
  | { cmd: 'deviceWatch'; on: boolean }
  | { cmd: 'deviceAnswer'; id: string; name: string; accept: boolean; trust: boolean }

const page = window as unknown as {
  ipc?: { postMessage(message: string): void }
  __knReceive?: (event: Event) => void
  __knUninstall?: boolean
  __knResume?: boolean
  __knPlatform?: string
  __knMode?: string
}

// Dans un navigateur, en développement : ?mac, ?retrait, ?mode=update…
const query = new URLSearchParams(import.meta.env.DEV ? location.search : '')
/** Le système de cette Station ; le banc d'essai le change avant le montage. */
export const host = { mac: page.__knPlatform === 'macos' || query.has('mac'), linux: page.__knPlatform === 'linux' || query.has('linux') }

export const isNative = !!page.ipc
export const mode = (page.__knUninstall || query.has('retrait') ? 'uninstall' : (page.__knMode ?? query.get('mode') ?? 'install')) as Mode
export const resuming = !!page.__knResume

let listener: (event: Event) => void = () => {}

export function onEvent(fn: (event: Event) => void) {
  listener = fn
  page.__knReceive = (event) => listener(host.mac ? fromMac(event) : event)
}

/** Les messages du Mac, dits comme ceux de Windows. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function fromMac(e: any): Event {
  switch (e.type) {
    case 'checksDone':
      return { busy: null, steamSpeakers: true, powerNeedsTuning: false, blocked: null, noDriver: false, publicNetwork: false, ...e }
    case 'done':
      return { needReboot: false, ...e }
    case 'failed':
      return { reboot: false, ...e }
    case 'uninstallDone':
      return { type: 'uninstalled' }
    case 'uninstallFailed':
      return { type: 'failed', task: 'uninstall', message: e.message, reboot: false }
    default:
      return e
  }
}
function toMac(c: Command) {
  if (c.cmd === 'install') return { ...c, startWithMac: c.startWithWindows }
  if (c.cmd === 'uninstall') return { cmd: c.cmd, keepSettings: c.keep }
  return c
}

export function send(command: Command) {
  if (page.ipc) page.ipc.postMessage(JSON.stringify(host.mac ? toMac(command) : command))
  // Dans un navigateur, en développement seulement : un faux installateur.
  else if (import.meta.env.DEV) void import('./simulation').then((m) => m.simulate(command, (e) => listener(e)))
}
