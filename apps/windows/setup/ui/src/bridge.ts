// Pont avec l'installateur (`setup/src/events.rs`) ; dans un navigateur, une imitation joue le même rôle.
export type CheckStatus = 'running' | 'ok' | 'warn'
export type TaskStatus = 'running' | 'done' | 'skipped' | 'warn' | 'failed'
export type Arch = 'x64' | 'arm64'
export type RelayAnswer = { input: string; address: string; ok: boolean; version: string | null; accounts: boolean; error: string | null }

export type BackendEvent =
  /** `value` : ce que ce PC a ; `note` : pourquoi il faut le regarder. */
  | { type: 'check'; id: string; status: CheckStatus; value: string; note: string }
  | { type: 'checksDone'; arch: Arch; existing: string | null; running: boolean; desktop: boolean; login: boolean; dir: string; drive: string; free: number; needed: number }
  | { type: 'task'; id: string; status: TaskStatus }
  | { type: 'progress'; percent: number }
  | { type: 'log'; line: string }
  | { type: 'done' }
  | { type: 'failed'; task: string; message: string }
  | { type: 'removed' }
  | ({ type: 'relayProbed' } & RelayAnswer)
  | { type: 'accountSignedIn'; relay: string; name: string; email: string }
  | { type: 'accountFailed'; code: string; message: string }

export type Command =
  | { cmd: 'runChecks' }
  | { cmd: 'install'; desktop: boolean; login: boolean | null }
  | { cmd: 'uninstall'; erase: boolean }
  | { cmd: 'launch' }
  | { cmd: 'openUrl'; url: string }
  | { cmd: 'relayProbe'; address: string }
  | { cmd: 'accountView'; relay: string; signup: boolean; x: number; y: number; width: number; height: number }
  | { cmd: 'accountViewHide' }
  | { cmd: 'minimize' }
  | { cmd: 'drag' }
  | { cmd: 'close' }

let listener: (event: BackendEvent) => void = () => {}
export const native = typeof window !== 'undefined' && !!window.ipc

export function onEvent(fn: (event: BackendEvent) => void) {
  listener = fn
  window.__knReceive = (event) => listener(event)
}

export function send(command: Command) {
  if (native) window.ipc!.postMessage(JSON.stringify(command))
  // Jamais dans l'installateur livré : la branche disparaît à la construction.
  else if (import.meta.env.DEV) void import('./simulation').then((m) => m.play(command, (e) => listener(e)))
}
