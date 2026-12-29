// La Station : redémarrer, mettre à jour, revenir en arrière. Une session en cours se confirme sur place ; la page
// attend ensuite le retour d'Admin, qui s'arrête avec la Station.
import { api, ApiError, type UpdateStatus } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'
import { errorText, notify, refreshStatus } from '../lib/store.svelte'
import { poll } from '../lib/poll'
import { data, put, read } from './data.svelte'

export type Task = 'restart' | 'update' | 'rollback'
/** `asking` : ce qui coupera la session en cours, à confirmer ; `running` : demandé, ou on attend le retour ; `sent` : la Station a dit oui ; `done` : revenu. */
export const station = $state<{ asking: { task: Task; text: string } | null; running: Task | null; sent: boolean; done: Task | null; version: string }>({ asking: null, running: null, sent: false, done: null, version: '' })

const CALL: Record<Task, (force: boolean) => Promise<unknown>> = {
  restart: (force) => api.stationRestart(force),
  update: (force) => api.updateInstall(force),
  rollback: (force) => api.updateRollback(force),
}
let timer: ReturnType<typeof setInterval> | undefined
/** Quelque chose est en route : d'ici, ou lancé d'une autre page, d'une app. */
export const busy = () => station.running !== null || !!data.update?.installing
/** À la création d'une page : une mise à jour lancée ailleurs se suit de près, son échec se dit tout de suite. */
export function follow() {
  const elsewhere = $derived(!station.running && !!data.update?.installing)
  $effect(() => (elsewhere ? poll(() => read('update'), 5000, { immediate: false }) : undefined))
}
/** Ce qui se passe en ce moment, en une phrase. */
export function progress(): string {
  if (station.running === 'restart') return t('system.station.restartingLead')
  if (station.sent || station.running === 'rollback') return t('system.update.installingLead')
  return station.running || data.update?.installing ? t('cristal.station.downloading') : ''
}

export async function start(task: Task, force = false) {
  // Pris avant de demander : un second clic, ou une mise à jour déjà en route, ne part pas.
  if (busy()) return
  Object.assign(station, { asking: null, done: null, running: task, sent: false })
  try {
    const r = (await CALL[task](force)) as { version?: string }
    station.version = r?.version ?? ''
    station.sent = true
    wait(task)
  } catch (e) {
    station.running = null
    // Un appareil est en session : la Station le dit, on demande avant de couper.
    if (e instanceof ApiError && e.code === 'session' && !force) station.asking = { task, text: t(task === 'restart' ? 'system.station.confirmForce' : 'system.update.confirmForce', { message: e.message }) }
    else notify('error', errorText(e))
  }
}

function finish(ok: boolean, text: string, task: Task) {
  clearInterval(timer)
  station.running = null
  station.sent = false
  station.done = ok ? task : null
  notify(ok ? 'ok' : 'error', text)
  refreshStatus()
}

/** Redémarrée : `/api/session` répond après une coupure, ou sans la session d'avant. À jour : la version a changé. */
function wait(task: Task) {
  const since = Date.now()
  let down = false
  clearInterval(timer)
  timer = setInterval(async () => {
    try {
      if (task === 'restart') {
        const s = await api.session()
        if (down || !s.authenticated) return finish(true, t('system.station.restarted'), task)
      } else {
        const u: UpdateStatus = await api.update()
        put('update', u)
        if (u.install_error) return finish(false, u.install_error.split('\n')[0], task)
        if (u.current === station.version) return finish(true, t('system.update.installed', { version: station.version }), task)
      }
    } catch {
      down = true
    }
    if (Date.now() - since > (task === 'restart' ? 180_000 : 300_000)) finish(false, t(task === 'restart' ? 'system.station.timeout' : 'system.update.timeout'), task)
  }, 2000)
}

export const update = () => data.update
