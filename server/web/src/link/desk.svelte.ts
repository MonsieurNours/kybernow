// Le pont entre la session du navigateur et les commandes communes ($cristal/session) : ce que la barre et ses panneaux
// disent (`facts`), ce qu'ils demandent (`ask`). Ce que ce navigateur ne sait pas faire n'a pas de fait : sa ligne ne se
// montre pas (caméra, HDR, écrans, consoles). La page (Session.svelte) porte la barre ; la session n'en sait rien.

import { untrack } from 'svelte'
import qrcode from 'qrcode-generator'
import { lang, tx } from '$cristal/texts'
import type { Asks, BarFacts, CardFacts, ControlsFacts, NoticeFacts, Panel, PictureFacts, SessionFacts, ShareFacts, ShareTab, ShortcutFacts, Sign, SoundFacts, StatsFacts } from '$cristal/session'
import { joinedGuests, shareRequests, type LendSteam, type LendView, type ShareQuality, type ShareView } from '../lib/api'
import { copyText, sinceText } from '../lib/format'
import { t, tn } from '../lib/i18n/index.svelte'
import { askingRequests, LEND_DURATIONS, proposedDuration, slotStarting } from '../lib/lend'
import { errorText } from '../lib/store.svelte'
import { backend } from './backend'
import { hasKeyboardLock, isAppleDevice, isTouch } from './device'
import { sessionMenu, setSessionMenu } from './floatmenu.svelte'
import { rights, roleOf } from './guestrules'
import { MAC_KEYS, PC_KEYS } from './keysmenu'
import type { LiveSession } from './livesession.svelte'
import { MAX_MBPS, MAX_MBPS_PYROWAVE, MIN_MBPS } from './plan'
import { PROFILES, type Codec, type MouseMode, type Profile, type TouchMode } from './prefs'
import { whyUnavailable } from './pyrowave/state.svelte'
import { formatLabel, QUALITIES } from './share'
import { w } from './text'

const s = (k: string, p?: Record<string, string | number>) => tx('session', k, p)
const r = (k: string, p?: Record<string, string | number>) => tx('settings', k, p)

const PROFILE = { jeu: 'game', bureau: 'desktop', max: 'max' } as const
const kept = (v: string) => (Object.keys(PROFILE) as Profile[]).find((k) => PROFILE[k as keyof typeof PROFILE] === v)!
const MOUSE = { auto: 'auto', bureau: 'desktop', jeu: 'game' } as const
const APPS = ['mac', 'windows', 'linux', 'ios', 'tvos', 'android', 'webos', 'web']
/** Un lien du relais en préparation : passé ce temps, celui du réseau. */
const RELAY_WAIT_MS = 10_000
/** Le compte à rebours de « Vous êtes toujours là ? » : deux minutes (docs/sessions-inactives.md). */
const IDLE_WARNING = 120
/** Mesures gardées pour une courbe (metrics.svelte.ts), et celle du moment. */
const POINTS = 31

export const number = (v: number, digits = 1) => (lang() === 'fr' ? v.toFixed(digits).replace('.', ',') : v.toFixed(digits))
const ms = (v: number) => s('common.ms', { n: number(v) })
const size = (w: number, h: number) => `${w} × ${h}`
const spaced = (code: string) => (code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code)

/** Ce que la page sait faire pour le pont. */
export interface Page {
  deck: () => { closeBar(): void; current(): Panel | null; notify(n: NoticeFacts, after?: boolean): void } | null
  /** Un avis à la suite de celui qui se lit ; il attend l'image si elle n'est pas là. */
  notify(n: NoticeFacts): void
  fullscreen(): void
  keyboard(open: boolean): void
  keyboardOpen(): boolean
  touch(): TouchMode
  setTouch(m: TouchMode): void
  settings(): void
}

export class Desk {
  pinned = $state(false)
  sheet = $state.raw<ShortcutFacts | null>(null)
  private tab = $state<ShareTab>('share')
  private busy = $state(false)
  private error = $state<string | null>(null)
  private copied = $state<'ok' | 'fail' | null>(null)
  private duration = $state<number | null>(null)
  private steam = $state(0)
  private now = $state(Date.now())
  private pads = $state.raw<string[]>([])
  /** Le presse-papiers de cette session : il se choisit à son départ. */
  private readonly clipboard: boolean
  private lendView = $state.raw<LendView | null>(null)
  private waits = new Map<string, number>()
  private known = new Set<string>()
  private slot = ''
  private cutAt = 0
  private wasCut = false

  constructor(
    private s: LiveSession,
    private page: Page,
  ) {
    this.clipboard = s.prefs.clipboard
    // Un avis se dessine tout de suite : hors du suivi, pour qu'il ne relance pas ce qui l'a demandé.
    $effect(() => {
      const [asked, slot] = [this.asked, this.starting]
      untrack(() => this.tell(asked, slot))
    })
    $effect(() => {
      const cut = !!this.s.reconnecting && this.s.phase === 'live'
      untrack(() => this.watchLink(cut))
    })
  }

  /** Chaque seconde pendant l'image : les durées et les manettes branchées. */
  tick() {
    this.now = Date.now()
    const names = [...(navigator.getGamepads?.() ?? [])].filter((p): p is Gamepad => !!p).map((p) => p.id.replace(/\s*\((?:STANDARD GAMEPAD|Vendor).*$/i, '').replace(/^[0-9a-f]{4}-[0-9a-f]{4}-/i, '').trim())
    if (names.join('\n') !== this.pads.join('\n')) this.pads = names
  }

  private get deck() {
    return this.page.deck()
  }
  notify(n: NoticeFacts, after = false) {
    if (after || !this.deck) this.page.notify(n)
    else this.deck.notify(n)
  }

  // ── Ce qui se dit sans qu'on le demande ───────────────────────────────────
  /** La liaison coupée, puis revenue. */
  private watchLink(cut: boolean) {
    if (cut && !this.wasCut) this.cutAt = Date.now()
    if (!cut && this.wasCut && this.s.phase === 'live') this.notify({ text: s('connectionLost.youreBackAfterAS', { n: Math.max(1, Math.round((Date.now() - this.cutAt) / 1000)) }), icon: 'ok' })
    this.wasCut = cut
  }
  /** La question au centre : la liaison coupée, ou « Vous êtes toujours là ? » (docs/sessions-inactives.md). */
  get card(): CardFacts | null {
    const { reconnecting, idle, guest } = this.s
    if (this.s.phase !== 'live') return null
    const leave = { label: s(guest ? 'leave.leave' : 'common.disconnect'), run: () => void this.s.quit() }
    // « Réessayer » : une connexion neuve, sans attendre l'essai suivant. Un invité et un ami reviennent par leur code.
    const again = { label: s('connectionLost.tryAgain'), run: () => this.s.reconnect(), primary: true }
    if (reconnecting) return { kind: 'cut', title: s('connectionLost.theConnectionDropped'), text: s('connectionLost.yourComputerKeepsRunningThe'), state: reconnecting, buttons: this.s.hosting ? [leave, again] : [leave] }
    if (!idle.notice) return null
    const { left } = idle.notice
    return {
      kind: 'away',
      title: s('stillThere.areYouStillThere'),
      text: idle.text,
      left: left === null ? undefined : { seconds: left, of: IDLE_WARNING },
      recording: left === null ? this.recordingTime : undefined,
      buttons: [leave, { label: s('stillThere.stay'), run: () => idle.stay(), primary: true }],
    }
  }

  /** Quelqu'un demande à rejoindre ou à emprunter : l'avis suffit pour répondre ; le panneau ouvert le montre déjà. */
  private readonly asked = $derived.by(() => {
    const host = this.s.hosting
    if (!host || this.s.phase !== 'live') return []
    return [
      ...shareRequests(host.share).map((q) => ({ tab: 'share' as ShareTab, id: q.id, title: s('share.wantsToJoin', { n: q.name }), detail: this.from(q) })),
      ...(host.accepted ? [] : askingRequests(host.lend)).map((q) => ({ tab: 'lend' as ShareTab, id: q.id, title: t('lend.requests.asks', { name: q.name }), detail: [this.from(q), t('lend.requests.sessionCloses')].filter(Boolean).join(' · ') })),
    ]
  })
  /** Le créneau d'un ami qui commence, et son heure. */
  private readonly starting = $derived.by(() => {
    const lend = this.s.hosting?.lend
    const name = this.s.phase === 'live' ? slotStarting(lend) : null
    return name === null ? null : { name, key: `${name} ${lend?.notice?.at}` }
  })
  private tell(asked: { tab: ShareTab; id: string; title: string; detail: string }[], slot: { name: string; key: string } | null) {
    const ids = new Set(asked.map((q) => `${q.tab}:${q.id}`))
    for (const id of this.known) if (!ids.has(id)) this.known.delete(id)
    for (const q of asked) {
      const id = `${q.tab}:${q.id}`
      if (this.known.has(id)) continue
      this.known.add(id)
      const seen = this.deck?.current() === 'share' && this.tab === q.tab
      if (!seen) this.tab = q.tab
      if (!seen)
        this.notify(
          {
            title: q.title,
            text: q.detail,
            icon: q.tab === 'share' ? 'partage' : 'cle',
            ms: 14000,
            buttons: [
              { label: s('common.decline'), run: () => this.answer(q.tab, q.id, false) },
              { label: s('common.accept'), run: () => this.answer(q.tab, q.id, true), primary: true },
            ],
          },
          true,
        )
    }
    if (slot && slot.key !== this.slot) this.notify({ text: t('lend.requests.slot', { name: slot.name }), icon: 'cle', ms: 15000 }, true)
    this.slot = slot?.key ?? ''
  }

  /** PyroWave commence sans câble connu, ou par le relais. */
  pyroWarning(kind: 'network' | 'relay') {
    const name = kind === 'relay' ? 'Relay' : 'Network'
    this.notify({ title: t(`session.pyrowave.title${name}`), text: t(`session.pyrowave.text${name}`), icon: 'image', tone: 'averti', ms: 9000, buttons: [{ label: t('session.pyrowave.switch', { format: this.s.autoFormat() }), run: () => this.s.leavePyroWave() }] }, true)
  }
  private fail = (e: unknown) => this.notify({ text: errorText(e), icon: 'aide', tone: 'averti' })

  // ── Les faits ─────────────────────────────────────────────────────────────
  private get codec() {
    return this.s.guest?.image?.codec ?? this.s.plan?.codec ?? ''
  }
  private get codecName() {
    return formatLabel(this.codec, false)
  }
  /** La cadence du moment ; celle demandée tant qu'aucune seconde n'est mesurée. */
  private get fps() {
    return this.s.metrics.fps || this.s.mode?.refresh || 60
  }
  private get received() {
    const { canvasSize: c, mode, plan } = this.s
    const [w, h] = [c.width || mode?.width, c.height || mode?.height]
    if (!w || !h || !plan) return []
    const target = this.s.controls.target()
    return [size(w, h), s('common.fps', { n: this.fps }), this.codecName, plan.yuv444 && this.s.guest?.image?.follows_host !== false ? '4:4:4' : '', target ? s('common.mbitS', { n: target.mbps }) : ''].filter(Boolean)
  }
  private get recordingTime() {
    const { recording: rec, borrowing } = this.s
    return rec.state?.active && !borrowing ? rec.time : undefined
  }
  private from(g: { app: string; via?: string }) {
    return [APPS.includes(g.app) ? t(`share.apps.${g.app}`) : '', g.via === 'relay' ? t('share.away') : ''].filter(Boolean).join(' · ')
  }
  private roleName(role: Parameters<typeof rights>[0]) {
    const x = rights(role)
    return s(`role.${x.pads ? (x.kbm ? 'playerKeyboardAndMouse' : 'player') : x.kbm ? 'keyboardAndMouse' : 'spectator'}`)
  }
  private count = (n: number) => (n === 1 ? s('count.n1Guest') : s('count.guests', { n }))

  /** Les témoins, barre fermée ; et les signes du bouton flottant. */
  get signs(): Sign[] {
    const out: Sign[] = []
    if (this.recordingTime !== undefined) out.push({ icon: 'rond', tone: 'rec', label: s('recording.recording'), time: this.recordingTime })
    if (this.s.mic.shown && this.s.mic.status === 'on') out.push({ icon: 'micro', label: s('micro.microphoneSentToTheComputer') })
    return out
  }
  /** Les chiffres gardés à l'écran : le débit reçu n'est pas mesuré dans un navigateur. */
  get figures(): string[] | undefined {
    if (!this.pinned || this.s.phase !== 'live') return undefined
    const l = this.s.metrics.latency
    return [l === null ? '–' : ms(l), s('common.fps', { n: this.fps })]
  }

  get facts(): SessionFacts {
    const { guest, borrowing, hosting: host, prefs, controls, mic, metrics } = this.s
    const plays = this.s.canKbm || this.s.canPlay
    const guests = host?.guestCount ?? 0
    const asking = (host?.requestCount ?? 0) + (host?.accepted ? 0 : askingRequests(host?.lend).length)
    const muted = controls.muted || !prefs.audio
    const micro: BarFacts['mic'] = mic.shown ? { on: mic.lit, help: s('micro.sendsThisDevicesMicrophoneTo'), why: mic.refusal ? mic.reason : undefined } : undefined
    const friend = borrowing ? borrowing.host || this.s.hostname : undefined
    const time = this.recordingTime
    const bar: BarFacts = {
      name: this.s.hostname,
      title: guest ? s('guest.guestOn', { n: this.s.hostname }) : borrowing ? s('borrower.lentBy', { n: friend! }) : this.s.hostname,
      under: guest ? this.roleName(guest.role) : borrowing ? borrowing.timeText : s(this.s.relayed ? 'common.viaTheRelay' : 'common.directConnection'),
      tint: 'spectre',
      role: guest ? 'guest' : borrowing ? 'friend' : 'host',
      fixed: true,
      link: this.s.reconnecting ? 'cut' : 'ok',
      latency: metrics.latency !== null ? ms(metrics.latency) : s('common.fps', { n: this.fps }),
      picture: guest ? guest.receivedText : borrowing ? this.codecName : `${s(`profile.${this.changed ? 'custom' : PROFILE[prefs.profile]}`)} · ${this.codecName}`,
      sound: s(muted ? 'common.soundOff' : 'channels.stereo'),
      muted,
      controls: !plays ? undefined : !this.s.canKbm ? s('common.controller') : isTouch ? s(this.page.touch() === 'trackpad' ? 'touch.touchpad' : 'touch.directTouch') : s({ auto: 'mouse.auto', bureau: 'mouse.desktopMouse', jeu: 'mouse.gameMouse' }[controls.mouseMode]),
      share: host ? { state: asking ? (asking === 1 ? s('count.n1Request') : tn('share.requestCount', asking)) : guests ? this.count(guests) : host.share && !host.share.watch ? spaced(host.share.code) : s('sharePages.withACode'), alert: asking > 0 } : undefined,
      recording: time !== undefined ? { time, locked: guest ? s('recording.isRecordingTheSession', { n: this.s.hostname }) : undefined } : undefined,
      mic: micro,
      keyboard: isTouch && this.s.canKbm ? { on: this.page.keyboardOpen() } : undefined,
      leave: s(guest ? 'leave.leave' : 'common.disconnect'),
      asks: !!borrowing || (!!host && (time !== undefined || guests > 0)),
    }
    return {
      bar,
      menu: isTouch ? 'bar' : sessionMenu(this.s.hostname),
      picture: host ? this.picture() : undefined,
      guestPicture: guest ? { quality: { options: QUALITIES.map((value) => ({ value, label: s(`guestQuality.${{ auto: 'auto', host: 'sameAsHost', '2160p60': 'n4k60Hz', '1080p60': 'n1080p60Hz', '720p30': 'n720p30Hz' }[value]}`) })), value: guest.quality, help: s('qualite.theHostAlwaysComesFirst') }, received: this.received, restarting: guest.switching } : undefined,
      friendPicture: borrowing ? { received: this.received, restarting: false } : undefined,
      sound: this.sound(muted, micro),
      controls: plays ? this.controls() : undefined,
      stats: this.stats(),
      share: host ? this.sharing() : undefined,
      leave: { recording: host ? time : undefined, guests, friend },
    }
  }

  private get changed() {
    const p = this.s.prefs
    return +(p.codec !== 'auto') + +(p.bitrate !== null) + +(p.transport !== 'auto')
  }
  private picture(): PictureFacts {
    const { prefs, plan, codecList } = this.s
    const pyro = this.codec === 'pyrowave'
    const station = this.s.stationInfo
    const known = !!station?.pyrowave
    const no = known ? whyUnavailable(station) : null
    const why = no === 'station' ? t('web.settings.pyrowaveStation', { name: this.s.hostname }) : no ? t('web.settings.pyrowaveBrowser') : undefined
    const reads = (c: string) => codecList.some((x) => x.codec === c)
    const chosen = prefs.codec === 'pyrowave' && !pyro ? 'auto' : prefs.codec
    const shaky = pyro && prefs.codec === 'pyrowave'
    return {
      profile: PROFILE[prefs.profile],
      profiles: PROFILES.map((p) => PROFILE[p]),
      changed: this.changed,
      received: this.received,
      restarting: this.s.relaunching,
      bitrate: { auto: prefs.bitrate === null, mbps: plan?.mbps ?? MIN_MBPS, max: pyro ? MAX_MBPS_PYROWAVE : MAX_MBPS },
      format: {
        options: [
          { value: 'auto', label: s('format.auto') },
          { value: 'hevc', label: 'HEVC', why: reads('hevc') ? undefined : t('cristal.web.cannotRead') },
          { value: 'h264', label: 'H.264', why: reads('h264') ? undefined : t('cristal.web.cannotRead') },
          ...(known ? [{ value: 'pyrowave', label: 'PyroWave', why }] : []),
        ],
        value: chosen,
        help: shaky ? t(this.s.relayed ? 'web.settings.pyrowaveWarnRelay' : 'web.settings.pyrowaveWarnNetwork') : chosen === 'auto' ? w('steamChoices.autoUsesHevcWhenThe') : r(`formats.${prefs.codec}`),
        warn: shaky,
      },
    }
  }

  private sound(muted: boolean, mic: BarFacts['mic']): SoundFacts {
    return { mute: { on: muted, help: s('muted.soundKeepsPlayingOnThe') }, mic }
  }

  private controls(): ControlsFacts {
    const { controls, hosting: host, prefs, canKbm, stationMac } = this.s
    const mouse: MouseMode[] = host ? ['auto', 'bureau', 'jeu'] : ['bureau', 'jeu']
    return {
      keys: canKbm ? (stationMac ? MAC_KEYS : PC_KEYS).map((k, i) => ({ id: String(i), name: s(`keys.${k.name}`), does: s(`keys.${k.does}`) })) : [],
      mouse: canKbm && !isTouch ? { options: mouse.map((value) => ({ value, label: s(`mouseChoice.${MOUSE[value]}`) })), value: controls.mouseMode } : undefined,
      touch: canKbm && isTouch ? { options: [{ value: 'trackpad', label: s('touch.touchpad') }, { value: 'direct', label: s('touch.directTouch') }], value: this.page.touch(), help: t(this.page.touch() === 'trackpad' ? 'session.touch.guideTrackpad' : 'session.touch.guideDirect') } : undefined,
      autoKeyboard: canKbm && isTouch ? { on: prefs.autoKeyboard, help: t('web.settings.autoKeyboardHelp') } : undefined,
      controlIsCommand: host && stationMac && !isAppleDevice ? { on: prefs.controlAsCommand, help: s('ctrlCmd.copyPasteAndTheMacs') } : undefined,
      menu: isTouch ? undefined : sessionMenu(this.s.hostname),
      clipboard: host ? { on: prefs.clipboard, help: prefs.clipboard !== this.clipboard ? r('prochaine') : undefined } : undefined,
      padsNote: this.s.padsUnavailable && this.pads.length ? s('controllers.controllersUnavailableOnThisComputer') : undefined,
      pads: this.s.canPlay ? this.pads.map((name, n) => ({ id: String(n), name: name || s('common.controller'), detail: s('common.player', { n: n + 1 }) })) : [],
    }
  }

  private stats(): StatsFacts {
    const { metrics: m, plan, relayed } = this.s
    const list = m.seconds
    const last = list.at(-1)
    const frame = 1000 / Math.max(30, this.fps)
    const target = this.s.controls.target()
    const rows: [string, string][] = []
    if (target) rows.push([s('statistics.targetBitrate'), target.hidden ? t('session.stats.targetHidden', { mbps: target.mbps }) : s(this.s.prefs.bitrate !== null ? 'statistics.mbitSSetByHand' : 'statistics.mbitSFixed', { n: target.mbps })])
    rows.push([s('statistics.connection'), [s(relayed ? 'common.viaTheRelay' : 'common.direct'), plan ? (plan.protocol === 'kymux' ? 'WebTransport' : 'WebSocket') : ''].filter(Boolean).join(' · ')])
    const by = this.codec === 'pyrowave' ? 'graphics' : this.s.codecList.find((c) => c.codec === this.codec)?.hardware ? 'hardware' : 'software'
    rows.push([s('group.picture'), [...this.received.slice(0, target ? -1 : undefined), t(`session.stats.${by}`)].join(' · ')])
    const low = plan?.pyrowave?.lowered
    if (low) rows.push([s('common.resolution'), t('session.pyrowave.lowered', { width: low.width, height: low.height, mbps: low.mbps })])
    if (m.pyro?.decodeMs != null) rows.push([t('session.pyrowave.decode'), ms(m.pyro.decodeMs)])
    rows.push([s('statistics.lostFrames'), m.pyro?.lostPercent != null ? `${number(m.pyro.lostPercent)} %` : String(list.reduce((a, x) => a + x.skipped, 0))])
    if (last?.measuredPct != null) rows.push([s('statistics.measurements'), t('session.stats.measured', { pct: last.measuredPct })])
    const values = list.map((x) => x.latency)
    return {
      latency: m.latency,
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
      ).map(([place, k, help], n) => ({ place, name: s(`step.${k}`), ms: last?.chain[n] ?? null, help: s(`stepHelp.${help}`) })),
      curves: [{ name: s('statistics.latency'), values: [...Array.from({ length: Math.max(0, POINTS - values.length) }, () => null), ...values.slice(-POINTS)], guide: frame, guideName: s('statistics.n1Frame'), crosses: true, text: ms }],
      rows,
      pinned: this.pinned,
      relayed: this.s.guest && relayed ? s('path.aGuestAlwaysGoesThrough') : undefined,
    }
  }

  /** Le lien du relais : en préparation 10 s au plus, puis dit injoignable. */
  private relay(code: string, state: string | null | undefined) {
    if (state !== 'connecting') {
      this.waits.delete(code)
      return state === 'unreachable' ? 'unreachable' : null
    }
    if (!this.waits.has(code)) this.waits.set(code, Date.now())
    return this.now - this.waits.get(code)! < RELAY_WAIT_MS ? 'waiting' : 'unreachable'
  }
  private drawn = { link: '', qr: undefined as ShareFacts['qr'] }
  private qr(link: string | undefined): ShareFacts['qr'] {
    if (!link) return undefined
    if (this.drawn.link === link) return this.drawn.qr
    const q = qrcode(0, 'M')
    q.addData(link)
    q.make()
    const n = q.getModuleCount()
    let d = ''
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (q.isDark(y, x)) d += `M${x} ${y}h1v1h-1z`
    this.drawn = { link, qr: { n, d } }
    return this.drawn.qr
  }

  private sharing(): ShareFacts {
    const host = this.s.hosting!
    const { tab } = this
    const lend = host.lend ?? this.lendView
    const share = host.share?.watch ? null : host.share
    const rec = this.s.recording.state
    const code = tab === 'lend' ? lend?.code : share
    const relay = code ? this.relay(code.code, code.relay?.state) : null
    const link = code?.link
    const now = this.now / 1000
    return {
      tab,
      refused:
        tab === 'share'
          ? host.shareHint || undefined
          : tab === 'lend'
            ? host.lendSupport === 'off'
              ? t('lend.off')
              : host.lendSupport === 'none'
                ? t('cristal.web.newerStation')
                : undefined
            : !rec
              ? t('cristal.web.newerStation')
              : !rec.allowed && !rec.active
                ? t('recording.disabled')
                : this.codec === 'pyrowave' && !rec.active
                  ? s('recording.pyrowaveAndAv1CantBe')
                  : undefined,
      error: this.error ?? undefined,
      busy: this.busy || this.s.recording.busy,
      waiting: relay === 'waiting',
      note: relay === 'waiting' ? t('share.relayPreparing') : relay === 'unreachable' ? t('share.relayUnreachable') : undefined,
      copied: this.copied ?? undefined,
      code: code ? spaced(code.code) : undefined,
      link: code?.web,
      qr: this.qr(link),
      requests:
        tab === 'lend'
          ? (host.accepted ? [] : askingRequests(lend)).map((q) => ({ id: q.id, title: t('lend.requests.asks', { name: q.name }), detail: [this.from(q), t('lend.requests.sessionCloses')].filter(Boolean).join(' · ') }))
          : shareRequests(host.share).map((q) => ({ id: q.id, title: s('share.wantsToJoin', { n: q.name }), detail: this.from(q), locked: this.full(host.share) })),
      guests: joinedGuests(host.share).map((g) => {
        const x = rights(g.role)
        const image = g.image?.follows_host === false && g.image.height ? `${g.image.height}p${g.image.fps ? ` · ${g.image.fps} Hz` : ''}` : ''
        return { id: g.id, name: g.name, role: this.roleName(g.role), detail: [this.from(g), image, t('share.since', { duration: sinceText(now - g.since) })].filter(Boolean).join(' · '), pads: x.pads, keyboard: x.kbm }
      }),
      full: this.full(host.share),
      speak: share?.guests_speak,
      duration: this.duration ?? Math.max(0, LEND_DURATIONS.indexOf(proposedDuration(lend))),
      steam: this.steam,
      recording: this.recordingTime,
    }
  }
  private full = (v: ShareView | null) => (v && joinedGuests(v).length >= v.max_guests ? t('share.limit') : undefined)

  // ── Les demandes ──────────────────────────────────────────────────────────
  /** Une action du partage ou du prêt : Admin répond avec l'état à jour. */
  private async act<T>(call: () => Promise<T>, done: (v: T) => void) {
    if (this.busy) return
    this.busy = true
    this.error = null
    try {
      done(await call())
    } catch (e) {
      this.error = errorText(e)
      if (this.deck?.current() !== 'share') this.fail(e)
    } finally {
      this.busy = false
    }
  }
  private setShare = (v: ShareView | { open: false } | null) => (this.s.hosting!.share = v && v.open ? (v as ShareView) : null)
  private setLend = (v: LendView) => {
    this.lendView = v
    this.s.hosting!.lend = v
  }
  private answer(tab: ShareTab, id: string, yes: boolean) {
    const host = this.s.hosting!
    if (tab !== 'lend') return void this.act(() => (yes ? backend.hostShare.accept(id) : backend.hostShare.refuse(id)), this.setShare)
    const name = askingRequests(host.lend).find((q) => q.id === id)?.name ?? ''
    void this.act(
      () => host.ops.answer(id, yes, this.steamChoice),
      (v) => {
        this.setLend(v)
        if (yes) host.acceptedBy(name)
      },
    )
  }
  private get steamChoice(): LendSteam {
    return this.steam === 0 ? 'friend' : 'host'
  }
  private async copy() {
    const link = this.sharing().link
    if (!link) return
    this.copied = (await copyText(link)) ? 'ok' : 'fail'
    if (this.copied === 'ok') setTimeout(() => this.copied === 'ok' && (this.copied = null), 3000)
  }

  /** « Tous les raccourcis » : ceux que cette personne peut faire dans ce navigateur. */
  shortcuts = (open: boolean) => {
    if (!open) return void (this.sheet = null)
    const { hosting: host, mic, recording, canKbm } = this.s
    const K: [string, string, boolean][] = [
      ['/', 'allShortcuts', true],
      ['B', 'openOrCloseTheBar', !isTouch],
      ['D', 'disconnect', true],
      ['F', 'fullScreen', !isTouch],
      ['M', 'gameOrDesktopMouse', canKbm && !isTouch],
      ['R', 'recordOrStop', !!host && !!recording.state],
      ['S', 'statistics', true],
      ['V', 'microphoneOnOrOff', mic.shown],
    ]
    this.sheet = {
      left: [{ title: s('shortcuts.keyboard'), text: isTouch ? undefined : s('shortcuts.theseKeysStayWithThe'), items: K.filter((k) => k[2]).map(([k, label]) => ({ keys: s('shortcuts.ctrlAltShift') + k, label: s(`shortcuts.${label}`) })) }],
      right: [...(this.pads.length ? [{ title: s('shortcuts.controller'), items: [{ keys: '', pads: ['L1', 'R1', 'Start', 'Select'], label: s('shortcuts.openOrCloseTheBar') }, { keys: s('shortcuts.dPadAB'), label: s('shortcuts.inTheBarOrMenu') }] }] : []), ...(hasKeyboardLock && canKbm ? [{ title: s('common.fullScreen'), text: s('shortcuts.inFullScreenTheWhole'), items: [{ keys: s('shortcuts.altTabCtrlEsc'), label: s('shortcuts.goToTheComputer') }, { keys: s('shortcuts.ctrlAltDel'), label: s('shortcuts.staysOnThisPcFor') }] }] : [])],
    }
  }

  ask: Asks = (a) => {
    const x = this.s
    const { prefs, controls } = x
    switch (a.do) {
      case 'profile':
        return x.changeProfile(kept(a.value))
      case 'back-to-profile':
        return x.changeProfile(prefs.profile)
      case 'bitrate-auto':
        return x.setBitrate(null)
      case 'bitrate':
        return x.setBitrate(Math.max(MIN_MBPS, a.value))
      case 'format':
        if (prefs.codec === a.value) return
        // PyroWave demande bien plus de débit : un débit réglé à la main ne passe pas de l'un à l'autre.
        if (prefs.bitrate !== null && (prefs.codec === 'pyrowave' || a.value === 'pyrowave')) prefs.bitrate = null
        prefs.codec = a.value as Codec
        return x.relaunch()
      case 'all-settings':
        this.deck?.closeBar()
        return this.page.settings()
      case 'quality':
        return void x.guest?.pickQuality(a.value as ShareQuality)
      case 'mute':
        // Le son n'a pas été demandé au départ : il faut relancer l'image pour l'avoir.
        if (!prefs.audio) {
          prefs.audio = true
          return x.relaunch()
        }
        if (controls.muted !== a.on) controls.toggleMute()
        return
      case 'mic':
        return x.mic.toggle(true)
      case 'key': {
        const k = (x.stationMac ? MAC_KEYS : PC_KEYS)[Number(a.value)]
        x.pressKey(k)
        return this.notify({ text: s('common.sent', { n: s(`keys.${k.name}`) }), icon: 'clavier', ms: 1800 })
      }
      case 'mouse':
        return controls.setMouseMode(a.value as MouseMode)
      case 'touch':
        return this.page.setTouch(a.value as TouchMode)
      case 'keyboard':
        this.deck?.closeBar()
        return this.page.keyboard(a.on)
      case 'auto-keyboard':
        return void (prefs.autoKeyboard = a.on)
      case 'command':
        return void (prefs.controlAsCommand = a.on)
      case 'clipboard':
        return void (prefs.clipboard = a.on)
      case 'menu':
        return setSessionMenu(x.hostname, a.value)
      case 'pin':
        return void (this.pinned = a.on)
      case 'tab':
        this.tab = a.value
        this.error = this.copied = null
        // La durée proposée d'un code vient d'Admin ; le signe de vie ne la dit pas quand rien n'est prêté.
        if (a.value === 'lend' && x.hosting?.lendSupport === 'ok') void x.hosting.ops.view().then((v) => (this.lendView = v), () => {})
        return
      case 'code':
        return void this.act(() => (x.hosting!.share && !x.hosting!.share.watch ? backend.hostShare.code() : backend.hostShare.open()), this.setShare)
      case 'copy':
        return void this.copy()
      case 'answer':
        return this.answer(this.tab, a.id, a.yes)
      case 'right': {
        const g = joinedGuests(x.hosting!.share).find((q) => q.id === a.id)
        if (!g) return
        const now = rights(g.role)
        const role = a.right === 'pads' ? roleOf(!now.pads, now.kbm) : roleOf(now.pads, !now.kbm)
        return void this.act(() => backend.hostShare.role(a.id, role), this.setShare)
      }
      case 'remove':
        return void this.act(() => backend.hostShare.remove(a.id), this.setShare)
      case 'stop-sharing':
        return void this.act(
          () => backend.hostShare.stop(),
          () => {
            this.setShare(null)
            this.notify({ text: s('share.sharingStopped'), icon: 'partage' })
          },
        )
      case 'duration':
        return void (this.duration = a.value)
      case 'steam':
        return void (this.steam = a.value)
      case 'lend-code':
        return void this.act(() => x.hosting!.ops.code(LEND_DURATIONS[this.sharing().duration], this.steamChoice), this.setLend)
      case 'cancel-lend':
        return void this.act(() => x.hosting!.ops.cancelCode(), this.setLend)
      case 'record':
        return void x.recording.toggle(true)
      case 'fullscreen':
        return this.page.fullscreen()
      case 'give-back':
        return x.borrowing?.giveBack()
      case 'leave':
        return void x.quit()
    }
  }
}
