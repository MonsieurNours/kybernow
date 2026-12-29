// Répondre à un appareil qui demande l'accès avec un code.
import { api, type PairRequest } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'
import { app, errorText, markRestartPending, notify, refreshStatus } from '../lib/store.svelte'
import { put, read } from './data.svelte'
import { family, short } from './look'

let order: string[] = []
let moved = -Infinity
/**
 * Les demandes en attente, la plus ancienne d'abord. Chacune garde sa place tant qu'elle vit : une nouvelle vient
 * après, jamais sous le doigt à la place d'une autre.
 */
export function waiting(requests: PairRequest[] = []): PairRequest[] {
  const kept = order.flatMap((id) => requests.find((r) => r.id === id) ?? [])
  const fresh = requests.filter((r) => !order.includes(r.id)).sort((a, b) => a.expires_at - b.expires_at)
  const all = [...kept, ...fresh]
  // Une demande partie, celles d'après montent d'un cran.
  if (order.some((id, i) => all[i] && all[i].id !== id)) moved = performance.now()
  order = all.map((r) => r.id)
  return all
}

/** Faux juste après qu'une demande a pris la place d'une autre : le clic visait celle d'avant. */
export const steady = () => performance.now() - moved > 700
/** « iPadOS 26 · 192.168.1.42 · encore 4 min ». */
export function requestLine(r: PairRequest, now: number): string {
  return [r.os || family(r), r.address, t('devices.remaining', { time: short(Math.max(0, r.expires_at - now)) })].filter(Boolean).join(' · ')
}

/** Accepte la demande `r`, elle seule. Vrai si l'appareil a reçu son accès ; `trust` : voir `api.pairAccept`. */
export async function accept(r: PairRequest, trust?: boolean): Promise<boolean> {
  try {
    const res = await api.pairAccept(r.id, trust)
    put('devices', res.devices)
    if (app.status) {
      app.status.pair_requests = res.pair_requests
      app.status.pending_access = res.pending_access
    }
    if (res.restart_pending) markRestartPending()
    const waiting = res.pending_access.some((p) => p.grant && p.account === res.username)
    read('rights')
    notify('ok', t(res.restarted ? 'devices.acceptedRestarting' : waiting ? 'devices.acceptedWaiting' : 'devices.accepted', { name: r.name }))
    return true
  } catch (e) {
    notify('error', errorText(e))
    refreshStatus()
    return false
  }
}

export async function refuse(r: PairRequest): Promise<boolean> {
  try {
    const res = await api.pairRefuse(r.id)
    if (app.status) app.status.pair_requests = res.pair_requests
    notify('ok', t('devices.refused', { name: r.name }))
    return true
  } catch (e) {
    notify('error', errorText(e))
    refreshStatus()
    return false
  }
}
