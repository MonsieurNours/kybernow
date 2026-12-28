// Sessions inactives (docs/sessions-inactives.md) : « Vous êtes toujours là ? », côté page. La Station décide ;
// la page mesure (`presence.ts`), montre l'avis, et dit dans son signe de vie qu'il est à l'écran.

import { t } from '../lib/i18n/index.svelte'
import type { LiveSession } from './livesession.svelte'
import { Presence } from './presence'

/** Une action plus récente (ms) : la réponse de la Station est partie avant. */
const JUST_ACTED = 30_000

interface Reply {
  id?: number
  minutes?: number
  ends_in?: number
  held?: boolean
  ended?: boolean
}

export class SessionIdle {
  /** L'avis : sans action depuis `minutes` ; `left` : secondes, ou nul tant que l'ordinateur enregistre. */
  notice = $state<{ id: number; minutes: number; left: number | null } | null>(null)
  /** Fermée faute d'activité : ni une panne, ni l'hôte. */
  ended = $state(false)
  readonly presence = new Presence(() => this.acted())
  private endsAt = 0
  private told = -Infinity

  constructor(private s: LiveSession) {}

  /** « Rester », et toute autre action. */
  stay() {
    this.presence.act()
  }

  private acted() {
    const warned = !!this.notice
    this.notice = null
    // Une fois par seconde suffit au Worker ; tout de suite quand l'avis se lève.
    if (warned || performance.now() - this.told > 1000) this.tell()
    if (warned) this.s.heartbeat.now()
  }

  /** Au Worker : depuis quand, et l'avis à l'écran. */
  tell() {
    this.told = performance.now()
    this.s.heartbeat.idle(this.presence.idle(), this.notice?.id ?? null)
  }

  /** Ce que répond la Station (`idle` du signe de vie). */
  apply(reply: Reply | null | undefined) {
    if (reply?.ended) {
      this.ended = true
      this.notice = null
      return
    }
    // Sans image (connexion en cours), l'avis ne se verrait pas : il n'est pas confirmé, la fin attend.
    const shown = !!reply?.id && this.s.phase === 'live' && this.presence.idle() >= JUST_ACTED
    const before = this.notice?.id
    if (shown) {
      const left = reply.held ? null : (reply.ends_in ?? 0)
      this.endsAt = performance.now() + (left ?? 0) * 1000
      this.notice = { id: reply.id!, minutes: Math.floor(this.presence.idle() / 60_000), left }
    } else {
      this.notice = null
    }
    if (before !== this.notice?.id) this.tell()
  }

  /** Chaque seconde. */
  tick() {
    if (this.notice && this.notice.left !== null) this.notice.left = Math.max(0, Math.round((this.endsAt - performance.now()) / 1000))
  }

  get text(): string {
    const n = this.notice
    if (!n) return ''
    const params = { minutes: n.minutes, host: this.s.b ? (this.s.borrowing?.host ?? '') : '' }
    if (n.left === null) return t('session.idle.recording', params)
    if (this.s.b) return t('session.idle.borrower', params)
    return t(this.s.g ? 'session.idle.guest' : 'session.idle.host', params)
  }

  /** « 1:45 » */
  get clock(): string {
    const left = this.notice?.left ?? 0
    return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`
  }

  /** La raison de la fin, `minutes` telles que réglées dans Admin. */
  static endText(who: 'host' | 'guest' | 'borrower', reply: Reply | null | undefined, host = ''): string {
    return t(`session.idle.ended.${who}`, { minutes: reply?.minutes ?? 0, host })
  }
}
