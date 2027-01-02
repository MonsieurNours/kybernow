// Le pont entre la session de l'app Windows et les commandes communes ($cristal/session) : ce que la barre
// et ses panneaux disent (`facts`), ce qu'ils demandent (`ask`). Tout ce que le cœur sait changer en direct
// s'applique tout de suite ; le reste est gardé et sa ligne dit « À partir de la prochaine connexion ».
//
// Une seule page sert toutes les sessions : ce que chacune a dit est gardé par ordinateur, même barre fermée.

import { SvelteMap } from 'svelte/reactivity'
import { lang, load, tx } from '$cristal/texts'
import type { Asks, BarFacts, CardFacts, ConsoleControls, ControlsFacts, NoticeFacts, Panel, PictureFacts, SessionFacts, ShareFacts, ShareTab, ShortcutFacts, SoundFacts, StatsFacts } from '$cristal/session'
import { available } from '../cristal/available.svelte'
import { answerBy, noticeBy } from '../lib/arrivals'
import { kept as keeps, padLine, type PadChoice, type PadView } from '../lib/pads'
import { tintOf } from '../cristal/tints.svelte'
import type {
  BarComputer,
  BarHdr,
  BarMic,
  BarPen,
  BorrowBar,
  BorrowEvent,
  Chosen,
  DisplaysInfo,
  GuestBar,
  KeepSound,
  LendPanel,
  LendRequest,
  LendStateEvent,
  NearAnswer,
  NearAsk,
  NearBar,
  NearDesk,
  NearTaker,
  Phase,
  PsBar,
  PsBarNav,
  PsSettingsView,
  PsStats,
  RecordingEvent,
  RecordingView,
  RouteEvent,
  RouteView,
  SessionStats,
  Settings,
  Share,
  ShareGuest,
  ShareImageEvent,
  ShareQuality,
  ShareRole,
  ShareRoleEvent,
  ShareStateEvent,
  ShortcutSheet,
  Stats,
  ThisPc,
} from '../lib/api'
import { invoke, leftText, lendDurations, listen, roleKbm, roleOf, rolePads, rolePlays, shareQualities, sinceText, values } from '../lib/api'
import { setLang, t } from '../lib/i18n/index.svelte'
import { relayPhase } from '../lib/relay.svelte'
import { followNotice, type Follow } from './follow'
import { asked, takenBack } from './loan'
import type { Sign } from './signs'
import { upscaleShown } from './upscale'

const s = (k: string, p?: Record<string, string | number>) => tx('session', k, p)
const r = (k: string, p?: Record<string, string | number>) => tx('settings', k, p)

/** Ce que l'app sait de l'ordinateur de la session, relu à l'ouverture d'un panneau et après chaque changement. */
export type BarInfo = {
  settings: Settings
  follow?: Follow | null
  /** Le mode de l'écran de ce PC, sans plafond. */
  screen: { width: number; height: number; refresh: number }
  pc: ThisPc | null
  /** L'ordinateur encode l'AV1, propose PyroWave. */
  av1: boolean
  pyrowave: boolean
  mac: boolean
  plan: DisplaysInfo
  /** Les réglages qui ne changent pas en session, tels qu'à son départ. */
  started: { audio: string; clipboard: boolean; gamepad: string }
  /** Les écrans de l'ordinateur, sans écran virtuel, et celui montré. */
  displays: { id: number; width: number; height: number }[]
  shown: number | null
  /** Écrans de ce PC. */
  monitors: number
  /** Les manettes branchées à ce PC. */
  pads: { id: number; name: string }[]
  pad_choice: PadChoice | null
  pad_view: PadView
  pads_ok: boolean
  muted: boolean
  /** La phrase sous « Connexion directe » ; absente : pas d'interrupteur (sur le réseau, Station d'avant). */
  direct?: string | null
}

/** `bar-shown` : la barre s'ouvre sur une session, ou un avis bref se montre seul. */
export type Shown = {
  id: string
  title: string
  profile: string
  custom?: boolean
  mouse?: string
  sessions?: number
  multi?: boolean
  keep_sound?: boolean
  guest?: GuestBar | null
  share?: Share | null
  lend?: LendPanel | null
  borrow?: BorrowBar | null
  recording?: RecordingView | null
  route?: RouteView | null
  hdr?: BarHdr | null
  mic?: BarMic | null
  pen?: BarPen | null
  wired?: boolean | null
  console?: PsBar | null
  near?: NearBar | null
  /** Le bouton flottant, en points dans l'image ; sans lui, la barre est en haut. */
  /** La largeur que la page aura, en points. */
  view?: number | null
  handle?: { left: number; top: number; width: number; height: number } | null
  panel?: 'bar' | 'stats' | 'shortcuts' | 'share' | 'lend' | 'computer' | 'cut' | 'elsewhere' | 'idle' | null
  notice?: string | null
  notice_kind?: string | null
  notice_icon?: string | null
}

/** L'avis « Vous êtes toujours là ? » (`IdleNotice::ui_json`), textes du cœur. */
type IdleView = { id: number; who: 'host' | 'guest' | 'watcher' | 'borrower'; ends_in: number | null; visible: boolean; title: string; away: string; text: string; stay: string; left: string }

type Camera = { id: string; offered: boolean; state: number; cameras: { id: string; name: string }[]; current: string | null; line: string | null }

const CODECS = { hevc: 'HEVC', h264: 'H.264', av1: 'AV1', pyrowave: 'PyroWave' } as const
const SIZES = [
  [3840, 2160],
  [2560, 1440],
  [1920, 1080],
  [1280, 720],
]
const PROFILES = { jeu: 'game', bureau: 'desktop', max: 'max', auto: 'auto' } as const
type Kept = keyof typeof PROFILES
const kept = (v: string) => (Object.keys(PROFILES) as Kept[]).find((k) => PROFILES[k] === v)!
const PC_KEYS = [
  ['ctrl-alt-del', 'ctrlAltDel', 'lockSwitchUser'],
  ['win', 'alone', 'startMenu'],
  ['alt-tab', 'altTab', 'switchApps'],
  ['print', 'printScreen', 'screenshot'],
  ['win-d', 'd', 'desktop'],
  ['win-l', 'l', 'lock'],
  ['alt-f4', 'altF4', 'closeTheWindow'],
  ['esc', 'esc', 'cancel'],
  ['task-manager', 'ctrlShiftEsc', 'taskManager'],
  ['f11', 'f11', 'fullScreen'],
]
const MAC_KEYS = [
  ['mac-switch', 'm1', 'switchApp'],
  ['mac-spotlight', 'space', 'spotlight'],
  ['mac-lock', 'q', 'lock'],
  ['mac-screenshot', 'n5', 'screenshot'],
  ['mac-force-quit', 'esc2', 'forceQuit'],
  ['esc', 'esc', 'cancel'],
]
const APPS = ['mac', 'windows', 'linux', 'ios', 'tvos', 'android', 'webos', 'web']
const AUDIO = ['auto', '2', '6', '8', '0'] as const

const size = (w: number, h: number) => `${w} × ${h}`
export const number = (v: number, digits = 1) => (lang() === 'fr' ? v.toFixed(digits).replace('.', ',') : v.toFixed(digits))
const rate = (v: number) => s('common.mbitS', { n: v >= 10 ? Math.round(v) : number(v) })
/** Un code en deux groupes, sans coupure : « 305 718 ». */
const spaced = (code: string) => (code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code)

/** Ce que la page sait faire pour le pont. */
export type Deck = {
  openBar: (p?: Panel) => void
  closeBar: () => void
  show: (p: Panel) => void
  isOpen: () => boolean
  current: () => Panel | null
  notify: (n: NoticeFacts, after?: boolean) => void
  endNotice: (only?: NoticeFacts) => void
  pad: (k: PsBarNav['key']) => void
}

/** Ce que chaque session signale, même quand la page en sert une autre ou dort. */
type Live = { mic: boolean; camera: number; recording: { active: boolean; elapsed: number } | null; at: number; console: boolean }

type Seen = { stats: Stats; seconds: Stats[] }

export class Desk {
  id = $state('')
  title = $state('')
  /** Le nom dans l'app, sans « Invité sur ». */
  name = $derived.by(() => this.computers.find((c) => c.id === this.id)?.name || this.console?.name || this.title)
  info = $state.raw<BarInfo | null>(null)
  /** « Comme la fenêtre » : la proposition ou la question en cours. */
  private fit = $state.raw<Follow | null>(null)
  private fitNotice: NoticeFacts | null = null
  stats = $state.raw<Stats | null>(null)
  seconds = $state.raw<Stats[]>([])
  profile = $state<Kept>('jeu')
  custom = $state(false)
  mouse = $state('auto')
  keep = $state(false)
  sessions = $state(1)
  multi = $state(false)
  guest = $state.raw<GuestBar | null>(null)
  borrow = $state.raw<BorrowBar | null>(null)
  share = $state.raw<Share | null>(null)
  lend = $state.raw<LendPanel | null>(null)
  route = $state.raw<RouteView | null>(null)
  hdr = $state.raw<BarHdr | null>(null)
  mic = $state.raw<BarMic | null>(null)
  pen = $state.raw<BarPen | null>(null)
  camera = $state.raw<Camera | null>(null)
  recording = $state.raw<RecordingView | null>(null)
  wired = $state<boolean | null>(null)
  computers = $state.raw<BarComputer[]>([])
  console = $state.raw<PsBar | null>(null)
  consoleStats = $state.raw<PsStats | null>(null)
  consoleSeconds = $state.raw<number[]>([])
  consoleSettings = $state.raw<PsSettingsView | null>(null)
  handle = $state.raw<Shown['handle']>(null)
  pinned = $state(false)
  weak = $state(false)
  cut = $state(false)
  /** Ce PC est un écran en plus : « Arrêter », et rien d'autre. */
  near = $state<NearBar | null>(null)
  /** Augmente à chaque geste sur l'image. */
  stirred = $state(0)
  card = $state.raw<CardFacts | null>(null)
  sheet = $state.raw<ShortcutFacts | null>(null)
  /** L'image se relance ; `dim` : les premières images se font attendre. */
  restarting = $state(false)
  dim = $state(false)
  live = $state<Record<string, Live>>({})

  tab = $state<ShareTab>('share')
  busy = $state(false)
  error = $state<string | null>(null)
  copied = $state<'ok' | 'fail' | null>(null)
  refusal = $state<string | null>(null)
  /** La durée choisie ici ; sinon celle que propose l'ordinateur. */
  private hours = $state<number | null>(null)
  get duration() {
    const at = this.lend && 'duration' in this.lend ? lendDurations.indexOf(this.lend.duration ?? null) : -1
    return this.hours ?? (at < 0 ? 1 : at)
  }
  steam = $state(0)
  now = $state(Date.now())
  recordedAt = $state(0)

  deck!: Deck
  /** Le débit que l'invité, l'app ou la personne vient de demander, en attendant la mesure suivante. */
  private seen = new Map<string, Seen>()
  private shares = new Map<string, Share>()
  private lends = new Map<string, LendPanel>()
  private routes = new Map<string, RouteView>()
  private consoles = new Map<string, { stats: PsStats; rates: number[] }>()
  private cutAt = 0
  private shareRelay: ReturnType<typeof relayPhase>
  private lendRelay: ReturnType<typeof relayPhase>

  constructor() {
    this.shareRelay = relayPhase(() => ({ state: this.share?.open ? this.share.relay : null, key: `${this.id}:${this.share?.code}` }))
    this.lendRelay = relayPhase(() => ({ state: this.lend?.code?.relay, key: `${this.id}:${this.lend?.code?.code}` }))
  }

  get isGuest() {
    return !!this.guest
  }
  get host() {
    return !this.guest && !this.borrow && !this.console
  }

  private says(id: string, change: Partial<Live>) {
    this.live[id] = { ...(this.live[id] ?? { mic: false, camera: 0, recording: null, at: 0, console: false }), ...change }
  }

  /** Rien n'a changé, mais tout est à redessiner. */
  touch(id: string) {
    if (this.live[id]) this.live[id] = { ...this.live[id] }
    else this.says(id, {})
  }

  // ── Ce que l'app dit ──────────────────────────────────────────────────────
  start() {
    const mine = (id: string) => id === this.id
    const off = [
      listen<Shown>('bar-shown', (x) => this.shown(x)),
      listen<SessionStats>('stats', (x) => this.second(x)),
      listen<Camera>('bar-camera', (c) => {
        this.says(c.id, { camera: c.state })
        if (mine(c.id)) this.camera = c
      }),
      listen<{ id: string; hdr: BarHdr | null }>('bar-hdr', (e) => void (mine(e.id) && ((this.hdr = e.hdr), this.reread()))),
      listen<{ id: string; mic: BarMic | null }>('bar-mic', (e) => {
        this.says(e.id, { mic: !!e.mic?.sent })
        if (mine(e.id)) this.mic = e.mic
      }),
      listen<{ id: string; pen: BarPen | null }>('bar-pen', (e) => void (mine(e.id) && (this.pen = e.pen?.shown ? e.pen : null))),
      listen<{ id: string; profile: string; custom?: boolean }>('bar-label', (e) => {
        if (!mine(e.id)) return
        this.profile = e.profile as Kept
        this.custom = !!e.custom
        this.reread()
      }),
      listen<KeepSound>('session-keep-sound', (k) => void (mine(k.id) && (this.keep = k.on))),
      listen<null>('near-stir', () => void this.stirred++),
      listen<{ id: string; near: NearDesk }>('near-desk', (e) => void this.elsewheres.set(e.id, e.near)),
      listen<BarComputer[]>('bar-computers', (c) => void (this.computers = c)),
      listen<string[]>('sessions', (l) => {
        this.sessions = l.length
        for (const k of Object.keys(this.live)) if (!l.includes(k)) delete this.live[k]
        for (const k of l) if (!this.live[k]) this.says(k, {})
        for (const m of [this.seen, this.shares, this.routes, this.lends, this.consoles] as Map<string, unknown>[]) for (const k of [...m.keys()]) if (!l.includes(k)) m.delete(k)
      }),
      listen<RouteEvent>('session-route', (e) => {
        const before = this.routes.get(e.id)
        this.routes.set(e.id, e.route)
        if (!mine(e.id)) return
        this.route = e.route
        // Le repli TCP ou un retour ne se dit pas ; passer par le relais, une fois.
        if (e.route.via_relay && !before) void invoke('bar_tell', { id: e.id, kind: 'relay', text: '' })
      }),
      listen<{ id: string; notice: string | null }>('session-direct', (e) => {
        if (e.notice) void invoke('bar_tell', { id: e.id, kind: 'direct', text: e.notice })
        else if (mine(e.id)) this.reread()
      }),
      listen<ShareStateEvent>('share-state', (e) => {
        this.shares.set(e.id, e.share)
        if (mine(e.id) && this.host) this.share = e.share
      }),
      listen<{ id: string; text: string; panel?: string }>('share-request', (e) => void (mine(e.id) && this.told(e.text, e.panel ?? 'share', null, true))),
      listen<LendStateEvent>('lend-state', (e) => {
        this.lends.set(e.id, e.lend)
        if (mine(e.id) && this.host) this.lend = e.lend
      }),
      listen<RecordingEvent>('recording-state', (e) => {
        this.says(e.id, { recording: e.recording?.available ? e.recording : null, at: Date.now() })
        if (mine(e.id)) this.setRecording(e.recording)
      }),
      listen<BorrowEvent>('lend-borrow', (e) => void (mine(e.id) && (this.borrow = e.borrow))),
      listen<ShareRoleEvent>('share-role', (e) => void (mine(e.id) && this.guest && (this.guest = { ...this.guest, role: e.role }))),
      listen<ShareImageEvent>('share-image', (e) => void (mine(e.id) && this.guest && (this.guest = { ...this.guest, quality: e.quality, image: e.label }))),
      listen<Phase>('session-status', (e) => void (mine(e.id) && this.phase(e))),
      listen<string>('session-shown', (id) => void (mine(id) && this.settled())),
      listen<{ id: string; notice: IdleView | null }>('bar-idle', (e) => this.idling(e.id, e.notice)),
      listen<PsBar>('ps-bar', (b) => void (mine(b.id) && (this.console = b))),
      listen<PsStats>('ps-stats', (x) => {
        const rates = [...(this.consoles.get(x.id)?.rates ?? []), x.mbps].slice(-31)
        this.consoles.set(x.id, { stats: x, rates })
        if (mine(x.id)) ((this.consoleStats = x), (this.consoleSeconds = rates))
      }),
      listen<PsBarNav>('ps-bar-nav', (n) => void (mine(n.id) && this.deck.pad(n.key))),
      listen<string>('lang', (l) => {
        setLang(l)
        void load(['session', 'settings'], l === 'en' ? 'en' : 'fr')
      }),
    ]
    return () => off.forEach((p) => p.then((f) => f()))
  }

  /** Cachée, la fenêtre de la page est toute petite : elle attend d'avoir retrouvé sa largeur avant de se dessiner. */
  private async sized(width: number | null | undefined) {
    const there = () => !width || Math.abs(innerWidth - width) < 2
    if (there()) return
    await new Promise<void>((done) => {
      const end = () => {
        removeEventListener('resize', seen)
        clearTimeout(late)
        done()
      }
      const seen = () => there() && end()
      const late = setTimeout(end, 300)
      addEventListener('resize', seen)
    })
  }

  private async shown(x: Shown) {
    await this.sized(x.view)
    const other = x.id !== this.id
    this.id = x.id
    this.title = x.title
    this.profile = x.profile as Kept
    this.custom = !!x.custom
    this.mouse = x.mouse ?? 'auto'
    this.sessions = x.sessions ?? 1
    this.multi = !!x.multi
    this.keep = !!x.keep_sound
    this.guest = x.guest ?? null
    this.borrow = x.borrow ?? null
    this.share = x.share ?? this.shares.get(x.id) ?? null
    this.lend = x.lend ?? this.lends.get(x.id) ?? null
    this.route = x.route ?? this.routes.get(x.id) ?? null
    this.hdr = x.hdr ?? null
    this.mic = x.mic ?? null
    this.pen = x.pen?.shown ? x.pen : null
    this.wired = x.wired ?? null
    this.console = x.console ?? null
    this.near = x.near ?? null
    this.stirred++
    if (this.near && x.panel !== 'cut') return
    this.handle = x.handle ?? null
    this.now = Date.now()
    this.setRecording(x.recording ?? null)
    const s1 = this.seen.get(x.id)
    this.stats = s1?.stats ?? null
    this.seconds = s1?.seconds ?? []
    const ps = this.consoles.get(x.id)
    this.consoleStats = ps?.stats ?? null
    this.consoleSeconds = ps?.rates ?? []
    this.refusal = this.error = this.copied = null
    if (other) {
      this.info = null
      this.fit = this.fitNotice = null
      this.camera = null
      this.hours = null
      this.tab = 'share'
      this.weak = false
    }
    if (x.notice) this.told(x.notice, x.notice_kind ?? '', x.notice_icon ?? null)
    else if (x.panel === 'cut') this.phase({ id: x.id, phase: 'reconnecting', detail: null })
    else if (x.panel === 'elsewhere') this.elsewhere()
    // L'avis suit (`bar-idle`).
    else if (x.panel === 'idle') return
    // Le même raccourci ferme ce qu'il a ouvert.
    else if (x.panel === 'shortcuts') void this.shortcuts(!this.sheet)
    else {
      if (x.panel === 'lend') this.tab = 'lend'
      const p = x.panel === 'lend' ? 'share' : x.panel
      if (p === 'bar') {
        if (this.deck.isOpen()) this.deck.closeBar()
        else {
          this.deck.openBar()
          // Ouverte au clavier : elle s'y pilote.
          document.querySelector<HTMLElement>('.ks-barre button:not([aria-disabled=true])')?.focus({ preventScroll: true })
        }
      } else if (p && this.deck.isOpen() && this.deck.current() === p) this.deck.closeBar()
      else this.deck.openBar(p ?? undefined)
    }
    if (this.console) this.consoleSettings = await invoke<PsSettingsView>('ps_settings', { id: x.id }).catch(() => null)
    else {
      invoke<Camera>('session_camera_state', { id: x.id }).then((c) => x.id === this.id && (this.camera = c), () => {})
      this.reread()
    }
  }

  /** Les réglages de l'ordinateur et ce que la session en fait. */
  private reread = () => {
    const id = this.id
    if (!this.host) return
    invoke<BarInfo | null>('bar_info', { id }).then((i) => {
      if (id !== this.id) return
      this.info = i
      // La page s'ouvre après l'avis : la commande est là.
      if (i?.follow && !this.fit) this.fit = i.follow
    }, () => {})
  }

  private plugged = ''
  private second(x: SessionStats) {
    const before = this.seen.get(x.id)?.seconds ?? []
    const entry = { stats: x as Stats, seconds: [...before, x as Stats].slice(-31) }
    this.seen.set(x.id, entry)
    if (x.id !== this.id) return
    this.stats = entry.stats
    this.seconds = entry.seconds
    this.multi = x.screens > 1
    this.now = Date.now()
    this.weak = !!x.slow
    // Une manette arrive ou part : la liste tout de suite, ce que les jeux en voient quand l'ordinateur l'a dit.
    const pads = x.pads?.join()
    if (pads !== undefined && pads !== this.plugged) {
      this.plugged = pads
      this.reread()
      setTimeout(this.reread, 1000)
    }
  }

  /** « Le réseau ralentit » : l'app l'a vu (`notice::Slow`), `text` porte le débit voulu et celui d'à présent. */
  private slows(text: string) {
    const [n, m] = text.split(' ')
    this.tell({
      title: s('weakNetwork.theNetworkIsSlowingDown'),
      text: s('weakNetwork.theBitrateWentFromTo', { n, m }),
      icon: 'stats',
      tone: 'averti',
      ms: 14000,
      buttons: [
        { label: s('weakNetwork.seeWhy'), run: () => this.deck.openBar('stats') },
        { label: s('weakNetwork.lightenThePicture'), primary: true, run: () => void this.lighten() },
      ],
    })
  }
  private async lighten() {
    try {
      await invoke('session_lighten', { id: this.id })
      this.restarts()
      this.tell({ text: s('weakNetwork.pictureAt19201080And'), icon: 'ok' })
    } catch (e) {
      this.fail(e)
    }
  }

  /** Un autre appareil a pris la main, ou Admin y a mis fin : la dernière image reste dessous. */
  private elsewhere() {
    this.cut = false
    const answer = (resume: boolean) => () => {
      this.card = null
      void invoke('session_elsewhere', { resume })
    }
    this.card = {
      kind: 'elsewhere',
      title: s('openElsewhere.theSessionOnHasEnded', { n: this.title }),
      text: s('openElsewhere.anotherDeviceTookOverOr'),
      buttons: [
        { label: s('openElsewhere.backToHome'), run: answer(false) },
        { label: s('openElsewhere.takeBackControl'), primary: true, run: answer(true) },
      ],
    }
  }

  // ── Toujours là ? ─────────────────────────────────────────────────────────
  private idle: { id: string; notice: IdleView; ends: number | null } | null = null
  private idleClock: ReturnType<typeof setInterval> | undefined
  /** L'avis d'une session restée sans geste, ou sa levée. Il revient avec le même numéro : seul le décompte se recale. */
  private idling(id: string, notice: IdleView | null) {
    if (!notice) {
      if (this.idle?.id === id) this.idleGone()
      return
    }
    const fresh = this.idle?.notice.id !== notice.id || this.idle.id !== id
    this.idle = { id, notice, ends: notice.ends_in === null ? null : Date.now() + notice.ends_in * 1000 }
    // La coupure passe devant : sans image, l'avis ne se verrait pas.
    if (this.cut) return
    this.drawIdle()
    clearInterval(this.idleClock)
    this.idleClock = setInterval(() => this.drawIdle(), 1000)
    // Prévenue une fois la question vraiment peinte, et à chaque rappel de la Station.
    const seen = () => this.idle?.id === id && document.visibilityState === 'visible' && void invoke('idle_shown', { id, notice: notice.id })
    if (fresh) setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(seen)), 400)
    else seen()
  }
  private drawIdle() {
    const i = this.idle
    if (!i || this.cut) return
    const seconds = i.ends === null ? null : Math.max(0, Math.ceil((i.ends - Date.now()) / 1000))
    const mine = i.id === this.id
    const time = this.clockOf(this.live[i.id]?.recording ?? null, this.live[i.id]?.at ?? 0)
    const run = (f: () => void) => () => {
      this.idleGone()
      f()
    }
    this.now = Date.now()
    this.card = {
      kind: 'away',
      title: mine ? i.notice.title : i.notice.away,
      text: i.notice.text,
      left: seconds === null ? undefined : { seconds, of: 120 },
      recording: seconds === null ? time : undefined,
      buttons: [
        seconds === null
          ? { label: s('stillThere.stopRecording'), run: run(() => void invoke('session_record', { id: i.id, record: false }).catch(this.fail)) }
          : { label: i.notice.who === 'guest' ? s('leave.leave') : i.notice.who === 'watcher' ? (this.guest?.watch?.stop ?? s('leave.leave')) : s('common.disconnect'), run: run(() => void invoke('session_command', { id: i.id, command: 'disconnect' })) },
        { label: i.notice.stay, primary: true, run: () => this.stay() },
      ],
    }
  }
  private idleGone() {
    clearInterval(this.idleClock)
    this.idle = null
    if (this.card?.kind === 'away') this.card = null
  }
  private stayed = 0
  /** Un geste dans la page, que la session ne voit pas : quelqu'un est là. */
  stay = () => {
    if (this.idle) {
      void invoke('session_stay', { id: this.idle.id })
      return this.idleGone()
    }
    if (!this.id || Date.now() - this.stayed < 5000) return
    this.stayed = Date.now()
    void invoke('session_stay', { id: this.id }).catch(() => {})
  }

  // ── La liaison ────────────────────────────────────────────────────────────
  private phase(e: Phase) {
    if (e.phase === 'reconnecting') {
      if (!this.cut) this.cutAt = Date.now()
      this.cut = true
      this.card = {
        kind: 'cut',
        title: s('connectionLost.theConnectionDropped'),
        text: this.near?.lost ?? s('connectionLost.yourComputerKeepsRunningThe'),
        state: s('connectionLost.reconnecting'),
        buttons: [
          { label: this.near?.stop ?? (this.guest ? s('leave.leave') : s('common.disconnect')), run: () => (this.near ? this.stopDisplay() : this.ask({ do: 'leave' })) },
          // L'essai suivant n'attend pas : une connexion neuve. Un invité et un ami reviennent par leur code.
          ...(this.host && !this.near ? [{ label: s('connectionLost.tryAgain'), primary: true, run: () => void this.command('again') }] : []),
        ],
      }
    } else if (e.phase === 'first_images' || e.phase === 'preparing') this.dim = this.deck.isOpen()
    else if (e.phase === 'streaming') this.settled()
    else if (e.phase === 'ended' || e.phase === 'ending') this.settled(false)
  }
  private settled(tell = true) {
    const was = this.cut
    this.cut = false
    this.card = null
    this.dim = this.restarting = false
    if (!was) return
    // L'image est revenue : le clavier et les manettes aussi, sans attendre l'avis qui suit.
    if (!this.deck.isOpen()) void invoke('bar_closed', { id: this.id, focus: document.hasFocus() })
    if (tell && !this.near) void invoke('bar_tell', { id: this.id, kind: 'back', text: String(Math.max(1, Math.round((Date.now() - this.cutAt) / 1000))) })
  }

  /** « Arrêter » : ce PC n'est plus un écran. */
  stopDisplay = () => void invoke('session_command', { id: this.id, command: 'disconnect' }).catch(() => {})

  // ── Les avis ──────────────────────────────────────────────────────────────
  private told(text: string, kind: string, icon: string | null, live = false) {
    if (kind === 'camera_settings') return this.tell({ text, icon: 'camno', tone: 'averti', ms: 9000, buttons: [{ label: t('camera.open_settings'), run: () => void invoke('open_camera_settings') }] })
    if (kind.startsWith('pyrowave_'))
      return this.tell({ title: t(`pyrowave.banner_${kind.slice(9)}`), text, icon: 'image', tone: 'averti', ms: 9000, buttons: [{ label: t('pyrowave.switch_hevc'), run: () => void invoke('session_hevc', { id: this.id }).then(() => this.restarts(), this.fail) }] })
    if (kind === 'auto_network')
      return this.tell({
        text,
        icon: 'auto',
        ms: 9000,
        buttons: [
          {
            label: t('autotest.again'),
            run: () => {
              void invoke('autotest_later', { id: this.id })
              this.tell({ text: s('common.theTestWillRunWhen'), icon: 'auto' })
            },
          },
        ],
      })
    if (kind === 'arrival') return this.tell({ text: s(this.handle ? 'arrival.theMenuIsInThis' : 'arrival.theMenuIsAtThe'), ms: 5000 })
    if (kind === 'slow') return this.slows(text)
    if (kind === 'follow') return this.follows(JSON.parse(text) as Follow)
    if (kind === 'near') return this.nears(text)
    if (kind === 'near_said') return this.tell({ text, icon: 'suite', ms: 6000 }, live)
    if (kind === 'relay') return this.tell({ text: s('relayNotice.awayFromHomeThePicture'), icon: 'globe' }, true)
    if (kind === 'direct') return this.tell({ text, icon: this.route?.transport === 'direct_away' ? 'vite' : 'globe' }, live)
    if (kind === 'back') return this.tell({ text: s('connectionLost.youreBackAfterAS', { n: text }), icon: 'ok' })
    if (kind === 'reminder' || kind === 'reminder_pad') {
      // Une manette branchée : ses quatre touches, dessinées ; sinon le raccourci de la liste.
      const pads = kind === 'reminder_pad' ? ['L1', 'R1', 'Start', 'Select'] : undefined
      return this.tell({ text: pads ? s(this.handle ? 'arrival.menuAndShortcuts' : 'arrival.barAndShortcuts') : text, icon: pads ? 'pad' : 'clavier', pads, ms: 5000, low: !pads })
    }
    if (kind === 'loan_end' && this.borrow?.notice) return this.tell(takenBack(this.borrow.host, noticeBy(`${this.id} loan ${this.borrow.notice.at}`, this.borrow.notice.at) * 1000))
    if (kind === 'share' || kind === 'lend') return this.asked(kind, text, live)
    const icons: Record<string, string> = { gamepad: 'pad', mic: 'micro', camera: 'cam', record: 'rond', eye: 'oeil', keyboard: 'clavier', help: 'aide' }
    this.tell({ text, icon: icon ? (icons[icon] ?? icon) : undefined }, live)
  }

  /** L'écran suit la fenêtre (docs/ecran-fenetre.md) : textes et boutons du cœur. Refermer l'avis n'est pas répondre. */
  private follows(f: Follow) {
    this.fit = f.kind === 'offer' || f.kind === 'question' ? f : null
    // Seulement le sien : une demande d'invité a pu prendre la place.
    if (f.kind === 'cleared') return void (this.fitNotice && this.deck.endNotice(this.fitNotice))
    this.fitNotice = followNotice(f, (yes) => this.fits(yes))
    // À la suite de l'avis qui se lit : une demande d'invité garde sa place.
    this.tell(this.fitNotice, true)
  }
  private nearNotice: NoticeFacts | null = null
  /** Les autres appareils, vus de chaque session. */
  elsewheres = new SvelteMap<string, NearDesk>()
  /** La liste des appareils se relève seulement pendant qu'on la regarde. */
  private looking = false
  looks(on: boolean) {
    if (on === this.looking) return
    this.looking = on
    void invoke('near_look', { on }).catch(() => {})
  }
  /** Un autre appareil veut devenir un écran de cet ordinateur : c'est à qui s'en sert d'y répondre. Vide : retirée. */
  private nears(text: string) {
    if (this.nearNotice) this.deck.endNotice(this.nearNotice)
    this.nearNotice = null
    if (!text) return
    const a = JSON.parse(text) as NearAsk & { takes?: string }
    // « iPad prend la suite » : tant que cela dure, l'image et le son restent ici.
    if (a.takes) {
      const since = performance.now()
      const stay = () => void (performance.now() - since >= 500 && invoke('near_stay', { id: this.id, ask: a.takes }).catch(this.fail))
      this.nearNotice = { title: a.title, text: a.text, icon: 'suite', ms: 15_000, buttons: [{ label: s('addDisplay.cancel'), run: stay }] }
      return this.tell(this.nearNotice, true)
    }
    if (a.bring) {
      const say = (answer: NearAnswer) => () => void invoke('near_answer', { ask: a.id, answer }).catch(this.fail)
      const buttons = [{ label: s('common.decline'), run: say('no') }, { label: a.always ?? '', run: say('always') }, { label: a.once ?? '', run: say('once'), primary: true }]
      this.nearNotice = { title: a.title, text: [a.text, ...(a.stops ?? [])].join(' '), icon: 'suite', ms: Math.max(1000, a.until - Date.now()), buttons }
      return this.tell(this.nearNotice, true)
    }
    const answer = (yes: boolean) => () => void invoke('near_answer', { ask: a.id, answer: yes ? 'once' : 'no' }).catch(this.fail)
    this.nearNotice = { title: a.title, text: a.text, icon: 'ecranplus', ms: Math.max(1000, a.until - Date.now()), buttons: [{ label: s('common.decline'), run: answer(false) }, { label: s('common.accept'), run: answer(true), primary: true }] }
    this.tell(this.nearNotice, true)
  }
  private fits(yes: boolean) {
    this.fit = null
    if (this.fitNotice) this.deck.endNotice(this.fitNotice)
    void invoke('follow_answer', { id: this.id, yes })
  }

  /** Une demande à rejoindre ou à emprunter se règle dans l'avis même. */
  private asked(kind: 'share' | 'lend', text: string, live: boolean) {
    // Le panneau ouvert la montre déjà.
    if (live && this.deck.isOpen() && this.deck.current() === 'share' && this.tab === kind) return
    const q = kind === 'share' ? this.share?.requests.at(-1) : this.lend?.requests.at(-1)
    const detail = q ? this.from(q) : ''
    this.tab = kind
    if (kind === 'lend' && q) return this.borrows(q as LendRequest)
    this.deck.notify({
      title: detail ? text : undefined,
      text: detail || text,
      icon: kind === 'share' ? 'partage' : 'cle',
      ms: 14000,
      buttons: q
        ? [
            { label: s('common.decline'), run: () => this.ask({ do: 'answer', id: q.id, yes: false }) },
            { label: s('common.accept'), run: () => this.ask({ do: 'answer', id: q.id, yes: true }), primary: true },
          ]
        : [{ label: s('common.show'), run: () => this.deck.openBar('share') }],
    })
  }
  private borrows(q: LendRequest) {
    const answer = (yes: boolean) => void this.lendAct('lend_answer', { request: q.id, accept: yes, steam: this.steam ? 'host' : 'friend' })
    const slot = q.kind === 'slot'
    const which = `${this.id} ${q.id}`
    // Un créneau commence à son heure, même vu en retard ; une demande attend deux minutes ici.
    const start = slot && this.lend?.notice?.reason === 'slot_start' ? this.lend.notice.at : null
    const ends = start ? noticeBy(which, start) : answerBy(which)
    this.deck.notify(asked({ name: q.name, app: this.from({ app: q.app, away: false }), away: q.away, slot, ends: ends * 1000 }, answer, (n) => this.deck.notify(n)))
  }
  /** Un avis. Tant qu'une demande attend sa réponse, il passe après elle. */
  private tell(n: NoticeFacts, after = false) {
    this.deck.notify(n, after || !!(this.share?.requests.length || this.lend?.requests.length))
  }
  private fail = (e: unknown) => this.tell({ text: String(e), icon: 'aide', tone: 'averti' })

  // ── Les faits ─────────────────────────────────────────────────────────────
  private from(g: { app: string; away: boolean }) {
    return [APPS.includes(g.app) ? t(`share.app_${g.app}`) : '', g.away ? t('share.away') : ''].filter(Boolean).join(' · ')
  }
  private clockOf(v: { active: boolean; elapsed: number } | null, at: number) {
    if (!v?.active) return undefined
    const n = v.elapsed + Math.max(0, Math.floor((this.now - at) / 1000))
    const two = (x: number) => String(x).padStart(2, '0')
    return n >= 3600 ? `${Math.floor(n / 3600)}:${two(Math.floor(n / 60) % 60)}:${two(n % 60)}` : `${two(Math.floor(n / 60))}:${two(n % 60)}`
  }
  private get clock() {
    return this.clockOf(this.recording, this.recordedAt)
  }
  private setRecording(v: RecordingView | null) {
    this.recording = v?.available ? v : null
    this.recordedAt = this.now = Date.now()
  }
  private get codec() {
    return (this.stats?.decoder ?? '').split(' · ')[0].replace(/ .*/, '') || CODECS[(this.info?.settings.codec ?? this.info?.plan.plan.base.codec ?? 'hevc') as keyof typeof CODECS]
  }
  private get received() {
    const x = this.stats
    if (!x?.width) return []
    return [size(x.width, x.height), s('common.fps', { n: Math.round(x.fps) }), this.codec, x.decoder.includes('4:4:4') ? '4:4:4' : '', x.hdr ? 'HDR' : '', rate(x.mbps ?? 0)].filter(Boolean)
  }

  get facts(): SessionFacts {
    const { guest, borrow, console: game, stats: x } = this
    const plays = !guest || rolePlays(guest.role)
    const kbm = !guest || roleKbm(guest.role)
    const guests = this.share?.open ? this.share.guests.length : 0
    const asks = (this.share?.open ? this.share.requests.length : 0) + (this.lend?.requests.length ?? 0)
    const relayed = !!this.route?.via_relay
    const n = x?.audio_channels
    const soundOff = game ? game.muted : n === 0 || !!this.info?.muted
    const mic: BarFacts['mic'] = this.mic ? { on: this.mic.lit, help: s('micro.sendsThisDevicesMicrophoneTo'), why: this.mic.state === 'refused' ? (this.mic.reason ?? this.mic.tooltip) : undefined } : undefined
    const camera: BarFacts['camera'] = !guest && this.camera?.offered ? { on: this.camera.state !== 0, help: s('camera.offAtTheStartOf') } : undefined
    const name = this.name
    const bar: BarFacts = {
      name,
      title: guest ? (guest.watch ? this.title : s('guest.guestOn', { n: guest.host })) : borrow ? s('borrower.lentBy', { n: borrow.host }) : name,
      under: guest
        ? s(`role.${rolePads(guest.role) ? (roleKbm(guest.role) ? 'playerKeyboardAndMouse' : 'player') : roleKbm(guest.role) ? 'keyboardAndMouse' : 'spectator'}`)
        : borrow
          ? this.left(borrow)
          : relayed
            ? this.route!.label
            : game
              ? name.includes('PS4')
                ? 'PS4'
                : 'PlayStation'
              : s('common.directConnection'),
      tint: game ? 'rubis' : tintOf(this.id),
      role: game ? 'console' : guest ? 'guest' : borrow ? 'friend' : 'host',
      link: this.cut || this.card?.kind === 'elsewhere' ? 'cut' : this.weak ? 'weak' : 'ok',
      latency: game ? (this.consoleStats ? s('common.fps', { n: Math.round(this.consoleStats.fps) }) : '–') : x?.latency_ms != null ? s('common.ms', { n: number(x.latency_ms) }) : '–',
      picture: game
        ? `${this.consoleCustom ? s('profile.custom') : s('profile.auto')} · ${this.consoleStats ? (this.consoleStats.hevc ? 'H.265' : 'H.264') : 'H.265'}`
        : guest
          ? (guest.image ?? this.qualityName(guest.quality))
          : borrow
            ? this.codec
            : `${s(`profile.${this.custom ? 'custom' : PROFILES[this.profile]}`)} · ${this.codec}`,
      sound: soundOff ? s('common.soundOff') : s(n === 6 ? 'channels.51' : n === 8 ? 'channels.71' : 'channels.stereo'),
      muted: soundOff,
      controls: game ? s(game.pad ? 'playstation.dualsense' : 'playstation.keyboardAndMouse') : !plays ? undefined : kbm ? s(this.mouse === 'auto' ? 'mouse.auto' : this.mouse === 'jeu' ? 'mouse.gameMouse' : 'mouse.desktopMouse') : s('common.controller'),
      share: this.host
        ? {
            state: asks > 0 ? (asks === 1 ? s('count.n1Request') : t('share.requests_other', { count: asks })) : guests ? this.count(guests) : this.share?.open ? spaced(this.share.code) : s('sharePages.withACode'),
            alert: asks > 0,
          }
        : undefined,
      recording: this.clock !== undefined && !borrow ? { time: this.clock, locked: guest ? this.recording!.texts.guest_tooltip : undefined } : undefined,
      mic,
      camera,
      capture: game && !game.pad ? game.captured : undefined,
      rest: !!game,
      leave: guest ? (guest.watch?.stop ?? s('leave.leave')) : s('common.disconnect'),
      asks: !!borrow || (this.host && (!!this.recording?.active || guests > 0)),
    }
    const f: SessionFacts = { bar, menu: this.handle ? 'button' : 'bar', stats: game ? this.gameFigures() : this.figures(), sound: game ? { mute: { on: game.muted } } : this.sounds(mic, camera) }
    if (game) this.game(f)
    if (guest) {
      f.guestPicture = {
        quality: { options: shareQualities.map((value) => ({ value, label: this.qualityName(value) })), value: guest.quality, help: s('qualite.theHostAlwaysComesFirst') },
        screen: guest.watch && guest.watch.screens.length > 1 ? { options: guest.watch.screens.map((d) => ({ value: d.id, label: d.label })), value: this.watched } : undefined,
        received: this.received,
        restarting: this.restarting,
      }
    }
    if (borrow) f.friendPicture = { hdr: this.hdr ? { on: this.hdr.on, help: s('hdr.richerColoursAndBrighterHighlights'), why: this.hdr.available ? undefined : (this.hdr.reason ?? undefined) } : undefined, received: this.received, restarting: this.restarting }
    if (this.host) {
      if (this.info) f.picture = this.picture(this.info)
      f.computer = this.computer()
      f.share = this.sharing()
    }
    if (!game && plays) f.controls = this.controls(kbm)
    f.leave = { recording: this.host ? this.clock : undefined, guests, friend: borrow?.host }
    return f
  }

  private count = (n: number) => (n === 1 ? s('count.n1Guest') : s('count.guests', { n }))
  private left(b: BorrowBar) {
    const end = b.notice?.at ?? b.until
    return end ? leftText(end, this.now / 1000) : t('lend.until_taken', { host: b.host })
  }
  private qualityName = (q: ShareQuality) => s(`guestQuality.${{ auto: 'auto', host: 'sameAsHost', '2160p60': 'n4k60Hz', '1080p60': 'n1080p60Hz', '720p30': 'n720p30Hz' }[q]}`)
  private watched = $state<number | null>(null)

  private picture(i: BarInfo): PictureFacts {
    const c = i.settings
    const p = i.plan.plan
    const base = p.base
    const codec = c.codec ?? base.codec
    const live = (Object.keys(CODECS) as (keyof typeof CODECS)[]).find((k) => CODECS[k] === this.codec) ?? codec
    const pyro = live === 'pyrowave'
    const cable = this.wired === true && !this.route?.via_relay
    const why: Record<string, string | undefined> = {
      hevc: i.pc && !i.pc.hevc ? t('settings.format_hevc_no') : undefined,
      av1: i.pc && !i.pc.av1 ? t('settings.format_av1_no') : !i.av1 ? (i.mac ? r('formats.av1Mac', { n: this.name }) : r('formats.av1Non')) : undefined,
      pyrowave: !i.pyrowave ? r('formats.pyroNon', { n: this.name }) : !i.pc?.pyrowave ? t('pyrowave.cannot_decode', { device: t('pyrowave.this_device') }) : undefined,
    }
    // L'ordinateur n'encode pas toujours en HEVC : on dit ce qui arrive vraiment.
    const auto = pyro ? 2 : (c.profile === 'max' || c.profile === 'auto') && i.pyrowave && i.pc?.pyrowave && !cable ? 1 : 0
    let help = c.codec ? r(`formats.${c.codec}`) : r(`formats.autoT.${auto}`)
    if (!c.codec && live !== 'hevc' && !pyro) help = help.replace('HEVC', CODECS[live])
    const shaky = c.codec === 'pyrowave' && !cable
    if (shaky) help += ` ${r(this.route?.via_relay ? 'formats.relais' : 'formats.wifi')}`
    const deep = codec === 'hevc' ? !i.pc?.hevc444 : codec !== 'pyrowave'
    const hdr = i.plan.hdr
    const tone = i.plan.hdr_on ? 2 : (c.yuv444 ?? base.yuv444) && !deep ? 1 : 0
    const own = i.screen
    const same = !!c.custom && c.custom.width === own.width && c.custom.height === own.height
    const shape = c.window ? 3 : c.custom && !same ? 2 : c.max_4k && !c.custom ? 1 : 0
    const at = SIZES.findIndex(([w, h]) => w === c.custom?.width && h === c.custom?.height)
    const changed = +!!c.codec + +(c.yuv444 !== null) + +(c.mbps !== null) + +(c.reliable !== null)
    const fixed = c.virtual_display === false
    return {
      profile: PROFILES[c.profile],
      changed,
      received: this.received,
      restarting: this.restarting,
      bitrate: { auto: c.mbps === null, mbps: p.mbps, max: codec === 'pyrowave' ? values.manual_mbps.max_pyrowave : values.manual_mbps.max },
      adaptive: { on: c.adaptive ?? true, help: r(pyro ? 'debit.pause' : 'setting.adaptatif.help') },
      upscale: available.sharpUpscale ? upscaleShown(c, i.plan, this.stats, r('setting.agrandir.help', { lemoi: t('pyrowave.this_device') })) : undefined,
      format: { options: [{ value: 'auto', label: s('format.auto') }, ...Object.entries(CODECS).map(([value, label]) => ({ value, label, why: why[value] }))], value: c.codec ?? 'auto', help, warn: shaky },
      colours: {
        options: [0, 1, ...(hdr.shown ? [2] : [])].map((v) => ({ value: v, label: r(`value.couleurs.${v}`), why: v === 1 && deep ? r(codec === 'h264' ? 'couleursNon.h264' : 'couleursNon.av1') : v === 2 && !hdr.available ? (hdr.reason ?? undefined) : undefined })),
        value: tone,
        help: r(`couleursT.${tone}`),
      },
      size: { options: (available.followsWindow ? [0, 3, 1, 2] : [0, 1, 2]).map((v) => ({ value: v, label: r(`value.def.${v}`) })), value: fixed ? null : shape },
      fit: this.fit?.command,
      custom: shape === 2 ? { options: SIZES.map(([w, h], value) => ({ value, label: size(w, h) })), value: at < 0 ? null : at } : undefined,
      pace: { options: [0, 1, 2].map((v) => ({ value: v, label: r(`value.hz.${v}`) })), value: fixed ? null : c.window || !c.custom || c.custom.refresh === own.refresh ? 0 : c.custom.refresh === 60 ? 1 : c.custom.refresh === 30 ? 2 : null },
      displays: i.monitors > 1 && i.plan.enabled ? { options: [0, 1, 2].map((v) => ({ value: v, label: r(`value.vus.${v}`) })), value: ['auto', 'this', 'all'].indexOf(c.displays) } : undefined,
    }
  }

  private sounds(mic: BarFacts['mic'], camera: BarFacts['camera']): SoundFacts {
    const i = this.info
    const later = i && i.settings.audio !== i.started.audio
    const cams = this.camera?.cameras ?? []
    return {
      channels: i ? { options: ['auto', 'stereo', '51', '71', 'onTheComputer'].map((k, value) => ({ value, label: s(`channels.${k}`) })), value: AUDIO.indexOf(i.settings.audio), help: later ? r('prochaine') : undefined } : undefined,
      mute: { on: !!i?.muted || (!i && this.stats?.audio_channels === 0), help: s('muted.soundKeepsPlayingOnThe') },
      keep: this.sessions > 1 && this.stats?.audio_channels !== 0 ? { on: this.keep, help: s('garder.thisSessionStaysAudibleWhen') } : undefined,
      mic,
      camera,
      sources: cams.length > 1 ? { options: cams.map((c) => ({ value: c.id, label: c.name })), value: this.camera!.current } : undefined,
    }
  }

  private controls(kbm: boolean): ControlsFacts {
    const i = this.info
    const own = this.host && i
    const c = i?.settings
    const colon = lang() === 'fr' ? ' : ' : ': '
    return {
      keys: kbm ? (i?.mac ? MAC_KEYS : PC_KEYS).map(([id, k, does]) => ({ id, name: s(`keys.${k}`), does: s(`keys.${does}`) })) : [],
      mouse: { options: ['auto', 'bureau', 'jeu'].map((value) => ({ value, label: s(`mouseChoice.${{ auto: 'auto', bureau: 'desktop', jeu: 'game' }[value]}`) })), value: this.mouse },
      pen: this.pen ? { options: this.pen.choices.map((x) => ({ value: x.key, label: x.label })), value: this.pen.mode } : undefined,
      controlIsCommand: own && i.mac ? { on: c!.ctrl_command ?? true, help: s('ctrlCmd.copyPasteAndTheMacs') } : undefined,
      immersive: own ? { options: ['fullscreen', 'always', 'never'].map((value) => ({ value, label: s(`immersive.${{ fullscreen: 'inFullScreen', always: 'always', never: 'never' }[value]}`) })), value: c!.immersive ?? 'fullscreen' } : undefined,
      menu: own ? (c!.menu ?? 'bar') : undefined,
      clipboard: own ? { on: c!.clipboard, help: c!.clipboard !== i.started.clipboard ? r('prochaine') : undefined } : undefined,
      padsNote: own && !i.pads_ok && i.pads.length ? s('controllers.controllersUnavailableOnThisComputer') : undefined,
      pads: (i?.pads ?? []).map((p, n) => padLine(p, n, i!.pad_view, i!.pad_choice, !!own, colon)),
    }
  }

  private computer(): SessionFacts['computer'] {
    const i = this.info
    const near = this.host ? this.elsewheres.get(this.id) : undefined
    const device = (d: NearTaker) => ({ id: d.id, name: d.name, icon: (['phone', 'tablet', 'tv'].includes(d.kind) ? d.kind : 'laptop') as 'phone' | 'tablet' | 'tv' | 'laptop', busy: d.busy ? near?.busy : undefined })
    const others = this.computers.filter((c) => c.id !== this.id)
    return {
      displays: i && i.displays.length > 1 ? i.displays.map((d, n) => ({ id: d.id, name: s('displays.display', { n: n + 1 }), size: size(d.width, d.height) })) : [],
      shown: i?.shown ?? null,
      offers: [],
      elsewhere: near?.passes ? { devices: near.devices.map(device), waiting: near.going ? device(near.going) : undefined, help: near.help, nobody: near.nobody, windows: [], window: 0 } : undefined,
      others: others.map((c) => ({
        id: c.id,
        name: c.name,
        tint: tintOf(c.id),
        alive: c.state !== 'offline' || c.pick === 'waking',
        state: c.pick === 'show' ? s('displays.inSession') : c.pick === 'waking' ? s('displays.wakingTheComputer') : c.state === 'online' ? s('displays.online') : c.state === 'away' ? t('home.away') : c.state === 'offline' ? s('displays.offline') : t('common.searching'),
        action: c.watch && c.pick === 'connect' ? c.watch : ({ show: s('displays.show'), connect: s('displays.open'), wake: s('displays.wake'), retry: t('home.retry') } as Record<string, string>)[c.pick],
      })),
      full: others.some((c) => c.pick === 'full'),
      settings: true,
      refusal: this.refusal ?? undefined,
    }
  }

  private sharing(): ShareFacts {
    const x = this.share
    const l = this.lend
    const rec = this.recording
    const onLend = this.tab === 'lend'
    const phase = onLend ? this.lendRelay.value : this.shareRelay.value
    const guest = (g: ShareGuest) => ({
      id: g.id,
      name: g.name,
      role: s(`role.${rolePads(g.role) ? (roleKbm(g.role) ? 'playerKeyboardAndMouse' : 'player') : roleKbm(g.role) ? 'keyboardAndMouse' : 'spectator'}`),
      detail: [this.from(g), g.image ?? '', g.since != null ? t('share.since', { duration: sinceText(g.since, this.now / 1000) }) : ''].filter(Boolean).join(' · '),
      pads: rolePads(g.role),
      keyboard: roleKbm(g.role),
    })
    const qr = onLend ? l?.code?.qr : x?.qr
    const no = ['PyroWave', 'AV1'].includes(this.codec) && !rec?.active
    return {
      tab: this.tab,
      refused: onLend
        ? l && ['unsupported', 'unavailable', 'disabled'].includes(l.availability)
          ? t(`lend.${l.availability}`)
          : undefined
        : this.tab === 'record'
          ? !rec
            ? t('bar.record_newer')
            : !rec.allowed && !rec.active
              ? rec.texts.disabled
              : no
                ? s('recording.pyrowaveAndAv1CantBe')
                : undefined
          : x && ['unsupported', 'disabled'].includes(x.availability)
            ? (x.text ?? undefined)
            : undefined,
      error: this.error ?? undefined,
      busy: this.busy,
      waiting: phase === 'waiting',
      note: phase === 'waiting' ? t('share.relay_preparing') : phase === 'unreachable' ? t('share.relay_down') : undefined,
      copied: this.copied ?? undefined,
      code: onLend ? (l?.code ? spaced(l.code.code) : undefined) : x?.open ? spaced(x.code) : undefined,
      link: onLend ? l?.code?.web || l?.code?.link : x?.web || x?.link,
      qr: qr ? { n: qr.size, d: qr.path } : undefined,
      requests: onLend
        ? (l?.requests ?? []).map((q: LendRequest) => ({ id: q.id, title: t(q.kind === 'slot' ? 'lend.slot_notice' : 'lend.wants_to_borrow', { name: q.name }), detail: [this.from(q), t('lend.accept_closes')].filter(Boolean).join(' · ') }))
        : (x?.requests ?? []).map((g) => ({ id: g.id, title: s('share.wantsToJoin', { n: g.name }), detail: this.from(g), locked: x?.full ? t('share.limit') : undefined })),
      guests: (x?.guests ?? []).map(guest),
      full: x?.full ? t('share.limit') : undefined,
      speak: x?.guests_speak ?? undefined,
      duration: this.duration,
      steam: this.steam,
      recording: this.clock,
    }
  }

  private pad31 = (v: (number | null)[]) => [...Array.from({ length: Math.max(0, 31 - v.length) }, () => null), ...v]
  private figures(): StatsFacts {
    const x = this.stats
    const frame = 1000 / Math.max(30, x?.refresh || x?.fps || 60)
    const c = x?.chain ?? []
    const goal = x?.target?.mbps ?? this.info?.plan.plan.mbps ?? Math.max(1, x?.mbps ?? 1)
    const sum = (f: (y: Stats) => number | undefined) => String(this.seconds.reduce((a, y) => a + (f(y) ?? 0), 0))
    const rows: [string, string][] = []
    if (x?.target) rows.push([s('statistics.targetBitrate'), x.target.text])
    rows.push([s('statistics.connection'), this.route && this.route.transport !== 'direct' ? t(`relay.path_${this.route.transport}`) : s('common.direct')])
    rows.push([s('statistics.network'), s('statistics.roundTripMs', { n: x?.rtt_ms != null ? number(x.rtt_ms) : '–' })])
    if (x) rows.push([s('group.picture'), [...(x.screens > 1 ? [t('stats.screens', { count: x.screens })] : []), ...this.received.slice(0, -1)].join(' · ')])
    if (x?.lowered) rows.push([s('common.resolution'), x.lowered])
    if (x?.audio_buffer_ms != null && x.audio_output_ms != null) rows.push([s('group.sound'), t('stats.sound_line', { buffer: s('common.ms', { n: Math.round(x.audio_buffer_ms) }), output: s('common.ms', { n: Math.round(x.audio_output_ms) }) })])
    if (this.camera?.line) rows.push([s('common.camera'), this.camera.line])
    rows.push([s('statistics.lostFrames'), sum((y) => y.lost_frames)], [s('statistics.lostPackets'), sum((y) => y.lost_packets)], [s('statistics.keyframes'), sum((y) => y.keyframes)])
    return {
      latency: x?.latency_ms ?? null,
      frame,
      steps: (
        [
          ['computer', 'capture', 'fromCapturingTheFrameTo'],
          ['computer', 'encoding', 'frameCompressionByTheComputers'],
          ['computer', 'sending', 'packetisingAndSendingOverThe'],
          ['network', 'network', 'fromLeavingTheComputerTo'],
          ['here', 'decoding', 'frameDecompressionByThisDevice'],
          ['here', 'display', 'renderingAndWaitingForThe'],
        ] as const
      ).map(([place, k, help], n) => ({ place, name: s(`step.${k}`), ms: c[n] ?? null, help: s(`stepHelp.${help}`) })),
      curves: [
        { name: s('statistics.latency'), values: this.pad31(this.seconds.map((y) => y.latency_ms)), guide: frame, guideName: s('statistics.n1Frame'), crosses: true, text: (v) => s('common.ms', { n: number(v) }) },
        { name: s('statistics.bitrate'), values: this.pad31(this.seconds.map((y) => y.mbps ?? 0)), guide: goal, guideName: s('statistics.targetBitrate'), text: rate },
      ],
      rows,
      pinned: this.pinned,
      relayed: this.guest && this.route?.via_relay ? s('path.aGuestAlwaysGoesThrough') : undefined,
      direct: this.host && this.info?.direct ? { on: !!this.info.settings.direct, help: this.info.direct } : undefined,
    }
  }

  // ── Une partie sur une console ────────────────────────────────────────────
  private get consoleCustom() {
    const c = this.consoleSettings?.settings
    return !!c && (c.resolution !== 'auto' || c.fps !== 60 || c.codec !== 'auto')
  }
  private gameFigures(): StatsFacts {
    const x = this.consoleStats
    const goal = (x?.target_kbps ?? 15000) / 1000
    return {
      latency: null,
      frame: 0,
      steps: [],
      curves: [{ name: s('statistics.bitrate'), values: this.pad31(this.consoleSeconds), guide: goal, guideName: s('statistics.targetBitrate'), text: rate }],
      rows: x
        ? [
            [s('playstation.received'), `${s('common.fps', { n: Math.round(x.fps) })} · ${s('common.mbitS', { n: number(x.mbps) })}`],
            [s('group.picture'), [size(x.width, x.height), s('common.fps', { n: x.fps_asked }), x.hevc ? 'H.265' : 'H.264', x.hdr ? 'HDR' : ''].filter(Boolean).join(' · ')],
            [s('playstation.requestedBitrate'), rate(goal)],
            [s('statistics.connection'), this.route?.via_relay ? this.route.label : s('common.direct')],
            [s('statistics.lostFrames'), String(x.lost)],
            [s('playstation.repairedFrames'), String(x.recovered)],
          ]
        : [],
      pinned: this.pinned,
    }
  }
  private game(f: SessionFacts) {
    const v = this.consoleSettings
    const x = this.consoleStats
    if (!v) return
    const c = v.settings
    f.consolePicture = {
      received: x ? [size(x.width, x.height), s('common.fps', { n: Math.round(x.fps) }), x.hevc ? 'H.265' : 'H.264', x.hdr ? 'HDR' : ''].filter(Boolean) : [],
      size: { options: ['Auto', '1080p', '720p', '540p'].map((label, value) => ({ value, label })), value: ['auto', 'p1080', 'p720', 'p540'].indexOf(c.resolution) },
      pace: { options: [60, 30].map((n, value) => ({ value, label: String(n) })), value: c.fps === 30 ? 1 : 0 },
      format: v.model === 'PS4' ? undefined : { options: ['Auto', 'H.264', 'H.265'].map((label, value) => ({ value, label })), value: ['auto', 'h264', 'h265'].indexOf(c.codec) },
      formatNote: v.model === 'PS4' ? s('playstation.264') : undefined,
    }
    f.consoleControls = { pad: !!this.console?.pad, rumble: c.rumble, triggers: c.triggers, capture: !!this.console?.captured, keys: true } satisfies ConsoleControls
  }
  private saveConsole(change: Partial<PsSettingsView['settings']>) {
    const v = this.consoleSettings
    if (!v) return
    this.consoleSettings = { ...v, settings: { ...v.settings, ...change } }
    void invoke('ps_save_settings', { id: v.id, settings: this.consoleSettings.settings }).catch(this.fail)
  }

  // ── Les demandes ──────────────────────────────────────────────────────────
  /** Les raccourcis de l'app, quand la page a le clavier. */
  key = async (e: KeyboardEvent) => {
    if (!e.ctrlKey || !e.altKey || !e.shiftKey || e.repeat) return
    const k = e.code.replace(/^Key/, '')
    const host = this.host
    const does: Record<string, (() => void) | undefined> = {
      B: () => this.deck.closeBar(),
      S: () => (this.deck.current() === 'stats' ? this.deck.closeBar() : this.deck.openBar('stats')),
      O: host ? () => (this.deck.current() === 'computer' ? this.deck.closeBar() : this.deck.openBar('computer')) : undefined,
      D: () => this.ask({ do: 'leave' }),
      F: () => this.ask({ do: 'fullscreen' }),
      M: () => void this.command('mouse'),
      R: host ? () => this.ask({ do: 'record' }) : undefined,
      V: this.mic ? () => this.ask({ do: 'mic', on: !this.mic!.on }) : undefined,
      C: this.camera?.offered ? () => this.ask({ do: 'camera', on: this.camera!.state === 0 }) : undefined,
      P: this.pen ? () => this.ask({ do: 'pen', value: this.pen!.mode === 'mouse' ? 'pressure' : 'mouse' }) : undefined,
    }
    const act = does[k]
    if (act) {
      e.preventDefault()
      return act()
    }
    if (await invoke<boolean>('shortcuts_list_key', { vk: e.keyCode }).catch(() => false)) void this.shortcuts(!this.sheet)
  }

  private restarts() {
    this.restarting = true
    setTimeout(() => (this.restarting = false), 6000)
  }
  /** Garde un réglage de l'ordinateur et l'applique à la session ; la page le montre tout de suite. */
  private async set(change: Partial<Settings>, restarts = true) {
    const i = this.info
    if (!i) return
    const id = this.id
    this.info = { ...i, settings: { ...i.settings, ...change } }
    if (restarts) this.restarts()
    try {
      const now = await invoke<BarInfo>('session_settings', { id, change })
      if (id === this.id) this.info = now
    } catch (e) {
      if (id === this.id) this.info = i
      this.restarting = false
      this.fail(e)
    }
  }
  private async pickProfile(p: Kept) {
    try {
      const done = await invoke<Chosen>('session_profile', { id: this.id, profile: p })
      if (done === 'later') this.tell({ text: s('common.theTestWillRunWhen'), icon: 'auto' })
      else this.restarts()
      this.reread()
    } catch (e) {
      this.fail(e)
    }
  }
  private shape(value: number) {
    const own = this.info!.screen
    if (value === 3) return this.set({ window: true, custom: null, max_4k: false })
    if (value === 2) return this.set({ window: false, custom: { width: 1920, height: 1080, refresh: Math.min(60, own.refresh) } })
    return this.set({ window: false, custom: null, max_4k: value === 1 })
  }
  private pace(value: number) {
    const i = this.info!
    const own = i.screen
    const refresh = value === 0 ? own.refresh : value === 1 ? 60 : 30
    const now = i.settings.custom ?? (i.settings.max_4k && own.width > 3840 ? { width: 3840, height: 2160 } : { width: own.width, height: own.height })
    const custom = { width: now.width, height: now.height, refresh }
    // La taille et la cadence de cet écran : plus rien n'est sur mesure.
    if (i.settings.window) {
      if (value === 0) return
      // La fenêtre ne garde pas une cadence à elle : la définition redevient celle de cet écran, et l'avis le dit.
      this.tell({ text: `${r('setting.def.label')}${lang() === 'fr' ? ' : ' : ': '}${r('value.def.0')}`, icon: 'image' })
    }
    return this.set({ window: false, custom: value === 0 && custom.width === own.width && custom.height === own.height ? null : custom })
  }

  /** Une action du partage ou du prêt : Admin répond avec l'état à jour. */
  private async act<T>(call: () => Promise<T>, done: (v: T, mine: boolean) => void) {
    if (this.busy) return
    const id = this.id
    this.busy = true
    this.error = null
    try {
      done(await call(), id === this.id)
    } catch (e) {
      if (id === this.id) this.error = String(e)
    } finally {
      this.busy = false
    }
  }
  private shareAct = (cmd: string, args: Record<string, unknown> = {}) => {
    const id = this.id
    return this.act(
      () => invoke<Share>(cmd, { id, ...args }),
      (v, mine) => {
        this.shares.set(id, v)
        if (mine) this.share = v
      },
    )
  }
  private lendAct = (cmd: string, args: Record<string, unknown> = {}) => {
    const id = this.id
    return this.act(
      () => invoke<LendPanel>(cmd, { id, ...args }),
      (v, mine) => {
        this.lends.set(id, v)
        if (mine) this.lend = v
      },
    )
  }
  private async copy() {
    const text = this.sharing().link
    if (!text) return
    let ok = true
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      ok = await invoke('copy_text', { text }).then(() => true, () => false)
    }
    this.copied = ok ? 'ok' : 'fail'
    if (ok) setTimeout(() => this.copied === 'ok' && (this.copied = null), 3000)
  }
  private async other(id: string) {
    const c = this.computers.find((x) => x.id === id)
    if (!c) return
    this.refusal = null
    try {
      if (c.pick === 'show') {
        this.deck.closeBar()
        await invoke('show_session', { id })
      } else if (c.pick === 'connect') {
        // Droit « Regarder » seul : la Station fait entrer ce PC en spectateur.
        if (c.watch) await invoke('share_connect', { id: (await invoke<{ id: string }>('share_watch', { id })).id })
        else await invoke('connect', { id })
        this.deck.closeBar()
        this.tell({ text: s('displays.opensInAnotherWindow', { n: c.name }), icon: 'ordi' })
      } else {
        await invoke(c.pick === 'wake' ? 'wake' : 'poll_now', { id })
        this.computers = await invoke<BarComputer[]>('bar_computers')
      }
    } catch (e) {
      this.refusal = String(e)
    }
  }
  private command = (command: string) => invoke('session_command', { id: this.id, command })

  shortcuts = async (open: boolean) => {
    if (!open) return void (this.sheet = null)
    const x = await invoke<ShortcutSheet | null>('shortcuts_sheet', { id: this.id }).catch(() => null)
    if (!x) return
    const [first, ...rest] = x.sections
    const part = (p: (typeof x.sections)[number]) => ({ title: p.title, text: p.note, items: p.rows.map((q) => ({ keys: q.keys, label: q.when ? `${q.action} (${q.when})` : q.action })) })
    this.sheet = { left: first ? [part(first)] : [], right: rest.map(part) }
  }

  ask: Asks = (a) => {
    const { id } = this
    switch (a.do) {
      case 'profile':
        return void this.pickProfile(kept(a.value))
      case 'back-to-profile':
        return void this.pickProfile(this.profile)
      case 'bitrate-auto':
        return void this.set({ mbps: null }, false)
      case 'bitrate':
        return void this.set({ mbps: a.value }, false)
      case 'adaptive':
        return void this.set({ adaptive: a.on }, false)
      case 'format': {
        const codec = a.value === 'auto' ? null : (a.value as NonNullable<Settings['codec']>)
        const c = this.info!.settings
        const change: Partial<Settings> = { codec }
        // PyroWave demande dix fois plus de débit : un débit réglé à la main ne passe pas de l'un à l'autre.
        if (c.mbps !== null && (c.codec === 'pyrowave') !== (codec === 'pyrowave')) change.mbps = codec === 'pyrowave' ? null : Math.min(c.mbps, values.hevc_after_pyrowave_mbps)
        if (codec === 'h264' || codec === 'av1') change.yuv444 = null
        return void this.set(change)
      }
      case 'colours': {
        const base = this.info!.plan.plan.base.yuv444
        if (a.value === 2) return void this.set({ hdr: true })
        const wanted = a.value === 1
        return void this.set({ ...(this.info!.settings.hdr !== false && this.info!.plan.hdr.shown ? { hdr: false } : {}), yuv444: wanted === base ? null : wanted })
      }
      case 'size':
        return void this.shape(a.value)
      case 'custom': {
        const [width, height] = SIZES[a.value]
        return void this.set({ window: false, custom: { width, height, refresh: this.info!.settings.custom?.refresh ?? 60 } })
      }
      case 'fit':
        return this.fits(true)
      case 'pace':
        return void this.pace(a.value)
      case 'displays':
        return void this.set({ displays: (['auto', 'this', 'all'] as const)[a.value] })
      case 'all-settings':
      case 'computer-settings':
        this.deck.closeBar()
        return void invoke('bar_settings', { id })
      case 'friend-hdr':
        return void invoke('session_hdr', { id, on: a.on }).then(() => this.restarts(), this.fail)
      case 'quality': {
        const q = a.value as ShareQuality
        if (!this.guest || q === this.guest.quality) return
        const before = this.guest
        this.guest = { ...before, quality: q }
        return void invoke('share_quality', { id, quality: q }).catch((e) => ((this.guest = before), this.fail(e)))
      }
      case 'guest-screen':
        this.watched = a.value
        return void invoke('share_watch_screen', { id, display: a.value }).catch(this.fail)
      case 'channels':
        return void this.set({ audio: AUDIO[a.value] }, false)
      case 'mute':
        if (this.console) return void this.command('mute')
        if (this.info) this.info = { ...this.info, muted: a.on }
        return void invoke('session_mute', { id, on: a.on }).catch(this.fail)
      case 'keep':
        this.keep = a.on
        return void invoke('session_keep_sound', { id, on: a.on }).catch(this.fail)
      case 'mic':
        return void invoke('session_microphone', { id, on: a.on }).catch(this.fail)
      case 'camera':
        return void invoke<Camera>('session_camera', { id, on: a.on }).then((c) => (this.camera = c), this.fail)
      case 'source':
        return void invoke<Camera>('session_camera_pick', { id, camera: a.value }).then((c) => (this.camera = c), this.fail)
      case 'key':
        void this.command(`keys:${a.value}`)
        return this.tell({ text: s('common.sent', { n: s(`keys.${[...PC_KEYS, ...MAC_KEYS].find((k) => k[0] === a.value)![1]}`) }), icon: 'clavier', ms: 1800 })
      case 'mouse': {
        const before = this.mouse
        this.mouse = a.value
        return void invoke('session_mouse', { id, mode: a.value }).catch((e) => ((this.mouse = before), this.fail(e)))
      }
      case 'pen':
        if (this.pen) this.pen = { ...this.pen, mode: a.value as BarPen['mode'] }
        return void invoke('session_pen', { id, mode: a.value }).catch(this.fail)
      case 'command':
        return void this.set({ ctrl_command: a.on }, false)
      case 'immersive':
        return void this.set({ immersive: a.value as Settings['immersive'] }, false)
      case 'menu':
        return void this.set({ menu: a.value }, false)
      case 'clipboard':
        return void this.set({ clipboard: a.on }, false)
      case 'direct':
        return void this.set({ direct: a.on }, false)
      case 'pad-seen':
        // La manette se reconnecte un instant : l'ordinateur dit ensuite ce qu'il montre aux jeux.
        return void this.set(keeps(a.value as PadView), false).then(() => setTimeout(this.reread, 1000))
      case 'pin':
        this.pinned = a.on
        return
      case 'tab':
        this.tab = a.value
        this.error = this.copied = null
        if (a.value === 'lend' && this.lend?.availability === 'available') void this.lendAct('lend_state')
        return
      case 'code':
        return void this.shareAct(this.share?.open ? 'share_code' : 'share_open')
      case 'copy':
        return void this.copy()
      case 'answer':
        if (this.tab === 'lend') return void this.lendAct('lend_answer', { request: a.id, accept: a.yes, steam: this.steam ? 'host' : 'friend' })
        return void this.shareAct(a.yes ? 'share_accept' : 'share_refuse', { guest: a.id })
      case 'right': {
        const g = this.share?.guests.find((x) => x.id === a.id)
        if (!g) return
        const role: ShareRole = a.right === 'pads' ? roleOf(!rolePads(g.role), roleKbm(g.role)) : roleOf(rolePads(g.role), !roleKbm(g.role))
        return void this.shareAct('share_guest', { guest: g.id, role })
      }
      case 'remove':
        return void this.shareAct('share_kick', { guest: a.id })
      case 'speak':
        return void this.shareAct('share_speak', { on: a.on })
      case 'stop-sharing':
        return void this.shareAct('share_close').then(() => this.share?.open === false && this.tell({ text: s('share.sharingStopped'), icon: 'partage' }))
      case 'duration':
        this.hours = a.value
        return
      case 'steam':
        this.steam = a.value
        return
      case 'lend-code':
        return void this.lendAct('lend_code', { duration: lendDurations[this.duration], steam: this.steam ? 'host' : 'friend' })
      case 'cancel-lend':
        return void this.lendAct('lend_cancel_code')
      case 'record': {
        const on = !this.recording?.active
        return void this.act(
          () => invoke<RecordingView | null>('session_record', { id, record: on }),
          (v, mine) => {
            if (!mine) return
            this.setRecording(v)
            if (on && v?.active) this.tell({ text: s('recording.recordingStartedOnTheComputer'), icon: 'rond', tone: 'rouge' })
          },
        )
      }
      case 'display':
        if (this.info) this.info = { ...this.info, shown: a.value }
        this.restarts()
        return void invoke('session_display', { id, display: a.value }).catch(this.fail)
      case 'elsewhere-device':
        return void invoke('near_send', { id: this.id, device: a.value }).catch(this.fail)
      case 'elsewhere-cancel':
        return void invoke('near_stay', { id: this.id, ask: null }).catch(this.fail)
      case 'other':
        return void this.other(a.value)
      case 'fullscreen':
        return void this.command('fullscreen')
      case 'leave':
        this.deck.closeBar()
        return void this.command('disconnect')
      case 'give-back':
        this.deck.closeBar()
        return void invoke('lend_give_back', { id }).catch(this.fail)
      case 'capture':
        this.deck.closeBar()
        return void this.command('mouse')
      case 'rest':
        this.deck.closeBar()
        this.tell({ text: s('playstation.theConsoleIsGoingInto'), icon: 'lune' })
        return void this.command('rest')
      case 'console-keys':
        this.deck.closeBar()
        return void this.command('settings')
      case 'upscale':
        // Il s'était coupé tout seul : le réglage n'a pas changé, il a pourtant de nouveau sa chance.
        if (a.on && this.stats?.upscale?.cut) {
          this.stats = { ...this.stats, upscale: { help: '', cut: false } }
          void invoke('session_upscale_again', { id })
        }
        return void this.set({ upscale: a.on }, false)
      case 'sharpness':
        return void this.set({ sharpness: a.value }, false)
      case 'console-size':
        return this.saveConsole({ resolution: (['auto', 'p1080', 'p720', 'p540'] as const)[a.value] })
      case 'console-pace':
        return this.saveConsole({ fps: a.value ? 30 : 60 })
      case 'console-format':
        return this.saveConsole({ codec: (['auto', 'h264', 'h265'] as const)[a.value] })
      case 'rumble':
        return this.saveConsole({ rumble: a.value })
      case 'triggers':
        return this.saveConsole({ triggers: a.value })
    }
  }

  /** Les trois chiffres gardés à l'écran. */
  get figuresPinned(): string[] | null {
    if (!this.pinned) return null
    if (this.console) return this.consoleStats ? [s('common.fps', { n: Math.round(this.consoleStats.fps) }), s('common.mbitS', { n: number(this.consoleStats.mbps) })] : null
    const x = this.stats
    return x ? [...(x.latency_ms != null ? [s('common.ms', { n: number(x.latency_ms) })] : []), s('common.fps', { n: Math.round(x.fps) }), rate(x.mbps ?? 0)] : null
  }
  /** Les témoins sur l'image de chaque session, barre fermée. */
  signsOf(id: string): Sign[] {
    const v = this.live[id]
    if (!v) return []
    const l: Sign[] = []
    const time = this.clockOf(v.recording, v.at)
    if (time !== undefined) l.push({ icon: 'rond', tone: 'rec', label: s('recording.recording'), time })
    if (this.weak && id === this.id) l.push({ icon: 'stats', tone: 'averti', label: s('state.weakNetwork') })
    if (v.mic) l.push({ icon: 'micro', label: s('micro.microphoneSentToTheComputer') })
    // 2 : envoyée.
    if (v.camera === 2) l.push({ icon: 'cam', tone: 'rec', label: s('common.camera') })
    return l
  }
}
