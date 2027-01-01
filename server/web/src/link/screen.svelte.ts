// L'ordinateur ouvert depuis le relais, au nom d'un compte (docs/ouvrir-dans-le-navigateur.md) : la session d'écran que
// tient la Station. Le bureau (`prepare`), ou une place dans un partage (`watch`, `join`) ; son signe de vie, avec depuis
// quand la personne n'a rien touché ; qui se sert déjà de l'ordinateur, et « Ouvrir quand même » ; pourquoi elle finit.
//
// La page ne présente aucun jeton : la Station pose elle-même celui du moment devant Kyber. Elle ne garde rien dans le
// navigateur (lib/kept.ts).

import { t } from '../lib/i18n/index.svelte'
import { NetworkError, send } from '../lib/http'
import { errorText } from '../lib/store.svelte'
import type { GuestJoin } from './backend'
import { isIsolated, measureRefresh, screenMode, type Mode } from './device'
import { supportedCodecs } from './engine'
import { Heartbeat, type HeartbeatResult } from './heartbeat'
import { screenTarget } from './heartbeat-call'
import type { LiveSession } from './livesession.svelte'
import { choose, preferredProtocol } from './plan'
import { Presence, watchPresence } from './presence'
import type { AutoCaps } from './backend'
import type { ShareQuality } from '../lib/api'

/** Qui tient l'ordinateur. `id` change avec la session : un accord ne vaut que pour elle. */
export interface Occupant {
  id: string
  name: string
  since: number
  lent: boolean
  until: number | null
}

/** `GET /api/ecran/session`. */
export interface ScreenInfo {
  computer: string | null
  person: string
  rights: string[]
  occupant: Occupant | null
  share_open: boolean
  /** Depuis quand la personne n'a rien touché (secondes). */
  idle?: number
}

/** La session d'écran est finie : pourquoi (`code`), en clair, et « Vos ordinateurs » chez le relais. */
export class ScreenOver extends Error {
  constructor(
    public code: string,
    message: string,
    public again: string | null,
  ) {
    super(message)
  }
}

/** Quelqu'un s'en sert, ou l'ordinateur est prêté. */
export class ScreenBusy extends Error {
  constructor(public occupant: Occupant) {
    super(occupant.name)
  }
}

/** Repartir d'ici : la Station renvoie au relais, puis redemande la clé. */
export const START = '/api/login/ecran/start'
/** Une nouvelle clé n'y changerait rien. */
export const canReopen = (code: string) => !['revoked', 'closed_here', 'suspended'].includes(code)

async function call<T>(method: string, path: string, body?: unknown, keepalive = false): Promise<T> {
  const { res, data } = await send(method, path, body, { keepalive })
  if (res.ok) return data as T
  const message = typeof data?.error === 'string' ? data.error : t('common.error', { status: res.status })
  const code = String(data?.code ?? '')
  if (res.status === 401) throw new ScreenOver(code || 'ended', message, typeof data?.again === 'string' ? data.again : null)
  if (res.status === 409 && data?.occupant) throw new ScreenBusy(data.occupant)
  throw new Error(message)
}

export const screenApi = {
  /** La session d'écran de cet onglet ; `null` : la page n'en a jamais eu. Finie : `ScreenOver`. */
  session: async (): Promise<ScreenInfo | null> => {
    try {
      return await call<ScreenInfo>('GET', '/api/ecran/session')
    } catch (e) {
      if (e instanceof ScreenOver && e.code === 'ended') return null
      throw e
    }
  },
  prepare: (mode: Mode, o: { audio: boolean; virtualDisplay: boolean; profile: string }, replace: string | null) =>
    call<{ kyber_token: { token: string } }>('POST', '/api/ecran/prepare', { ...mode, audio_channels: o.audio ? 2 : 0, virtual_display: o.virtualDisplay, profile: o.profile, ...(replace ? { replace } : {}) }),
  sit: (kind: 'watch' | 'join', quality: ShareQuality, auto: AutoCaps) => call<GuestJoin>('POST', `/api/ecran/${kind}`, { app: 'web', quality, auto }),
  end: (latency: number | null, keepalive = false) => call('POST', '/api/ecran/end', { latency_ms: latency }, keepalive),
  quit: () => call('DELETE', '/api/ecran/session'),
}

/** Ce que la page apprend d'une session finie, pour son écran de fin. */
export interface ScreenEnd {
  code: string
  again: string | null
}

/**
 * Hors de l'image (l'accueil, « {nom} s'en sert », une session qui vient de finir), la page donne encore signe à la
 * Station, avec depuis quand la personne n'a rien touché : elle fermerait sinon la session en une minute.
 */
export class ScreenRest {
  private presence = new Presence(() => this.tell())
  private told = -Infinity
  private heartbeat: Heartbeat
  private stopWatching: () => void

  /** `idle` : depuis quand rien n'a été touché, en millisecondes, d'après la Station. Recharger n'est pas un geste. */
  constructor(onResult: (r: HeartbeatResult) => void, idle: number) {
    this.presence.since(idle)
    this.heartbeat = new Heartbeat(onResult, 5000, screenTarget())
    this.stopWatching = watchPresence(this.presence, () => [])
  }

  private tell() {
    // Une fois par seconde suffit au Worker.
    if (!this.heartbeat.running || performance.now() - this.told < 1000) return
    this.told = performance.now()
    this.heartbeat.idle(this.presence.idle(), null)
  }

  /** Depuis quand rien n'a été touché dans cette page. */
  idle() {
    return this.presence.idle()
  }

  on() {
    if (this.heartbeat.running) return
    this.heartbeat.idle(this.presence.idle(), null)
    this.heartbeat.start({})
  }

  off() {
    this.heartbeat.stop()
  }

  stop() {
    this.off()
    this.stopWatching()
  }
}

/** Ce que la personne a choisi en quittant l'image : la page l'ouvre ensuite. */
export const turn: { next: 'watch' | null } = { next: null }

export class ScreenSession {
  readonly info: ScreenInfo
  /** Quelqu'un s'en sert : la question attend. */
  occupant = $state<Occupant | null>(null)
  /** La session d'écran elle-même est finie : se reconnecter ne suffit plus. */
  over = $state<ScreenEnd | null>(null)
  /** Une place dans un partage a son propre signe de vie ; celui de la session d'écran part à côté. */
  private beside: Heartbeat | null = null
  /** L'occupant que la personne a accepté de couper. */
  private agreed: string | null = null
  /** « Vous êtes toujours là ? » : la clé sera redemandée dans ce temps (secondes), et quand cela a été dit. */
  private idleIn: { left: number; at: number } | null = null

  constructor(
    private s: LiveSession,
    info: ScreenInfo,
  ) {
    this.info = info
  }

  /** « Regarder », pendant que quelqu'un s'en sert : « Ouvrir le bureau » le permet aussi. Jamais un ordinateur prêté. */
  readonly canWatch = $derived.by(() => !this.occupant?.lent && this.info.rights.some((r) => r === 'view' || r === 'session'))

  /** Une place : la session d'écran donne signe à part de celle de l'invité, et la rend en partant. */
  seat() {
    this.s.preparedHere()
    this.beside = new Heartbeat((r) => void (this.s.phase !== 'ended' && !this.s.ended && this.onBeat(r)), 5000, screenTarget())
    this.beside.start({})
  }

  /** L'inactivité, telle que mesurée par la page, au signe de vie d'à côté aussi. */
  tell(ms: number, shown: number | null) {
    this.beside?.idle(ms, shown)
  }

  /** Le signe de vie ; vrai : la session est finie, tout est dit. */
  onBeat(r: HeartbeatResult): boolean {
    if (r.status === 401) {
      this.finish({ code: String(r.data?.code ?? 'ended'), again: r.data?.again ?? null }, r.data?.error ?? t('cristal.fromRelay.over'))
      return true
    }
    if (r.status !== 200 || !r.data) return false
    if (typeof r.data.idle_in === 'number') this.idleIn = { left: r.data.idle_in, at: performance.now() }
    const token = r.data.kyber_token?.token
    if (typeof token === 'string') {
      this.s.ticketToken = token
      this.s.engine?.updateCredentials(token)
    }
    return false
  }

  /** L'avis des deux dernières minutes avant que la clé soit redemandée, sous la forme de celui de la Station. */
  get idle() {
    if (!this.idleIn) return null
    const left = Math.round(this.idleIn.left - (performance.now() - this.idleIn.at) / 1000)
    return left <= 120 ? { id: 1_000_000, ends_in: Math.max(0, left) } : null
  }

  private finish(end: ScreenEnd, text: string) {
    this.over = end
    // Perdue en route : une panne. Le reste (inactivité, accès retiré, remplacée) est une fin voulue.
    this.s.fail(text, '', ['relay_lost', 'silent'].includes(end.code))
  }

  /** Le bureau : l'écran se prépare, au nom du compte ; quelqu'un s'en sert, la page demande. */
  async open(gen: number) {
    const s = this.s
    if (!isIsolated) return s.fail(t('web.home.blockedIsolation'))
    this.occupant = null
    try {
      // Ce navigateur sait-il lire l'image ? Avant de couper qui que ce soit.
      const [refresh, codecs] = await Promise.all([measureRefresh(), supportedCodecs()])
      if (s.stale(gen)) return
      if (!codecs.length) return s.fail(t('cristal.fromRelay.cannotRead'))
      const own = (s.ownScreen = screenMode(refresh, s.prefs))
      const mode = (s.mode = choose(s.prefs, own, codecs).mode)
      s.codecList = codecs
      s.engineReadsText()
      const agreed = this.agreed
      this.agreed = null
      const answer = await screenApi.prepare(mode, { audio: s.prefs.audio, virtualDisplay: s.prefs.virtualDisplay, profile: s.profileLabel() }, agreed)
      if (s.stale(gen)) return void screenApi.end(null).catch(() => {})
      s.preparedHere()
      s.ticketToken = answer.kyber_token.token
      s.heartbeat.start({ profile: s.profileLabel() }, { target: screenTarget() })
      await s.connect(preferredProtocol(), gen)
    } catch (e) {
      if (s.stale(gen)) return
      if (e instanceof ScreenBusy) {
        this.occupant = e.occupant
        s.phase = 'waiting'
      } else if (e instanceof ScreenOver) this.finish(e, e.message)
      else s.fail(e instanceof NetworkError ? errorText(e) : (e as Error).message)
    }
  }

  /** « Ouvrir quand même » : pour l'occupant montré, et lui seul. */
  replace() {
    if (!this.occupant || this.occupant.lent) return
    this.agreed = this.occupant.id
    this.occupant = null
    void this.s.restart()
  }

  /** « Regarder » plutôt que de couper qui s'en sert. */
  watchInstead() {
    turn.next = 'watch'
    void this.s.quit()
  }

  stop() {
    this.beside?.stop()
  }
}
