// Le rôle d'un appareil (docs/droits.md). La Station décide et vérifie ; ici, on retrouve sa réponse.
import type { Device, RightsSubject, RightsView } from '../lib/api'
import { dateAt } from '../lib/format'
import { t } from '../lib/i18n/index.svelte'

/** Le sujet d'un appareil : son accès propre, ou le compte qu'on y a tapé (il vaut alors pour tous ses appareils). */
export const subjectOf = (d: Device, rights?: RightsView): RightsSubject | undefined => rights?.subjects.find((s) => s.kind !== 'kybernow' && s.account === d.user)

export const trusted = (d: Device, rights?: RightsView): boolean => subjectOf(d, rights)?.role === 'trusted'

/** Ce qu'il faut savoir avant de donner ou de retirer ce droit ; vide pour un appareil avec son accès propre. */
export function what(s: RightsSubject): string {
  if (s.kind === 'invited') return s.until ? t('devices.rights.invitedUntil', { date: dateAt(s.until) }) : t('devices.rights.invited')
  if (s.kind === 'kybernow') {
    const key = !s.admin ? 'kybernowNoRight' : s.key_changed ? 'keyChanged' : s.code ? 'kybernow' : 'kybernowNoKey'
    return t(`devices.rights.${key}`, { account: s.account, code: s.code ?? '' })
  }
  if (s.kind === 'device') return ''
  const used = s.devices.length > 1 ? t('devices.rights.usedBy', { names: s.devices.join(', ') }) : s.devices.length ? '' : t('devices.rights.unused')
  return [t(s.kind === 'install' ? 'devices.rights.install' : 'devices.rights.account', { account: s.account }), used].filter(Boolean).join(' ')
}
