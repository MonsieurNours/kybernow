// Répondre à un appareil qui demande l'accès avec un code.
import { api, type PairRequest } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'
import { app, errorText, markRestartPending, notify, refreshStatus } from '../lib/store.svelte'
import { put, read } from './data.svelte'

/** Vrai si l'appareil a reçu son accès. `trust` : en faire aussi un appareil de confiance. */
export async function accept(r: PairRequest, trust = false): Promise<boolean> {
  try {
    const res = await api.pairAccept(r.id)
    put('devices', res.devices)
    if (app.status) {
      app.status.pair_requests = res.pair_requests
      app.status.pending_access = res.pending_access
    }
    if (res.restart_pending) markRestartPending()
    const waiting = res.pending_access.some((p) => p.grant && p.account === res.username)
    let said = t(res.restarted ? 'devices.acceptedRestarting' : waiting ? 'devices.acceptedWaiting' : 'devices.accepted', { name: r.name })
    if (trust) {
      // L'accès est donné quoi qu'il arrive ; seul le droit en plus peut manquer, et on le dit.
      try {
        const s = (await api.rights()).subjects.find((x) => x.account === res.username)
        if (s) put('rights', await api.setRight(s.id, 'trusted', s.key))
        else throw new Error(t('cristal.access.noSubject'))
      } catch (e) {
        said = t('cristal.access.addedNotTrusted', { name: r.name, why: errorText(e) })
        notify('error', said)
        read('rights')
        return true
      }
    } else read('rights')
    notify('ok', said)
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
