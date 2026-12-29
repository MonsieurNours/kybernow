// « Admin à distance » (docs/comptes.md) : pourquoi il ne s'allume pas, où en est son chiffrement, qui l'a ouvert.
import type { RelayStatus } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'

export function remoteAdminNotes(r: RelayStatus, /** Seulement ce qui demande attention : le chiffrement en place ne se redit pas. */ short = false): string[] {
  const out: string[] = []
  const say = (k: string) => out.push(t(`devices.away.${k}`))
  if (!r.remote_admin_ready) say('remoteAdminNeedsAccount')
  else if (!r.remote_access) say('remoteAdminNeedsAccess')
  else if (r.via_relay && !r.remote_admin) say('remoteAdminHere')
  if (r.remote_admin) {
    const s = r.remote_tls?.foreign ? 'Foreign' : { lost: 'Lost', ready: 'E2e', pending: 'E2ePending', error: 'E2eError', unsupported: 'E2eUnsupported' }[r.remote_tls?.state as string]
    if (s && !(short && s === 'E2e')) say(`remoteAdmin${s}`)
    if (r.remote_admin_sessions?.length) out.push(t('devices.away.remoteAdminOpen', { names: r.remote_admin_sessions.join(', ') }))
  }
  return out
}
