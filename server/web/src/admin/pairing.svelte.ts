// Répondre à un appareil qui demande l'accès avec un code.
import { api, type PairRequest } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'
import { app, errorText, markRestartPending, notify, refreshStatus } from '../lib/store.svelte'
import { put, read } from './data.svelte'
import { family, short } from './look'
import { places } from './places'

/** Les demandes en attente, la plus ancienne d'abord, chacune à sa place. */
const line = places<PairRequest>((r) => r.expires_at)
export const waiting = (requests: PairRequest[] = []) => line.of(requests)
export const steady = line.steady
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
