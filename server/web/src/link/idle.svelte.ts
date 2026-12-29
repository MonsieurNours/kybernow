// Sessions inactives (docs/sessions-inactives.md) : « Vous êtes toujours là ? », côté page. La Station décide ;
// la page mesure (`presence.ts`), prévient, et dit dans son signe de vie que la personne est prévenue : l'avis
// sur l'image quand la page est à l'écran ; sinon le titre de l'onglet, et une notification si le navigateur en a
// déjà le droit (la page ne le demande pas pour cela).

import { t } from '../lib/i18n/index.svelte'
import type { LiveSession } from './livesession.svelte'
import { Presence } from './presence'

/** Une action plus récente (ms) : la réponse de la Station est partie avant. */
const JUST_ACTED = 30_000

const hidden = () => document.visibilityState === 'hidden'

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
  /** Le titre de l'onglet d'avant l'avis. */
  private title: string | null = null
  private notification: Notification | null = null

  constructor(private s: LiveSession) {}

  /** « Rester », et toute autre action. */
  stay() {
    this.presence.act()
  }

  private acted() {
    const warned = !!this.notice
    this.clear()
    // Une fois par seconde suffit au Worker ; tout de suite quand l'avis se lève.
    if (warned || performance.now() - this.told > 1000) this.tell()
    if (warned) this.s.heartbeat.now()
  }

  /** Au Worker : depuis quand, et l'avis à l'écran. */
  tell() {
    this.told = performance.now()
    this.s.heartbeat.idle(this.presence.idle(), this.notice?.id ?? null)
    this.s.screen?.tell(this.presence.idle(), this.notice?.id ?? null)
  }

  /** Ce que répond la Station (`idle` du signe de vie). */
  apply(reply: Reply | null | undefined) {
    if (reply?.ended) {
      this.ended = true
      this.clear()
      return
    }
    const shown = !!reply?.id && this.canWarn() && this.presence.idle() >= JUST_ACTED
    const before = this.notice?.id
    if (shown) {
      const left = reply.held ? null : (reply.ends_in ?? 0)
      this.endsAt = performance.now() + (left ?? 0) * 1000
      this.notice = { id: reply.id!, minutes: Math.floor(this.presence.idle() / 60_000), left }
      this.presence.asked = true
      this.look()
    } else {
      this.clear()
    }
    if (before !== this.notice?.id) this.tell()
  }

  /** À l'écran sans image (connexion en cours), l'avis ne se verrait pas : il n'est pas confirmé, la fin attend. */
  private canWarn(): boolean {
    return hidden() ? this.s.phase !== 'ended' : this.s.phase === 'live'
  }

  private clear() {
    this.notice = null
    this.presence.asked = false
    this.quiet()
  }

  /** La page est revenue à l'écran, ou l'avis est levé : plus rien ailleurs. */
  private quiet() {
    if (this.title !== null) document.title = this.title
    this.title = null
    this.notification?.close()
    this.notification = null
  }

  /** La page se montre ou se cache pendant l'avis : prévenir là où est la personne. */
  look() {
    if (!this.notice) return
    if (!this.canWarn()) {
      this.clear()
      this.tell()
      return
    }
    if (!hidden()) return this.quiet()
    if (this.title !== null) return
    this.title = document.title
    const away = t('session.idle.away', { computer: this.s.hostname })
    document.title = away
    if (typeof Notification === 'undefined' || Notification.permission !== 'granted') return
    try {
      const n = new Notification(away, { body: this.text, tag: 'kybernow-idle' })
      n.onclick = () => {
        window.focus()
        this.stay()
      }
      this.notification = n
    } catch {
      // Chrome sur Android : seulement depuis un service worker. Le titre de l'onglet reste.
    }
  }

  /** Chaque seconde. */
  tick() {
    if (this.notice && !this.canWarn()) this.look()
    if (this.notice && this.notice.left !== null) this.notice.left = Math.max(0, Math.round((this.endsAt - performance.now()) / 1000))
  }

  get text(): string {
    const n = this.notice
    if (!n) return ''
    const params = { minutes: n.minutes, host: this.s.b ? (this.s.borrowing?.host ?? '') : '' }
    if (n.left === null) return t('session.idle.recording', params)
    if (this.s.screen) return t('cristal.fromRelay.idle', params)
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
