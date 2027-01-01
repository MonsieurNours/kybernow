// Le prêt, vu de l'accueil (docs/pret.md) : où en est l'ordinateur prêté, et ce qu'un ami peut faire de celui qu'il emprunte.
// La Station dit l'état du moment ; ce qui dépend d'avant (l'ami vient de partir, l'ordinateur vient de revenir) se retient ici.

import { tx } from '$cristal/texts'
import { clock, countdown, slotText, type Computer, type Friend, type FriendState } from '../lib/api'
import { noticeBy } from '../lib/arrivals'
import { t } from '../lib/i18n/index.svelte'
import type { LoanFacts } from './Loan.svelte'

const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
/** Coupé, l'ami retrouve l'ordinateur pendant un quart d'heure (la règle de la Station). */
const KEPT = 900
/** « L'ordinateur est à vous » : le temps de le lire, fenêtre visible, puis l'accueil de tous les jours et ses titres. */
const READ = 60000

type Seen = { connected: boolean }
class Loans {
  private seen = new Map<string, Seen>()
  /** Depuis quand l'ami n'est plus connecté, par ordinateur (secondes). */
  lost = $state<Record<string, number>>({})
  /** L'ordinateur vient de revenir. La Station ne dit pas pourquoi (rendu, repris, durée passée) : l'app non plus. */
  back = $state<Record<string, true>>({})

  watch(computers: Computer[], sessions: string[] = [], now = Date.now() / 1000) {
    for (const id of sessions) delete this.back[id]
    for (const c of computers) {
      const l = c.lend
      const was = this.seen.get(c.id)
      if (l) {
        delete this.back[c.id]
        if (l.connected || l.state !== 'lent') delete this.lost[c.id]
        else if (was?.connected) this.lost[c.id] = now
        this.seen.set(c.id, { connected: l.connected || (was?.connected ?? false) })
      } else if (was && c.online) {
        delete this.lost[c.id]
        this.seen.delete(c.id)
        if (!sessions.includes(c.id)) this.returned(c.id)
      }
    }
  }
  private returned(id: string) {
    this.back[id] = true
    const read = () => (document.hidden ? document.addEventListener('visibilitychange', () => setTimeout(read, READ), { once: true }) : this.forget(id))
    setTimeout(read, READ)
  }
  forget(id: string) {
    delete this.back[id]
  }
  /** Prêté, ou tout juste revenu : la page de l'ordinateur le dit. */
  shows(c: Computer | null) {
    return !!c && c.online !== false && (!!c.lend || !!this.back[c.id])
  }
}
export const loans = new Loans()

type Host = { connect: () => void; settings: () => void; takeBack: (now: boolean) => void; now: number; error?: string }
/** Chez l'hôte. */
export function hostLoan(c: Computer, h: Host): LoanFacts {
  const settings = { id: 'computer', label: tx('link', 'home.computer'), bare: true, run: h.settings }
  const l = c.lend
  const base = { dot: 'on' as const, state: c.name, error: h.error }
  if (!l) {
    return { ...base, key: `${c.id} back`, title: L('theComputerIsYoursAgain'), text: L('yourWindowsSessionStayedOpen'), actions: [{ id: 'connect', label: L('connect'), main: true, run: h.connect }, settings] }
  }
  if (l.state === 'preparing') return { ...base, key: `${c.id} preparing`, dot: 'waiting', title: L('gettingTheComputerReadyFor', { a: l.name }), actions: [] }
  const notice = l.notice_at && noticeBy(`${c.id} notice ${l.notice_at}`, l.notice_at, h.now)
  if (notice && notice > h.now) {
    const left = notice - h.now
    return { ...base, key: `${c.id} notice`, dot: 'waiting', title: L('takingBackIn2', { t: countdown(notice, h.now) }), text: L('isSavingTheirGame', { a: l.name }), left: left / 120, urgent: true, actions: [{ id: 'back', label: L('takeBackRightNow'), run: () => h.takeBack(true) }, settings] }
  }
  const lost = loans.lost[c.id]
  if (lost) return { ...base, key: `${c.id} lost`, dot: 'alert', state: L('lentTo', { a: l.name }), title: L('isNoLongerConnected', { a: l.name }), text: L('theLoanStaysOpenFor'), left: Math.max(0, 1 - (h.now - lost) / KEPT), actions: [{ id: 'back', label: L('takeBackTheComputer'), run: () => h.takeBack(true) }, settings] }
  return {
    ...base,
    key: `${c.id} lent`,
    title: L('lentTo', { a: l.name }),
    text: l.until ? `${L('until', { t: clock(l.until) })}.` : undefined,
    left: l.until && l.until > l.since ? Math.max(0, (l.until - h.now) / (l.until - l.since)) : undefined,
    more: L('willHave2MinutesTo', { a: l.name }),
    actions: [{ id: 'back', label: L('takeBackTheComputer'), run: () => h.takeBack(false) }, settings],
  }
}

/** `ask` : la question avant de retirer ; `asking` : elle est posée. */
type Theirs = { borrow: () => void; remove: () => void; ask: (on: boolean) => void; asking: boolean; why?: string; error?: string }
const SAID: Partial<Record<FriendState, { dot: LoanFacts['dot']; state: string; text?: string }>> = {
  free: { dot: 'on', state: 'available' },
  refused: { dot: 'alert', state: 'available', text: 'usernameOrPasswordRefused' },
  busy: { dot: 'waiting', state: 'busy', text: 'isUsingItYouCan' },
  lent: { dot: 'waiting', state: 'lentToSomeoneElse', text: 'comeBackALittleLater' },
  locked: { dot: 'waiting', state: 'locked', text: 'hasToOpenTheirWindows' },
  off: { dot: 'off', state: 'lendingOff', text: 'isntLendingThisComputerAt' },
  offline: { dot: 'off', state: 'offline', text: 'theComputerIsSwitchedOff' },
}
export const canBorrow = (f: Friend) => ['free', 'busy', 'password', 'unknown', 'refused'].includes(f.state)
/** Chez l'ami. */
export function friendLoan(f: Friend, h: Theirs): LoanFacts {
  const s = SAID[f.state]
  // Sans mot de passe, la Station ne dit rien : l'app n'annonce pas l'ordinateur disponible.
  const base = { key: f.id, dot: s?.dot ?? ('waiting' as const), state: s ? L(s.state) : t(f.state === 'unsupported' ? 'lend.unsupported' : f.state === 'password' ? 'lend.with_friend' : 'common.searching'), title: L('sComputer', { h: f.owner }), error: h.error }
  if (h.asking) return { ...base, text: t('lend.remove_confirm', { host: f.owner }), actions: [{ id: 'removes', label: t('station.remove'), main: true, run: h.remove }, { id: 'keep', label: L('cancel'), run: () => h.ask(false) }] }
  return {
    ...base,
    text: s?.text ? L(s.text, { h: f.owner }) : f.state === 'password' ? t('lend.enter_password') : (slotText(f.slot) ?? undefined),
    actions: [
      ...(canBorrow(f) ? [{ id: 'borrow', label: f.state === 'busy' ? L('ask', { h: f.owner }) : L('borrow'), main: true, disabled: !!h.why, why: h.why, run: h.borrow }] : []),
      { id: 'remove', label: t('lend.remove'), bare: true, run: () => h.ask(true) },
    ],
  }
}
