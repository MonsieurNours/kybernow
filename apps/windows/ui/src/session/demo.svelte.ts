// La session de démonstration des maquettes (docs/refonte-0.90/cristal/session.js) : mêmes règles, mêmes
// mesures tirées au sort, pour que le banc compare les vrais composants. Développement seulement.

import { type Tint } from '$cristal'
import { tx } from '$cristal/texts'
import type { Asks, BarFacts, CardFacts, Device, NoticeFacts, Option, Panel, Role, SessionFacts, ShareTab, ShortcutFacts, SubPage } from '$cristal/session'
import qrSource from '../../../../../docs/refonte-0.90/cristal/installer.js?raw'

type Ordi = { id: string; nom: string; teinte: 'spectre' | 'glacier'; enLigne: boolean }
export type Data = { appareils: { id: Device['icon']; name: string }[]; ordinateurs: Ordi[]; gens: { owner: string; friend: string; guests: string[] }; codes: { partage: string }; console: { name: string } }

const s = (k: string, p?: Record<string, string | number>) => tx('session', k, p)
const r = (k: string, p?: Record<string, string | number>) => tx('settings', k, p)
const qr = { n: 29, d: /const QR=\{n:29,d:'([^']+)'/.exec(qrSource)![1] }
const nb = (v: number, fr: boolean, d = 1) => (fr ? v.toFixed(d).replace('.', ',') : v.toFixed(d))
const size = (w: number, h: number) => `${w} × ${h}`
const nbsp = (x: string) => x.replace(/ /g, ' ')
const clock = (n: number) => `${String((n / 60) | 0).padStart(2, '0')}:${String(n % 60).padStart(2, '0')}`

const PROFILES = ['game', 'desktop', 'max', 'auto'] as const
const NAMES = { hevc: 'HEVC', h264: 'H.264', av1: 'AV1', pyrowave: 'PyroWave' } as const
type Codec = keyof typeof NAMES
const SIZES = [
  [3840, 2160],
  [2560, 1440],
  [1920, 1080],
  [1280, 720],
]
const PC_KEYS = ['ctrlAltDel:lockSwitchUser', 'alone:startMenu', 'altTab:switchApps', 'printScreen:screenshot', 'd:desktop', 'l:lock', 'altF4:closeTheWindow', 'esc:cancel', 'ctrlShiftEsc:taskManager', 'f11:fullScreen']
const MAC_KEYS = ['m1:switchApp', 'space:spotlight', 'q:lock', 'n5:screenshot', 'esc2:forceQuit', 'esc:cancel']

export type Hooks = { open: (p?: Panel) => void; close: () => void; panel: (p: Panel, sub?: SubPage | null) => void; notify: (n: NoticeFacts) => void; end: () => void }

export class Demo {
  hooks!: Hooks
  readonly fr: boolean
  readonly data: Data
  readonly work: boolean
  readonly narrow: boolean
  /** Au toucher (client web) : le tiroir, le clavier, la manette à l'écran. */
  readonly touch: null | [number, number, number]
  readonly game: null | { model: string; account: string }
  still: boolean
  width = 1280
  height = 800

  role = $state<Role>('host')
  right = $state<'spectator' | 'player'>('spectator')
  link = $state<BarFacts['link']>('ok')
  relay = $state(false)
  away = $state(false)
  direct = $state(true)
  directOk = true
  profile = $state(0)
  size = $state(0)
  custom = $state(2)
  shown = $state(0)
  pace = $state(0)
  format = $state<Codec | null>(null)
  colours = $state<number | null>(null)
  rate = $state(0)
  adaptive = $state(true)
  quality = $state('auto')
  channels = $state(0)
  muted = $state(false)
  keep = $state(false)
  mic = $state(false)
  cam = $state(false)
  source = $state('0')
  mouse = $state('auto')
  pen = $state('p')
  immersive = $state('fullscreen')
  menu = $state<'bar' | 'button'>('bar')
  clipboard = $state(true)
  tab = $state<ShareTab>('share')
  code = $state('')
  asking = $state(false)
  guests = $state<{ n: string; m: boolean; c: boolean }[]>([])
  speak = $state(false)
  duration = $state(1)
  steam = $state(0)
  lent = $state('')
  rec = $state(-1)
  screen = $state(1)
  opened = $state<string[]>([])
  waking = $state('')
  light = $state(false)
  pinned = $state(false)
  restarting = $state(false)
  dim = $state(false)
  upscale = $state(true)
  sharp = $state(40)
  cut = $state(false)
  extra = $state<{ id: string; ok: boolean } | null>(null)
  side = $state<'left' | 'right'>('right')
  what = $state<'all' | 'window'>('all')
  win = $state(0)
  sending = $state<string | null>(null)
  sent = $state<{ id: string; win: number } | null>(null)
  seen = $state('auto')
  pad = $state(false)
  pads = $state(true)
  mac = $state(false)
  command = $state(true)
  park = $state<[string, boolean][] | null>(null)
  refusedMic = $state<string | null>(null)
  refusedCam = $state<string | null>(null)
  capture = $state(false)
  card = $state.raw<CardFacts | null>(null)
  shortcuts = $state.raw<ShortcutFacts | null>(null)
  wall = $state(false)
  pageSize = $state(0)
  pagePace = $state(0)
  pageFormat = $state(0)
  rumble = $state(100)
  triggers = $state(100)

  private seed = 7
  private chain = $state.raw({ capture: 0, encoding: 0, sending: 0, network: 0, decoding: 0, display: 0 })
  private lat = $state.raw<number[]>([])
  private rates = $state.raw<number[]>([])
  private timers: number[] = []

  touchMode = $state('trackpad')
  autoKeyboard = $state(true)
  screenPad = $state('full')
  haptics = $state(true)
  keyboard = $state(false)

  constructor(fr: boolean, data: Data, o: { touch?: [number, number, number] | null; work?: boolean; narrow?: boolean; game?: boolean; still?: boolean }) {
    this.fr = fr
    this.data = data
    this.work = !!o.work
    this.narrow = !!o.narrow
    this.touch = o.touch ?? null
    this.still = !!o.still
    this.game = o.game ? { model: 'PS5', account: 'Camille_K' } : null
    if (this.game) this.role = 'console'
    if (this.work) this.profile = 1
    if (this.narrow) {
      this.size = 3
      this.width = 853
      this.height = 533
    }
    this.chain = this.draw()
    this.series()
    if (!this.still)
      setInterval(() => {
        if (this.rec >= 0) this.rec++
        if (this.link === 'cut') return
        this.chain = this.draw()
        this.lat = [...this.lat.slice(1), this.total]
        this.rates = [...this.rates.slice(1), this.mbps * (0.82 + this.random() * 0.15)]
      }, 1000)
  }

  // ── Ce que l'on reçoit ────────────────────────────────────────────────────
  get name() {
    if (this.game) return this.data.console.name.replace('-', ' ') // la maquette anglaise l'écrit sans trait d'union
    return this.work ? this.data.ordinateurs.find((o) => o.id === 'montage')!.nom : this.data.ordinateurs[0].nom
  }
  get tint(): Tint | 'rubis' {
    return this.game ? 'rubis' : this.work ? 'glacier' : 'spectre'
  }
  /** Cet écran. */
  private get own(): [number, number] {
    return this.touch ? [this.touch[0], this.touch[1]] : [2560, 1440]
  }
  private get mode(): [number, number, number] {
    if (this.light) return [1920, 1080, 60]
    let [w, h] = this.touch ?? [2560, 1440]
    if (this.size === 2) [w, h] = SIZES[this.custom]
    if (this.size === 3) [w, h] = [this.width * 2, this.height * 2]
    return [w, h, this.pace === 1 ? 60 : this.pace === 2 ? 30 : 120]
  }
  private load(m = this.mode) {
    return Math.max(0.4, Math.min(3, ((m[0] * m[1] * m[2]) / (3840 * 2160 * 60)) ** 0.75))
  }
  private get base() {
    const p = this.profile
    const e = this.load()
    const held = this.relay ? 90 : 480
    return { format: 'hevc' as Codec, colours: p === 1 ? 1 : 2, mbps: p === 3 ? Math.max(10, Math.round(Math.min(held * 0.5 * 0.7, 300 * this.load(this.touch ?? [2560, 1440, 120])) / 5) * 5) : Math.round([60, 90, 300][p] * e) }
  }
  get codec(): Codec {
    return this.format ?? this.base.format
  }
  private get pyro() {
    return this.codec === 'pyrowave'
  }
  private get tone() {
    const c = this.role === 'guest' ? 0 : (this.colours ?? this.base.colours)
    return ({ h264: [0, 1, 1], av1: [0, 1, 0] } as Record<string, number[]>)[this.codec]?.[c] ? 0 : c
  }
  private get auto() {
    const e = this.load()
    if (this.pyro === (this.base.format === 'pyrowave')) return this.base.mbps
    return this.pyro ? Math.round((this.tone === 1 ? 1200 : 800) * e) : Math.round(300 * e)
  }
  private get mbps() {
    return this.game ? 12.4 : this.link === 'weak' ? 24 : this.rate || this.auto
  }
  private get changed() {
    return +!!this.format + +!!this.rate + +(this.colours !== null)
  }
  private get received() {
    const [w, h, z] = this.mode
    return [size(w, h), s('common.fps', { n: z }), NAMES[this.codec], this.tone === 1 ? '4:4:4' : '', this.tone === 2 ? 'HDR' : '', s('common.mbitS', { n: this.mbps })].filter(Boolean)
  }

  // ── Mesures tirées au sort, une par seconde ──────────────────────────────
  private random() {
    return (this.seed = (this.seed * 16807) % 2147483647) / 2147483647
  }
  private draw() {
    const weak = this.link === 'weak'
    const j = () => 0.92 + this.random() * 0.16
    return {
      capture: 0.9 * j(),
      encoding: (this.pyro ? 0.8 : 2.4) * j(),
      sending: 0.5 * j(),
      network: (weak ? 21 : this.relay ? 9.5 : this.away ? 3.6 : this.touch ? 2.6 : 1.2) * j(),
      decoding: (this.pyro ? 0.9 : 1.5) * j(),
      display: 2.3 * j(),
    }
  }
  private get total() {
    return Object.values(this.chain).reduce((a, b) => a + b, 0)
  }
  series() {
    const sum = (c: Record<string, number>) => Object.values(c).reduce((a, b) => a + b, 0)
    const lat = Array.from({ length: 31 }, () => sum(this.draw()))
    this.rates = Array.from({ length: 31 }, (_, i) => (this.link === 'weak' ? (i < 14 ? this.rate || this.auto : i < 17 ? 42 : i < 20 ? 31 : 24) * (0.86 + this.random() * 0.12) : this.mbps * (0.82 + this.random() * 0.15)))
    this.chain = this.draw()
    lat[30] = this.total
    this.lat = lat
  }

  // ── Les faits ─────────────────────────────────────────────────────────────
  private guestCount(n: number) {
    return n === 1 ? s('count.n1Guest') : s('count.guests', { n })
  }
  get facts(): SessionFacts {
    const { role } = this
    const host = role === 'host'
    const guest = role === 'guest'
    const friend = role === 'friend'
    const spectates = guest && this.right === 'spectator'
    const friendName = this.data.gens.friend
    const recording = this.rec >= 0 && !friend ? clock(this.rec) : undefined
    const formatName = this.game ? ['H.265', 'H.264', 'H.265'][this.pageFormat] : ''
    const ms = nb(this.lat[30] ?? 0, this.fr)
    const mic: BarFacts['mic'] = this.game || spectates ? undefined : { on: this.mic, help: s('micro.sendsThisDevicesMicrophoneTo'), why: this.refusedMic ?? undefined }
    const camera: BarFacts['camera'] = this.game || guest ? undefined : { on: this.cam, help: s('camera.offAtTheStartOf'), why: this.refusedCam ?? undefined }
    const f: SessionFacts = {
      menu: this.menu,
      bar: {
        name: this.name,
        title: guest ? s('guest.guestOn', { n: this.name }) : friend ? s('borrower.lentBy', { n: friendName }) : this.name,
        under: guest ? s(`role.${this.right}`) : friend ? s('borrower.left', { duree: this.fr ? '1 h 20' : '1 h 20' }) : this.relay ? s('common.viaTheRelay') : this.game ? `${this.game.model} · ${this.game.account}` : s('common.directConnection'),
        tint: this.tint,
        role,
        link: this.link,
        latency: this.game ? s('common.fps', { n: this.pagePace ? 30 : 59 }) : s('common.ms', { n: ms }),
        picture: this.game
          ? `${this.pageSize || this.pagePace || this.pageFormat ? s('profile.custom') : s('profile.auto')} · ${formatName}`
          : guest
            ? s(`guestQuality.${{ auto: 'auto', host: 'sameAsHost', '2160p60': 'n4k60Hz', '1080p60': 'n1080p60Hz', '720p30': 'n720p30Hz' }[this.quality]}`)
            : friend
              ? NAMES[this.codec]
              : `${s(`profile.${this.changed ? 'custom' : PROFILES[this.profile]}`)} · ${NAMES[this.codec]}`,
        sound: this.muted ? s('common.soundOff') : this.game || !this.channels ? s('channels.stereo') : s(`channels.${['auto', 'stereo', '51', '71', 'onTheComputer'][this.channels]}`),
        muted: this.muted,
        keyboard: this.touch && !spectates && !this.game ? { on: this.keyboard } : undefined,
        pad: this.touch && !spectates ? { on: this.pad } : undefined,
        controls: spectates ? undefined : this.touch && !this.game ? s(this.touchMode === 'trackpad' ? 'touch.touchpad' : 'touch.directTouch') : this.game ? s(this.pad ? 'playstation.dualsense' : 'playstation.keyboardAndMouse') : s({ auto: 'mouse.auto', desktop: 'mouse.desktopMouse', game: 'mouse.gameMouse' }[this.mouse]!),
        share: host ? { state: this.asking ? s('count.n1Request') : this.guests.length ? this.guestCount(this.guests.length) : this.code || s('sharePages.withACode'), alert: this.asking } : undefined,
        recording: recording === undefined ? undefined : { time: recording, locked: guest ? s('recording.isRecordingTheSession', { n: this.name }) : undefined },
        mic,
        camera,
        capture: this.game && !this.pad ? this.capture : undefined,
        rest: !!this.game,
        leave: guest ? s('leave.leave') : s('common.disconnect'),
        asks: friend || (this.rec >= 0 && host) || this.guests.length > 0,
      },
      stats: this.stats(),
      sound: {
        channels: {
          options: (guest ? ['auto', 'stereo'] : ['auto', 'stereo', '51', '71', 'onTheComputer']).map((k, value) => ({ value, label: s(`channels.${k}`) })),
          value: this.channels,
        },
        mute: { on: this.muted, help: s('muted.soundKeepsPlayingOnThe') },
        keep: this.opened.length ? { on: this.keep, help: s('garder.thisSessionStaysAudibleWhen') } : undefined,
        mic,
        camera,
        sources: { options: (this.touch ? [s('camera.frontCamera'), s('camera.backCamera')] : [s('camera.builtInCamera'), 'Logitech C920']).map((label, i) => ({ value: String(i), label })), value: this.source },
      },
    }
    if (friend) f.friendPicture = { hdr: { on: this.tone === 2, help: s('hdr.richerColoursAndBrighterHighlights') }, received: this.received, restarting: this.restarting }
    if (guest)
      f.guestPicture = {
        quality: {
          options: [
            ['auto', 'auto'],
            ['host', 'sameAsHost'],
            ['2160p60', 'n4k60Hz'],
            ['1080p60', 'n1080p60Hz'],
            ['720p30', 'n720p30Hz'],
          ].map(([value, k]) => ({ value, label: s(`guestQuality.${k}`) })),
          value: this.quality,
          help: s('qualite.theHostAlwaysComesFirst'),
        },
        received: this.received,
        restarting: this.restarting,
      }
    if (host) f.picture = this.picture()
    if (this.game) this.console(f, formatName)
    else if (!spectates) f.controls = this.controls()
    if (host) {
      f.computer = this.computer()
      f.share = this.share(recording)
    }
    f.leave = { recording: host ? recording : undefined, guests: this.guests.length, friend: friend ? friendName : undefined }
    return f
  }

  private picture(): SessionFacts['picture'] {
    const c = this.codec
    const why: Record<string, string> = {}
    if (!this.work) why.av1 = r('formats.av1Non', { n: this.name })
    const off = c === 'h264' || c === 'av1' ? r(`couleursNon.${c}`) : ''
    const refused = ({ h264: [0, 1, 1], av1: [0, 1, 0] } as Record<string, number[]>)[c] ?? [0, 0, 0]
    const [w, h] = this.mode
    const same = this.size === 3 || w * h >= this.own[0] * this.own[1] * 0.96
    const shaky = this.pyro ? r(`formats.${this.relay ? 'relais' : 'wifi'}`) : ''
    const help = this.format ? r(`formats.${c}`) : r(`formats.autoT.${this.profile > 1 ? 1 : 0}`)
    const settle = (v: number) => ({ value: v, label: r(`value.def.${v}`) })
    return {
      profile: PROFILES[this.profile],
      changed: this.changed,
      received: this.received,
      restarting: this.restarting,
      bitrate: { auto: !this.rate, mbps: this.rate || this.auto, max: this.pyro ? 2500 : 500 },
      adaptive: { on: this.adaptive, help: this.pyro ? r('debit.pause') : r('setting.adaptatif.help') },
      upscale: {
        on: this.upscale,
        sharpness: this.sharp,
        warn: this.cut,
        help: this.cut ? s('upscaling.turnedItselfOffThisDevice') : same ? s('upscaling.thePictureAlreadyMatchesThis') : this.upscale ? s('upscaling.fromToThisScreens', { n: size(w, h), m: size(...this.own) }) : s('upscaling.sharpensThePictureWhenIt'),
      },
      format: { options: [{ value: 'auto', label: s('format.auto') }, ...Object.entries(NAMES).map(([value, label]) => ({ value, label, why: why[value] }))], value: this.format ?? 'auto', help: shaky ? `${help} ${shaky}` : help, warn: !!shaky },
      colours: { options: [0, 1, 2].map((v) => ({ value: v, label: r(`value.couleurs.${v}`), why: refused[v] ? off : undefined })), value: this.tone, help: r(`couleursT.${this.tone}`) + (off ? ` ${off}` : '') },
      size: { options: (this.touch ? [0, 1, 2] : [0, 3, 1, 2]).map(settle), value: this.size },
      custom: this.size === 2 ? { options: SIZES.map(([a, b], value) => ({ value, label: size(a, b) })), value: this.custom } : undefined,
      pace: { options: [0, 1, 2].map((v) => ({ value: v, label: r(`value.hz.${v}`) })), value: this.pace },
      displays: this.touch ? undefined : { options: [0, 1, 2].map((v) => ({ value: v, label: r(`value.vus.${v}`) })), value: this.shown },
    }
  }

  private controls(): SessionFacts['controls'] {
    const host = this.role === 'host'
    const xbox = this.seen === 'xbox'
    const view = { auto: s('gamepadView.auto'), ds: s('gamepadView.dualsense'), xbox: s('gamepadView.xbox') }
    return {
      keys: (this.mac ? MAC_KEYS : PC_KEYS).map((k) => k.split(':')).map(([id, does]) => ({ id, name: s(`keys.${id}`), does: s(`keys.${does}`) })),
      touch: this.touch ? { options: [{ value: 'trackpad', label: s('touch.touchpad') }, { value: 'direct', label: s('touch.directTouch') }], value: this.touchMode } : undefined,
      autoKeyboard: this.touch ? { on: this.autoKeyboard, help: s('kbAuto.itOpensWhenYouTap') } : undefined,
      screenPad: this.touch ? { options: ['full', 'simple'].map((value) => ({ value, label: s(`onScreenPad.${value}`) })), value: this.screenPad } : undefined,
      haptics: this.touch ? { on: this.haptics } : undefined,
      mouse: this.touch ? undefined : { options: ['auto', 'desktop', 'game'].map((value) => ({ value, label: s(`mouseChoice.${value}`) })), value: this.mouse },
      pen: { options: [{ value: 'p', label: s('statistics.pressure') }, { value: 's', label: s('common.mouse') }], value: this.pen },
      controlIsCommand: this.mac ? { on: this.command, help: s('ctrlCmd.copyPasteAndTheMacs') } : undefined,
      immersive: this.touch ? undefined : { options: [{ value: 'fullscreen', label: s('immersive.inFullScreen') }, { value: 'always', label: s('immersive.always') }, { value: 'never', label: s('immersive.never') }], value: this.immersive },
      menu: this.touch ? undefined : this.menu,
      clipboard: host ? { on: this.clipboard } : undefined,
      padsNote: this.pads ? undefined : s('controllers.controllersUnavailableOnThisComputer'),
      pads: [
        {
          id: '1',
          name: this.fr ? 'DualSense de Camille' : 'Camille’s DualSense',
          detail: `${s('common.player', { n: 1 })} · ${s('gamepadView.seenByGames')}${this.fr ? ' : ' : ': '}${view[this.seen as 'auto']}`,
          seen: {
            options: Object.entries(view).map(([value, label]) => ({ value, label })),
            value: this.seen,
            help: `${s(`gamepadViewHelp.${{ auto: 'theDualsenseForGamesThat', ds: 'gamesShowTheDualsenseButtons', xbox: 'forGamesThatOnlyKnow' }[this.seen]}`)} ${s('gamepadView.theControllerReconnectsForA')}`,
          },
          works: (
            [
              ['gyroscope', !xbox],
              ['touchpad', !xbox],
              ['adaptiveTriggers', !xbox],
              ['hdRumble', !xbox, 'overUsb'],
              ['rumble', true],
            ] as [string, boolean, string?][]
          ).map(([k, ok, note]) => ({ label: s(`gamepadFeatures.${k}`), ok, note: !ok ? s('gamepadFeatures.notAsXbox') : note ? s(`gamepadFeatures.${note}`) : undefined })),
        },
      ],
    }
  }

  private console(f: SessionFacts, format: string) {
    f.consolePicture = {
      received: [size(1920, 1080), s('common.fps', { n: this.pagePace ? 30 : 60 }), format, this.pageFormat !== 1 ? 'HDR' : ''].filter(Boolean),
      upscale: { on: this.upscale, sharpness: this.sharp, help: s('upscaling.fromToThisScreens', { n: size(1920, 1080), m: size(2560, 1440) }) },
      size: { options: ['Auto', '1080p', '720p', '540p'].map((label, value) => ({ value, label })), value: this.pageSize },
      pace: { options: ['60', '30'].map((label, value) => ({ value, label })), value: this.pagePace },
      format: { options: ['Auto', 'H.264', 'H.265'].map((label, value) => ({ value, label })), value: this.pageFormat },
    }
    f.consoleControls = { pad: this.pad, rumble: this.rumble, triggers: this.triggers, capture: this.capture, keys: true }
  }

  private device = (id: string): Device => {
    const d = this.data.appareils.find((x) => x.id === id)!
    return { id, name: d.name, icon: d.id }
  }
  private computer(): SessionFacts['computer'] {
    const park = this.park ?? [['studio', true], ['montage', true], ['attic', false]]
    const full = this.opened.length >= 3
    const devices = this.data.appareils.filter((d) => d.id !== 'laptop').map((d) => this.device(d.id))
    return {
      displays: [1, 2].map((id) => ({ id, name: s('displays.display', { n: id }), size: id === 1 ? size(2560, 1440) : size(1920, 1080) })),
      shown: this.screen,
      offers: [],
      extra: { devices, waiting: this.extra && !this.extra.ok ? this.device(this.extra.id) : undefined, added: this.extra?.ok ? this.device(this.extra.id) : undefined, side: this.side },
      elsewhere: {
        devices,
        waiting: this.sending ? this.device(this.sending) : undefined,
        what: this.what,
        windows: this.windows,
        window: this.win,
        sent: this.sent ? { window: this.windows[this.sent.win].label, device: this.device(this.sent.id).name } : undefined,
      },
      others: park
        .map(([id, on]) => ({ o: this.data.ordinateurs.find((x) => x.id === id)!, on }))
        .filter(({ o }) => o.nom !== this.name)
        .map(({ o, on }) => {
          const here = this.opened.includes(o.id)
          const up = this.waking === o.id
          return {
            id: o.id,
            name: o.nom,
            tint: o.teinte,
            alive: on || up,
            state: here ? s('displays.inSession') : up ? s('displays.wakingTheComputer') : s(on ? 'displays.online' : 'displays.offline'),
            action: up || (full && !here) ? undefined : s(here ? 'displays.show' : on ? 'displays.open' : 'displays.wake'),
          }
        }),
      full,
      settings: true,
    }
  }
  private get windows(): Option<number>[] {
    return (this.fr ? ['Tournage du 14 janvier', 'Budget'] : ['Shoot on 14 January', 'Budget']).map((label, value) => ({ value, label }))
  }

  private share(recording?: string): SessionFacts['share'] {
    const guest = this.data.gens.guests[0]
    const via = s('share.iphoneOrIpadAwayFromHome')
    return {
      tab: this.tab,
      busy: false,
      waiting: false,
      code: (this.tab === 'lend' ? this.lent : this.code) || undefined,
      qr,
      requests: this.tab === 'share' && this.asking ? [{ id: 'n', title: s('share.wantsToJoin', { n: guest }), detail: s('share.iphoneOrIpadAwayFrom') }] : [],
      guests: this.guests.map((g) => ({ id: g.n, name: g.n, role: s(`role.${g.m && g.c ? 'playerKeyboardAndMouse' : g.m ? 'player' : g.c ? 'keyboardAndMouse' : 'spectator'}`), detail: via, pads: g.m, keyboard: g.c })),
      speak: this.speak,
      duration: this.duration,
      steam: this.steam,
      recording,
    }
  }

  private stats(): SessionFacts['stats'] {
    const weak = this.link === 'weak'
    const c = this.chain
    const mb = (v: number) => s('common.mbitS', { n: nb(v, this.fr, 0) })
    const goal = weak
      ? s('statistics.mbitSLoweredNetworkSaturated', { n: 24, m: this.rate || this.auto })
      : this.pyro
        ? s('statistics.mbitSPyrowaveAutoPaused', { n: this.mbps })
        : this.rate
          ? s(this.adaptive ? 'statistics.mbitSSetByHand' : 'statistics.mbitSFixed', { n: this.mbps })
          : s(this.adaptive ? 'statistics.mbitSAuto' : 'statistics.mbitSFixed', { n: this.mbps })
    const rateCurve = { name: s('statistics.bitrate'), values: this.rates, guide: weak ? 24 : this.mbps, guideName: s('statistics.targetBitrate'), text: mb }
    if (this.game)
      return {
        latency: null,
        frame: 1000 / 60,
        steps: [],
        curves: [rateCurve],
        pinned: this.pinned,
        rows: [
          [s('playstation.received'), `${s('common.fps', { n: this.pagePace ? 30 : 59 })} · ${s('common.mbitS', { n: nb(12.4, this.fr) })}`],
          [s('group.picture'), [size(1920, 1080), s('common.fps', { n: 60 }), ['H.265', 'H.264', 'H.265'][this.pageFormat], 'HDR'].join(' · ')],
          [s('playstation.requestedBitrate'), s('common.mbitS', { n: 15 })],
          [s('statistics.connection'), s(this.relay ? 'common.viaTheRelay' : 'common.direct')],
          [s('statistics.lostFrames'), '2'],
          [s('playstation.repairedFrames'), '14'],
        ],
      }
    return {
      latency: this.lat[30],
      frame: 1000 / this.mode[2],
      steps: (
        [
          ['computer', 'capture', 'fromCapturingTheFrameTo'],
          ['computer', 'encoding', 'frameCompressionByTheComputers'],
          ['computer', 'sending', 'packetisingAndSendingOverThe'],
          ['network', 'network', 'fromLeavingTheComputerTo'],
          ['here', 'decoding', 'frameDecompressionByThisDevice'],
          ['here', 'display', 'renderingAndWaitingForThe'],
        ] as const
      ).map(([place, k, help]) => ({ place, name: s(`step.${k}`), ms: c[k], help: s(`stepHelp.${help}`) })),
      curves: [{ name: s('statistics.latency'), values: this.lat, guide: 1000 / this.mode[2], guideName: s('statistics.n1Frame'), crosses: true, text: (v) => s('common.ms', { n: nb(v, this.fr) }) }, rateCurve],
      rows: [
        [s('statistics.targetBitrate'), goal],
        [s('statistics.connection'), s(this.relay ? 'common.viaTheRelay' : 'common.direct')],
        [s('statistics.network'), s('statistics.roundTripMs', { n: nb(weak ? 38 : this.relay ? 17.2 : this.away ? 6.4 : 2.1, this.fr) })],
        [s('group.picture'), this.received.slice(0, -1).join(' · ')],
        [s('group.sound'), this.fr ? 'tampon 20 ms · sortie 12 ms' : 'buffer 20 ms · output 12 ms'],
        [s('statistics.lostFrames'), weak ? '14' : '0'],
        [s('statistics.lostPackets'), weak ? '312' : '0'],
        [s('statistics.keyframes'), weak ? '3' : '0'],
      ],
      pinned: this.pinned,
      relayed: this.role === 'guest' && this.relay ? s('path.aGuestAlwaysGoesThrough') : undefined,
      direct: this.role !== 'guest' && this.away ? { on: this.direct, help: this.direct && !this.directOk ? s('path.thisNetworkDoesntAllowIt') : s('path.oftenFasterThanTheRelay') } : undefined,
    }
  }

  /** Les signes sur l'image, barre fermée. */
  get signs() {
    const l: { icon: string; tone?: 'rec' | 'averti'; label: string; time?: string }[] = []
    if (this.rec >= 0 && this.role !== 'friend') l.push({ icon: 'rond', tone: 'rec', label: s('recording.recording'), time: clock(this.rec) })
    if (this.link === 'weak') l.push({ icon: 'stats', tone: 'averti', label: s('state.weakNetwork') })
    if (this.mic) l.push({ icon: 'micro', label: s('micro.microphoneSentToTheComputer') })
    if (this.cam) l.push({ icon: 'cam', tone: 'rec', label: s('common.camera') })
    return l
  }
  get pinnedLines() {
    return this.pinned ? [s('common.ms', { n: nb(this.lat[30], this.fr) }), s('common.fps', { n: this.mode[2] }), s('common.mbitS', { n: this.mbps })] : undefined
  }

  // ── Les gestes ────────────────────────────────────────────────────────────
  /** Rien ne bouge plus : la photo se prend. */
  freeze() {
    this.timers.forEach(clearTimeout)
  }
  private after(f: () => void, ms: number) {
    this.timers.push(window.setTimeout(f, ms))
  }
  private restart() {
    this.restarting = true
    this.after(() => {
      this.dim = true
      this.after(() => {
        this.restarting = this.dim = false
        this.series()
      }, 850)
    }, 900)
  }
  private say = (text: string, icon?: string, more: Partial<NoticeFacts> = {}) => this.hooks.notify({ text, icon, ...more })
  private stopRecording = () => {
    this.rec = -1
    this.say(s('recording.recordingSavedFindItIn'), 'ok')
  }

  ask: Asks = (a) => {
    switch (a.do) {
      case 'profile':
        this.profile = PROFILES.indexOf(a.value)
        this.format = this.colours = null
        this.rate = 0
        this.light = false
        if (a.value === 'auto') this.say(s('common.theTestWillRunWhen'), 'auto')
        return this.restart()
      case 'back-to-profile':
        this.format = this.colours = null
        this.rate = 0
        return this.restart()
      case 'bitrate-auto':
        return void (this.rate = 0)
      case 'bitrate':
        return void (this.rate = a.value)
      case 'adaptive':
        return void (this.adaptive = a.on)
      case 'upscale':
        this.upscale = a.on
        return void (this.cut = false)
      case 'sharpness':
        return void (this.sharp = a.value)
      case 'format': {
        const was = this.pyro
        this.format = a.value === 'auto' ? null : (a.value as Codec)
        if (was && !this.pyro && this.rate > 80) this.rate = 80
        return this.restart()
      }
      case 'colours':
        this.colours = a.value === this.base.colours ? null : a.value
        return this.restart()
      case 'size':
        this.size = a.value
        return this.restart()
      case 'custom':
        this.custom = a.value
        return this.restart()
      case 'pace':
        this.pace = a.value
        return this.restart()
      case 'displays':
        this.shown = a.value
        return this.restart()
      case 'display':
        this.screen = a.value
        return this.restart()
      case 'quality':
        this.quality = a.value
        return this.restart()
      case 'friend-hdr':
        this.colours = a.on ? 2 : 0
        return this.restart()
      case 'channels':
        return void (this.channels = a.value)
      case 'mute':
        return void (this.muted = a.on)
      case 'keep':
        return void (this.keep = a.on)
      case 'mic':
        this.mic = a.on
        if (a.on) this.say(s('micro.microphoneSentTo', { n: this.name }), 'micro')
        return
      case 'camera':
        return void (this.cam = a.on)
      case 'source':
        return void (this.source = a.value)
      case 'key': {
        return this.say(s('common.sent', { n: s(`keys.${a.value}`) }), 'clavier', { ms: 1800 })
      }
      case 'mouse':
        return void (this.mouse = a.value)
      case 'pen':
        return void (this.pen = a.value)
      case 'command':
        return void (this.command = a.on)
      case 'immersive':
        return void (this.immersive = a.value)
      case 'menu':
        return void (this.menu = a.value)
      case 'clipboard':
        return void (this.clipboard = a.on)
      case 'pad-seen':
        this.seen = a.value
        return this.say(s('gamepadView.theControllerReconnectsForA'), 'pad', { ms: 2400 })
      case 'pin':
        return void (this.pinned = a.on)
      case 'tab':
        return void (this.tab = a.value)
      case 'code':
        this.code = nbsp(this.code ? '719 046' : this.data.codes.partage)
        if (!this.guests.length && !this.still)
          this.after(() => {
            this.asking = true
            if (this.panel !== 'share')
              this.say(s('share.iphoneOrIpadAwayFrom'), 'partage', {
                title: s('share.wantsToJoin', { n: this.data.gens.guests[0] }),
                ms: 9000,
                buttons: [
                  { label: s('common.decline'), run: () => this.ask({ do: 'answer', id: '', yes: false }) },
                  { label: s('common.accept'), run: () => this.ask({ do: 'answer', id: '', yes: true }), primary: true },
                ],
              })
          }, 3600)
        return
      case 'answer':
        this.asking = false
        if (a.yes) this.guests = [...this.guests, { n: this.data.gens.guests[0], m: false, c: false }]
        return
      case 'copy':
        return this.say(s('share.linkCopied'), 'ok', { ms: 2000 })
      case 'right':
        this.guests = this.guests.map((g) => (g.n !== a.id ? g : a.right === 'pads' ? { ...g, m: !g.m } : { ...g, c: !g.c }))
        return
      case 'remove':
        this.guests = this.guests.filter((g) => g.n !== a.id)
        return
      case 'speak':
        return void (this.speak = a.on)
      case 'stop-sharing':
        this.code = ''
        this.asking = false
        this.guests = []
        return this.say(s('share.sharingStopped'), 'partage')
      case 'duration':
        return void (this.duration = a.value)
      case 'steam':
        return void (this.steam = a.value)
      case 'lend-code':
        return void (this.lent = nbsp('864 207'))
      case 'cancel-lend':
        return void (this.lent = '')
      case 'record':
        if (this.rec >= 0) return this.stopRecording()
        if (this.pyro || this.codec === 'av1') return this.say(s('recording.pyrowaveAndAv1CantBe'), 'rond', { tone: 'averti' })
        this.rec = 0
        return this.say(s('recording.recordingStartedOnTheComputer'), 'rond', { tone: 'rouge' })
      case 'other': {
        const o = this.data.ordinateurs.find((x) => x.id === a.value)!
        if ((this.park ?? []).length ? true : a.value !== 'attic') {
          if (!this.opened.includes(a.value)) this.opened = [...this.opened, a.value]
          return this.say(s('displays.opensInAnotherWindow', { n: o.nom }), 'ordi')
        }
        this.waking = a.value
        return this.after(() => (this.waking = ''), 5000)
      }
      case 'extra-device':
        this.extra = { id: a.value, ok: false }
        if (!this.still)
          this.after(() => {
            if (!this.extra) return
            this.extra = { ...this.extra, ok: true }
            const d = this.device(this.extra.id)
            this.say(s('displays.isNowADisplayOf', { n: d.name }), d.icon)
            if (this.panel === 'computer') this.hooks.panel('computer', null)
          }, 3200)
        return
      case 'extra-cancel':
        return void (this.extra = null)
      case 'extra-remove': {
        const n = this.device(this.extra!.id).name
        this.extra = null
        return this.say(s('displays.isNoLongerADisplay', { n }), 'ordi')
      }
      case 'extra-side':
        return void (this.side = a.value)
      case 'elsewhere-what':
        return void (this.what = a.value)
      case 'window':
        return void (this.win = a.value)
      case 'elsewhere-device':
        this.sending = a.value
        if (!this.still)
          this.after(() => {
            if (!this.sending) return
            this.sending = null
            const d = this.device(a.value)
            if (this.what === 'window') {
              this.sent = { id: a.value, win: this.win }
              if (this.panel === 'computer') this.hooks.panel('computer', null)
              return this.say(s('continueOn.continuesOn', { n: this.windows[this.win].label, m: d.name }), d.icon)
            }
            this.hooks.close()
            this.link = 'cut'
            this.card = { kind: 'elsewhere', title: s('continueOn.theSessionContinuesOn', { n: d.name }), text: s('continueOn.everythingStayedOpenYouCan'), buttons: [{ label: s('openElsewhere.backToHome'), run: () => {} }, { label: s('continueOn.bringBackHere'), run: () => {}, primary: true }] }
          }, 3200)
        return
      case 'elsewhere-cancel':
        return void (this.sending = null)
      case 'window-back': {
        const n = this.windows[this.sent!.win].label
        this.sent = null
        return this.say(s('continueOn.isBackHere', { n }), 'ordi')
      }
      case 'direct':
        this.direct = a.on
        return this.after(() => this.path(a.on), 700)
      case 'capture':
        this.capture = !this.capture
        this.hooks.close()
        if (this.capture) this.say(s('playstation.ctrlAltShiftMTo'), 'souris')
        return
      case 'fullscreen':
        return this.say(s('common.fullScreen'), 'plein', { ms: 1500 })
      case 'console-size':
        return void (this.pageSize = a.value)
      case 'console-pace':
        return void (this.pagePace = a.value)
      case 'console-format':
        return void (this.pageFormat = a.value)
      case 'rumble':
        return void (this.rumble = a.value)
      case 'triggers':
        return void (this.triggers = a.value)
      case 'leave':
        this.hooks.close()
        return void (this.ended = true)
    }
  }
  ended = $state(false)
  panel: Panel | null = null

  private path(on: boolean) {
    if (this.relay !== on) return
    const before = this.lat[30]
    this.relay = !on
    this.series()
    this.say(on ? s('path.directConnectionThePictureArrives', { n: nb(Math.max(1, before - this.lat[30]), this.fr, 0) }) : s('path.theSessionGoesThroughThe'), on ? 'vite' : 'globe')
  }

  toggleShortcuts = (open: boolean) => {
    if (!open) return void (this.shortcuts = null)
    const pre = s('shortcuts.ctrlAltShift')
    const pads = this.game ? ['L1', 'R1', 'Options', 'Create'] : ['L1', 'R1', 'Start', 'Select']
    const K: Record<string, string> = { '/': 'allShortcuts', B: 'openOrCloseTheBar', C: 'cameraOnOrOff', D: 'disconnect', F: 'fullScreen', M: 'gameOrDesktopMouse', O: 'displaysAndOtherComputers', P: 'penPressureOrMouse', R: 'recordOrStop', S: 'statistics', V: 'microphoneOnOrOff' }
    const allowed = (k: string) => !((this.touch && 'BFM'.includes(k)) || (this.game && 'COPRV'.includes(k)) || (this.role === 'guest' && 'OCR'.includes(k)) || (this.role === 'friend' && 'OR'.includes(k)))
    this.shortcuts = {
      left: [{ title: s(this.game ? 'shortcuts.playstationGame' : 'shortcuts.keyboard'), text: this.game || this.touch ? undefined : s('shortcuts.theseKeysStayWithThe'), items: Object.keys(K).filter(allowed).map((k) => ({ keys: pre + k, label: s(`shortcuts.${this.game && k === 'M' ? 'captureOrReleaseTheMouse' : K[k]}`) })) }],
      right: [
        ...(this.game || this.touch
          ? []
          : [{ title: s('shortcuts.immersiveMode'), text: s('shortcuts.inFullScreenTheWhole'), items: [{ keys: s('shortcuts.altTabCtrlEsc'), label: s('shortcuts.goToTheComputer') }, { keys: s('shortcuts.ctrlAltDel'), label: s('shortcuts.staysOnThisPcFor') }] }]),
        { title: s('shortcuts.controller'), items: [{ keys: '', pads, label: s('shortcuts.openOrCloseTheBar') }, { keys: s('shortcuts.dPadAB'), label: s('shortcuts.inTheBarOrMenu') }] },
      ],
    }
  }

  arrival() {
    const pads = this.game ? ['L1', 'R1', 'Options', 'Create'] : ['L1', 'R1', 'Start', 'Select']
    if (this.pad) this.say(s(this.menu === 'button' ? 'arrival.menuAndShortcuts' : 'arrival.barAndShortcuts'), 'pad', { pads, ms: 6000 })
    else if (this.game) this.say(s('playstation.clickThePictureToPlay'), 'souris', { ms: 7000, low: true })
    else this.say(s(this.touch ? 'arrival.pullTheMenuInFrom' : this.menu === 'button' ? 'arrival.theMenuIsInThis' : 'arrival.theMenuIsAtThe'))
  }

  // ── Les situations de la scène ────────────────────────────────────────────
  situation(e: string, still: boolean) {
    const long = { ms: still ? 1e8 : 9000 }
    if (e === 'invite') {
      this.role = 'guest'
      this.rec = 134
      this.say(s('guest.youAreWatchingSScreen', { n: this.data.gens.owner }), 'oeil', { ms: 5000 })
      this.say(s('recording.isRecordingTheSession', { n: this.data.gens.owner }), 'oeil', { ms: 5000 })
      if (!still)
        this.after(() => {
          this.right = 'player'
          this.say(s('guest.youCanPlayWithA'), 'pad')
        }, 7000)
    }
    if (e === 'ami') this.role = 'friend'
    if (e === 'relais') {
      this.relay = this.away = true
      this.directOk = false
      this.say(s('relayNotice.awayFromHomeThePicture'), 'globe')
    }
    if (e === 'enregistrement') this.rec = 134
    if (e === 'directe') {
      this.away = true
      this.relay = !still
      if (!still) {
        this.say(s('relayNotice.awayFromHomeThePicture'), 'globe')
        this.after(() => this.path(true), 4200)
      }
    }
    if (e.startsWith('absent')) {
      if (e === 'absentInv') {
        this.role = 'guest'
        this.right = 'player'
        this.relay = true
      }
      if (e === 'absentRec') this.rec = 2710
      return this.absent(e, still)
    }
    if (e.startsWith('agrandir')) {
      this.size = 2
      this.custom = 2
      this.series()
      const off = () => {
        this.upscale = false
        this.cut = true
      }
      if (e === 'agrandirNon' && !still) {
        this.after(() => {
          off()
          this.say(s('upscaling.upscalingTurnedItselfOffThis'), 'image', { tone: 'averti', ms: 9000, buttons: [{ label: s('common.show'), run: () => this.hooks.panel('picture') }] })
        }, 1600)
        return
      }
      if (e === 'agrandirNon') off()
      return this.hooks.open('picture')
    }
    if (e === 'ecran' || e === 'suite') {
      const sub = e === 'ecran' ? 'display' : 'elsewhere'
      this.hooks.open('computer')
      if (still) this.hooks.panel('computer', sub)
      else this.after(() => this.hooks.panel('computer', sub), 500)
      return
    }
    if (e === 'micro') {
      this.refusedMic = s('refus.hasNoVirtualMicrophoneSee', { n: this.name })
      this.refusedCam = s('refus.sVirtualCameraIsntInstalled', { n: this.name })
      return this.hooks.open('sound')
    }
    if (e === 'acces') {
      this.refusedMic = s('refus.kybernowLinkCantAccessThe', { n: this.name })
      return this.say(s('refus.kybernowLinkCantAccessThe'), 'microno', { tone: 'averti', ...long })
    }
    if (e === 'hdr') return this.say(s('refus.theComputerCouldntSwitchTo'), 'image', { tone: 'averti', ms: 9000 })
    if (e === 'pads') {
      this.pads = false
      this.pad = true
      return this.say(s('controllers.controllersUnavailableOnThisComputer'), 'pad', { tone: 'averti', ms: 9000 })
    }
    if (e === 'mac') {
      this.mac = true
      return this.hooks.open('controls')
    }
    if (e === 'quatre') {
      this.park = [['studio', true], ['montage', true], ['attic', true], ['station', true], ['accueil', false]]
      this.opened = ['studio', 'montage', 'attic']
      return this.hooks.open('computer')
    }
    if (e === 'partieT') return this.say(s('playstation.typeYourTextReturnTo'), 'clavier', { ms: 1e8, low: true })
    if (e === 'partieM') return void (this.wall = true)
    if (e === 'partieC') {
      this.pad = true
      return this.hooks.open('controls')
    }
    if (e === 'partieF') {
      this.link = 'cut'
      this.card = { kind: 'elsewhere', title: s('playstation.theGameStopped'), text: s('playstation.theConsoleIsAlreadyBeing'), buttons: [{ label: s('common.close'), run: () => {} }, { label: s('playstation.tryAgain'), run: () => {}, primary: true }] }
      return
    }
    if (e === 'manette') {
      this.pad = true
      return this.hooks.open('controls')
    }
    if (e === 'faible') {
      this.link = 'weak'
      this.say(s('weakNetwork.theBitrateWentFromTo', { n: this.rate || this.auto, m: 24 }), 'stats', {
        title: s('weakNetwork.theNetworkIsSlowingDown'),
        tone: 'averti',
        ms: still ? 1e8 : 14000,
        buttons: [
          { label: s('weakNetwork.seeWhy'), run: () => this.hooks.open('stats') },
          {
            label: s('weakNetwork.lightenThePicture'),
            primary: true,
            run: () => {
              this.light = true
              this.link = 'ok'
              this.restart()
              this.after(() => this.say(s('weakNetwork.pictureAt19201080And'), 'ok'), 1300)
            },
          },
        ],
      })
    }
    if (e !== 'normal' && !e.startsWith('partie')) this.series()
    if (e === 'reprise') this.drop(still)
    if (e === 'autre') {
      this.link = 'cut'
      this.card = { kind: 'elsewhere', title: s('openElsewhere.theSessionOnHasEnded', { n: this.name }), text: s('openElsewhere.anotherDeviceTookOverOr'), buttons: [{ label: s('openElsewhere.backToHome'), run: () => {} }, { label: s('openElsewhere.takeBackControl'), run: () => {}, primary: true }] }
    }
  }
  private drop(still: boolean) {
    this.link = 'cut'
    let n = 3
    const back = (quick: boolean) => {
      if (this.link !== 'cut') return
      clearInterval(t)
      this.card = null
      this.link = 'ok'
      this.series()
      this.say(s('connectionLost.youreBackAfterAS', { n: quick ? 4 : 6 }), 'ok', { ms: 4200 })
    }
    const tell = () =>
      (this.card = {
        kind: 'cut',
        title: s('connectionLost.theConnectionDropped'),
        text: s('connectionLost.yourComputerKeepsRunningThe'),
        state: n > 0 ? s('connectionLost.nextTryInS', { n }) : s('connectionLost.reconnecting'),
        buttons: [{ label: s('common.disconnect'), run: () => {} }, { label: s('connectionLost.tryAgain'), run: () => back(true), primary: true }],
      })
    tell()
    const t = still
      ? 0
      : window.setInterval(() => {
          n--
          tell()
          if (n < -1) back(false)
        }, 1000)
  }
  private absent(e: string, still: boolean) {
    let n = still ? 74 : 120
    const duree = this.fr ? '30 min' : '30 min'
    const rec = e === 'absentRec'
    const stay = { label: s('stillThere.stay'), run: () => (this.card = null), primary: true }
    const tell = () =>
      (this.card = {
        kind: 'away',
        title: s('stillThere.areYouStillThere'),
        text: s(`stillThere.${rec ? 'nothingHasMovedForThe' : e === 'absentInv' ? 'nothingHasMovedForWithNo' : 'nothingHasMovedForWith'}`, { duree, n: this.data.gens.friend }),
        left: rec ? undefined : { seconds: n, of: 120 },
        recording: rec ? clock(this.rec) : undefined,
        buttons: rec ? [{ label: s('stillThere.stopRecording'), run: () => {} }, stay] : [{ label: s(this.role === 'guest' ? 'leave.leave' : 'common.disconnect'), run: () => {} }, stay],
      })
    tell()
    if (!rec && !still) setInterval(() => (n > 0 && n--, tell()), 100)
  }
}
