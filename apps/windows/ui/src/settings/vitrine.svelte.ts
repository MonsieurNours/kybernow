// Les écrans `computer.*` et `settings.*` du banc : le catalogue des maquettes dit la situation et les gestes, rejoués
// ici sur les vraies pages, face à une fausse Station. Développement seulement.
import { flushSync, mount, unmount } from 'svelte'
import { setAppearance } from '$cristal'
import { load } from '$cristal/texts'
import computers from '../../../../../tests/maquettes/catalogue/computer.json'
import apps from '../../../../../tests/maquettes/catalogue/settings.json'
import moves from '../../../../../tests/maquettes/mouvements.json'
import { available } from '../cristal/available.svelte'
import type { Computer, Settings, SticksView } from '../lib/api'

type Screen = { depuis?: string; etapes?: string[]; repos?: number }
const SCREENS: Record<string, Record<string, Screen>> = { computer: computers.ecrans as never, settings: apps.ecrans as never }
const MOVES = moves.mouvements as Record<string, { depuis: string; geste: string }>
const moveOf = (id: string) => (id.startsWith('mouvement.') ? MOVES[id.replace(/^mouvement\./, '').replace(/@\d+$/, '')] : null)
const place = (id: string) => (moveOf(id)?.depuis ?? id).split('.')[0]
export const isSettings = (id: string) => place(id) in SCREENS

/** Un écran qui part d'un autre rejoue d'abord ses gestes, comme le banc. */
function unfold(scene: string, id: string): Screen | null {
  const e = SCREENS[scene][id]
  if (!e?.depuis) return e ?? null
  const base = unfold(scene, e.depuis)
  return base && { ...e, etapes: [...(base.etapes ?? []), ...(base.repos ? [`attend:${base.repos}`] : []), ...(e.etapes ?? [])] }
}

type Data = {
  personne: string
  ordinateurs: { id: string; nom: string; systeme: string; enLigne: boolean; teinte: string; liste: string; image: string; titres: string[]; favoris: string[] }[]
  titres: Record<string, { nom: string; origine: string; app: boolean; jaquette: string }>
  appareils: { id: string; name: string; kind: string }[]
  gens: { owner: string; friend: string; guests: string[] }
}
const images = import.meta.glob('../../../../../docs/refonte-0.90/cristal/img/{jeu,jeu2,pro,pro2}.webp', { eager: true, query: '?url', import: 'default' }) as Record<string, string>
const image = (n: string) => Object.entries(images).find(([p]) => p.endsWith(`/${n}`))?.[1] ?? null

// ── Les règles du cœur, telles que la maquette les rejoue (computer.js) ────────
const HAS: Record<string, { gpu: string; address: string; av1: boolean; pyro: boolean }> = {
  main: { gpu: 'GeForce RTX 3080', address: '192.168.1.24:8080', av1: false, pyro: true },
  studio: { gpu: 'Apple M2 Max', address: '192.168.1.31:8080', av1: false, pyro: true },
  attic: { gpu: 'Radeon RX 580', address: '192.168.1.40:8080', av1: false, pyro: false },
  montage: { gpu: 'GeForce RTX 4080', address: '10.0.4.12:8080', av1: true, pyro: true },
  station: { gpu: 'RTX 5000 Ada', address: '10.0.4.20:8080', av1: true, pyro: true },
  accueil: { gpu: 'Intel UHD 770', address: '10.0.4.31:8080', av1: false, pyro: false },
}
const HOLDS = { wifi: 480, cable: 2350, relay: 90 }
/** Les mesures d'exemple de la maquette. */
const MEASURES = {
  fr: { wifi: ['Wi-Fi', '4,8 ms, gigue 1,9 ms', '480 Mbit/s', 'HEVC 4K : 240 images/s', "jusqu'à 440 Mbit/s en HEVC"], cable: ['Câble', '1,1 ms, gigue 0,2 ms', '2 350 Mbit/s', 'PyroWave 4K : 180 images/s', 'PyroWave choisi'], relay: ['Par le relais', '24 ms, gigue 12 ms', '90 Mbit/s', 'HEVC 4K : 240 images/s', '290 Mbit/s acceptés en HEVC'] },
  en: { wifi: ['Wi-Fi', '4.8 ms, jitter 1.9 ms', '480 Mbit/s', 'HEVC 4K: 240 fps', 'up to 440 Mbit/s in HEVC'], cable: ['Cable', '1.1 ms, jitter 0.2 ms', '2,350 Mbit/s', 'PyroWave 4K: 180 fps', 'PyroWave chosen'], relay: ['Through the relay', '24 ms, jitter 12 ms', '90 Mbit/s', 'HEVC 4K: 240 fps', '290 Mbit/s accepted in HEVC'] },
}
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
const load3 = (w: number, h: number, hz: number) => clamp(((w * h * hz) / (3840 * 2160 * 60)) ** 0.75, 0.4, 3)

export async function showSettings(id: string, q: URLSearchParams, all: { fr: Data; en: Data }) {
  const root = document.documentElement
  const move = moveOf(id)
  const [scene, ...rest] = (move?.depuis ?? id).split('.')
  const e = unfold(scene, rest.join('.'))
  if (!e) return void (root.dataset.vitrine = 'inconnue')
  const fr = q.get('langue') !== 'en'
  const d = fr ? all.fr : all.en
  root.lang = fr ? 'fr' : 'en'
  setAppearance(q.get('theme') === 'clair' ? 'light' : 'dark')
  for (const k of Object.keys(available) as (keyof typeof available)[]) available[k] = true
  await load(['link', 'settings', 'session', 'games'], fr ? 'fr' : 'en')
  localStorage.clear()
  localStorage.setItem('kybernow.appearance', q.get('theme') === 'clair' ? 'light' : 'dark')
  localStorage.setItem('kybernow.tints', JSON.stringify(Object.fromEntries(d.ordinateurs.map((o) => [o.id, o.teinte]))))

  const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))
  /** Le temps de la fausse Station : ralenti quand la maquette est photographiée avant les 1,2 s du banc. */
  const later = (ms: number) => wait(ms * Math.max(1, 1300 / (e.repos ?? 1300)))
  const listeners = new Map<string, ((e: { payload: unknown }) => void)[]>()
  const say = (name: string, payload: unknown) => listeners.get(name)?.forEach((f) => f({ payload }))
  let link: 'wifi' | 'cable' | 'relay' = 'wifi'
  let auto: Computer['auto'] = null
  let trusted = true
  let awake: string[] = []
  let shared: Record<string, unknown> | null = null
  let lent = false
  let version = 0
  let at = 'main'
  const computer = () => d.ordinateurs.find((o) => o.id === at)!
  const settings: Record<string, Settings> = {}
  let calling: { id: string; phase: 'envoi' | 'attente' | 'rien' } | null = null
  const base = (s: Settings) => {
    const size = s.custom ?? { width: 2560, height: 1440, refresh: 120 }
    const e = load3(size.width, size.height, size.refresh)
    const p = s.profile
    const auto3 = p === 'auto' ? auto : null
    let codec: string = auto3 ? auto3.codec : 'hevc'
    if (p === 'max' && link === 'cable' && HAS[at].pyro) codec = 'pyrowave'
    const yuv444 = auto3 ? auto3.yuv444 : p === 'bureau'
    let mbps = auto3 ? auto3.mbps : Math.round({ jeu: 60, bureau: 90, max: 300, auto: 60 }[p] * e)
    if (codec === 'pyrowave') mbps = Math.round((yuv444 ? 1200 : 800) * e)
    return { codec, yuv444, mbps, reliable: auto3 ? auto3.reliable : p === 'bureau', size, e }
  }
  const info = (s: Settings) => {
    const b = base(s)
    const codec = s.codec ?? b.codec
    const sharp = (s.yuv444 ?? b.yuv444) && codec !== 'h264' && codec !== 'av1'
    const hdr = codec !== 'h264' && (s.hdr ?? true) && !(s.yuv444 ?? b.yuv444)
    let mbps = b.mbps
    if (codec === 'pyrowave' && b.codec !== 'pyrowave') mbps = Math.round((sharp ? 1200 : 800) * b.e)
    if (codec !== 'pyrowave' && b.codec === 'pyrowave') mbps = Math.round(300 * b.e)
    const custom = [s.codec, s.yuv444, s.mbps, s.reliable].some((x) => x != null)
    return { enabled: !s.custom, shown: s.displays, count: 1, virtual_display: true, hdr: { shown: true, available: codec !== 'h264', reason: null, kind: 'hdr' }, hdr_on: hdr, plan: { custom, base: b, width: b.size.width, height: b.size.height, refresh: b.size.refresh, mbps: s.mbps ?? mbps, label: '' }, line: '', upscale: s.upscale ?? true, upscale_why: b.size.width * b.size.height < pc.width * pc.height * 0.97 ? null : '-' }
  }
  const model = (o = computer()): Computer => {
    const on = o.enLigne || awake.includes(o.id)
    settings[o.id] ??= { profile: o.liste === 'studio' ? 'bureau' : 'jeu', codec: null, yuv444: null, mbps: null, reliable: null, max_4k: false, custom: null, displays: 'auto', vsync: true, mouse: 'auto', gamepad: 'xbox360', pad_view: 'auto', clipboard: true, audio: 'auto', virtual_display: true, battery: 'alleger', keep_last_image: true, auto_reconnect: true, microphone: false, pen: 'pressure' }
    return {
      id: o.id, name: o.nom, camera_offered: true, host: '', port: 0, user: '', fingerprint: '', fingerprint_short: '7F:3A 91:C4 2D:08 E6:5B', address: HAS[o.id].address, relay_label: '', os: o.systeme, gpu: HAS[o.id].gpu, settings: settings[o.id], auto,
      last: { at: Date.now() / 1000 - 86400, seconds: 2520, median_ms: 8.9, p95_ms: 14.2, stages: [0.6, 2.1, 0.3, 2.4, 1.3, 2.2] } as never,
      waking: calling?.id === o.id && calling.phase !== 'rien',
      wake_note: calling?.id !== o.id || calling.phase === 'envoi' ? null : calling.phase === 'attente' ? `${s('wake.attente', { par: caller() })}. ${s('wake.attenteT', { c: o.nom })}` : `${s('wake.rienT', { par: caller(), c: o.nom })} -`,
      wake: [{ mac: '', ipv4: null, broadcast: null, kind: 'ethernet', armed: true, name: '' }], online: on, via_relay: link === 'relay',
      info: on ? ({ av1: HAS[o.id].av1, hostname: '', os: o.systeme, gpu: HAS[o.id].gpu, pyrowave: HAS[o.id].pyro, station: { version: version === 3 ? '0.91' : '0.90', restarting: false, update: { available: version === 1 || version === 2, installing: version === 2, version: '0.91', installable: true, requires_setup: false } } } as never) : null,
      preview: image('jeu.webp'), preview_source: 'last',
    }
  }

  // ── La fausse Station ─────────────────────────────────────────────────────
  const launch = (name: string) => ({ kind: 'app', target: name, name, close_at_end: true, can_close: true, skip_desktop: true })
  const all2 = {
    restart_pending: false,
    screen: { trigger: 'apps', on_mode_change: 'follow', hdr: 'auto', hdr_desktop_gamma: '2.2' },
    sound: { trigger: 'apps', channels: 'auto', quality: 'hd' },
    waking: { others: true, by: null, computers: [] as { id: string; name: string; allowed: boolean }[] },
    awake: { session: true },
    startup: { with_computer: true },
    titles: { show: true, guests: 'none' },
    share: { enabled: true, open: false },
    lend: { available: true, enabled: true, steam: true, apps: ['Playnite'].map(launch), host_name: d.gens.owner, duration: 7200 },
    recordings: { allowed: true, keep_days: 30, folder: '', custom_folder: false },
    update: { current: '0.90', channel: 'stable' },
  } as Record<string, any>
  const small = [...d.appareils.slice(3), ...d.appareils.slice(0, 3)]
  const me = fr ? 'Ce Mac' : 'This Mac'
  const devices = small.map((x) => ({ id: x.id, name: x.id === 'laptop' ? me : x.name, kind: x.id, launch: x.id === 'tv' ? launch('Steam Big Picture') : null as unknown }))
  const titles = () => computer().titres.map((k) => ({ id: k, name: d.titres[k].nom, kind: d.titres[k].app ? 'app' : 'game', source: d.titres[k].app ? 'app' : d.titres[k].origine, image: `/_vitrine/${d.titres[k].jaquette}`, favourite: computer().favoris.includes(k), shown: true }))
  let shelf: Record<string, ReturnType<typeof titles>> = {}
  const now = Math.floor(Date.now() / 1000)
  let guests = [
    { id: 'a', name: d.gens.guests[0], role: 'player', since: now - 720, app: 'mac' },
    { id: 'b', name: d.gens.guests[1], role: 'spectator', since: now - 180, app: 'web' },
    { id: 'c', name: d.gens.friend, role: 'spectator', since: now, pending: true, app: 'ios', via: 'relay' },
  ] as { id: string; name: string; role: string; since: number; pending?: boolean; app: string; via?: string }[]
  let videos = [
    { name: 'a.mp4', size: 5.1e9, modified: now - 86400, duration_ms: 2520000, in_progress: false },
    { name: 'b.mp4', size: 1.4e9, modified: now - 9 * 86400, duration_ms: 720000, in_progress: false },
  ]
  const slots = [{ days: [3], start: '17:00', end: '19:00' }, { days: [6], start: '14:00', end: '18:00' }]
  const station = (method: string, path: string, body: any) => {
    if (!path) return structuredClone({ ...all2, screen: { ...all2.screen, hdr_desktop_gamma: /^Windows/.test(computer().systeme) ? all2.screen.hdr_desktop_gamma : null }, waking: { ...all2.waking, computers: d.ordinateurs.filter((o) => o.liste === computer().liste && o.id !== at && (o.enLigne || awake.includes(o.id))).map((o) => ({ id: o.id, name: o.nom, allowed: true })) } })
    if (path === 'apps') return { suggestions: ['Steam Big Picture', 'Playnite'].map(launch), apps: titles().slice(0, 7).map((x) => launch(x.name)) }
    if (path === 'apps/devices') return { devices }
    if (path === 'titles' && method === 'GET') return { titles: (shelf[at] ??= titles()) }
    if (path === 'lend/friends') return { friends: [{ id: 's', name: d.gens.friend, enabled: true, slots }] }
    if (path === 'recordings' && method === 'GET') return { files: videos, free: 412e9 }
    if (path.startsWith('recordings/files')) videos = videos.slice(1)
    if (path.startsWith('share') && method !== 'PUT') {
      if (path.endsWith('/accept')) guests = guests.map((g) => ({ ...g, pending: false }))
      return shared ? { ...shared, guests } : { open: false }
    }
    if (method === 'PUT' && path in all2) return { [path]: Object.assign(all2[path], body) }
    return {}
  }
  const results = (): Computer['auto'] => {
    const held = HOLDS[link]
    const pyro = link === 'cable' && HAS[at].pyro
    return { at: Date.now() / 1000, network: null, measures: { link, bandwidth: { mbps: held } }, codec: pyro ? 'pyrowave' : 'hevc', yuv444: false, width: 2560, height: 1440, refresh: 120, mbps: Math.round(clamp((held * (link === 'cable' ? 0.6 : 0.5)) / 1.3, 10, 300 * load3(2560, 1440, 120))), mode_mbps: 0, reliable: link === 'relay', reasons: {} }
  }
  let tries = 0
  /** La demande part, l'ordinateur répond au deuxième essai, comme dans la maquette. */
  async function ring(id: string) {
    calling = { id, phase: 'envoi' }
    refresh()
    await later(900)
    calling = { id, phase: 'attente' }
    refresh()
    await later(3600)
    if (++tries > 1) awake = [id]
    calling = tries > 1 ? null : { id, phase: 'rien' }
    refresh()
  }
  const caller = () => (at === 'main' ? computer().nom : (d.ordinateurs.filter((o) => o.liste === computer().liste && o.id !== at && o.enLigne).at(-1)?.nom ?? ''))
  const { tx } = await import('$cristal/texts')
  const s = (k: string, v = {}): string => tx('settings', k, { n: computer().nom, lemoi: fr ? 'ce Mac' : 'this Mac', ...v })
  const testing = async () => {
    const r = results()!
    const mb = r.codec === 'pyrowave' ? Math.round(800 * load3(2560, 1440, 120)) : r.mbps
    const names = ['link', 'latency', 'bandwidth', 'decode', 'encoder']
    for (let i = 0; i < 5; i++) {
      say('autotest-progress', { id: at, progress: { steps: names.map((step, k) => ({ step, title: '', state: k < i ? 'done' : k === i ? 'running' : 'waiting', text: k < i ? MEASURES[fr ? 'fr' : 'en'][link][k] : undefined })) } })
      await later(i === 2 ? 1000 : 640)
    }
    const num = (n: number) => n.toLocaleString(fr ? 'fr' : 'en')
    const line = (k: string, value: string, reason: string) => ({ key: k, title: s(`setting.${k}.label`), value, reason })
    return {
      result: r, error: null, cancelled: false,
      choices: [
        line('codec', r.codec === 'pyrowave' ? 'PyroWave' : 'HEVC', s(`test.pourquoi.codec.${HAS[at].pyro ? r.codec : 'non'}`)),
        line('def', '2560 × 1440 · 120 Hz', s('test.pourquoi.def')),
        line('debit', `${num(mb)} Mbit/s`, s('test.pourquoi.debit', { x: num(HOLDS[link]) })),
        line('couleurs', s('value.couleurs.2'), s('test.pourquoi.couleurs.0')),
        line('transport', s(`value.transport.${r.reliable ? 1 : 0}`), s(`test.pourquoi.transport.${r.reliable ? 1 : 0}`)),
        line('adaptatif', s('yes'), s('test.pourquoi.adaptatif')),
      ],
    }
  }
  // La page « Manettes » : une DualSense dont le stick gauche tire à côté, et une Xbox.
  const g = (k: string) => tx('games', `controllers.${k}`)
  const gamepads = (more: Partial<SticksView> = {}) =>
    say('sticks', { round: 1, pads: [{ id: 0, name: fr ? 'DualSense de Camille' : "Camille's DualSense", sony: true, battery: 82, link: g('usb') }, { id: 1, name: fr ? 'Manette Xbox' : 'Xbox controller', sony: false, battery: 47, link: g('bluetooth') }], pad: 0, ready: true, sticks: [0.01, 0.01, 0.01, 0.01], triggers: [0, 0], down: [], one: true, drifts: null, grew: null, measure: null, done: 0, held: false, zones: [0, 0], ...more } satisfies SticksView)
  const answers: Record<string, (a: any) => unknown> = {
    sticks_open: () => gamepads(),
    common_values: () => ({ manual_mbps: { min: 5, step: 5, max: 500, max_pyrowave: 2500, lg_tv_max: 100 }, hevc_after_pyrowave_mbps: 80, max_sessions: 4, max_guests: 4, default_relay: 'share.kybernow.app' }),
    computer_wired: () => link === 'cable',
    mic_settings: () => ({ devices: [{ id: 'a', name: 'MacBook Pro' }, { id: 'b', name: 'Shure MV7' }], device: null, voice: true }),
    displays_info: (a) => info(a.settings),
    save_settings: (a) => void (settings[a.id] = { ...settings[a.id], ...a.change }),
    computer_rights: () => ({ kind: trusted ? 'open' : 'not_trusted', text: '', restart: trusted, update: trusted, startup_off: '' }),
    computer_call: (a) => station(a.method, a.path, a.body),
    share_open: () => void (shared = { open: true, code: fr ? '305718' : '305718', link: '-', web: '-' }),
    wake_choice: () => ({ by: null, pending: false, text: null, computers: d.ordinateurs.filter((o) => o.liste === computer().liste && o.id !== at && o.enLigne).map((o) => ({ id: o.id, name: o.nom })) }),
    wake_from: (a) => void ring(a.id),
    lend_state: () => ({ availability: 'available', state: lent ? 'lent' : 'free', borrower: lent ? { name: d.gens.friend, until: new Date().setHours(18, 0, 0, 0) / 1000 } : null, notice: null, requests: [], code: null }),
    recordings_here: () => [],
    station_check: async () => (await later(1700), (version = 1), refresh()),
    station_update: async () => {
      version = 2
      refresh()
      await later(2600)
      version = 3
      refresh()
    },
    autotest_run: testing,
    autotest_apply: () => ((auto = results()), (settings[at] = { ...settings[at], profile: 'auto', codec: null, yuv444: null, mbps: null, reliable: null }), refresh(), settings[at]),
    app_info: () => ({ version: '0.90', channel: 'stable', language: fr ? 'fr' : 'en', lang: '', update: null, battery: 'alleger', open_at_login: true, sync_settings: true, sync_settings_title: s('setting.icloud.label'), sync_settings_help: s('setting.icloud.help'), shortcuts_reminder: true }),
    shortcuts_texts: () => ({ reminder: s('setting.rappel.label') }),
    shortcuts_sheet: () => ({ title: '', close: '', sections: [{ id: 'k', title: '', rows: Array.from({ length: 10 }, (_, i) => ({ keys: `⌃⌥⌘${s(`app.touches.${i}.0`)}`, action: s(`app.touches.${i}.1`) })) }] }),
    check_update: () => later(1700),
    account_probe: async (a) => {
      if (!/^[\w-]+(\.[\w-]+)+$/.test(a.relay)) throw s('app.relaisF')
      return { relay: a.relay, accounts: true, status: s('app.relaisV'), help: null }
    },
  }
  Object.assign(window, {
    __KN_LANG: fr ? 'fr' : 'en',
    __TAURI__: {
      core: { invoke: async (cmd: string, a?: unknown) => (await answers[cmd]?.(a)) ?? null },
      event: { listen: async (n: string, f: (e: { payload: unknown }) => void) => (listeners.set(n, [...(listeners.get(n) ?? []), f]), () => {}) },
      window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) },
    },
  })
  const { ComputerSettings, AppSettings } = await import('.')
  const { default: Network } = await import('./VitrineNetwork.svelte')
  const { page } = await import('./page.svelte')
  page.mock = { moi: me, lemoi: fr ? 'ce Mac' : 'this Mac', note: fr ? 'Maquette' : 'Mock-up' }

  const pc = { name: me, gpu: 'Apple M4 Pro', h264: true, hevc: true, hevc444: true, av1: true, pyrowave: true, hdr: true, width: 2560, height: 1440, refresh: 120, audio_channels: 2, os: 'macOS 26', on_battery: false }
  const props = $state({
    // Un ordinateur
    computer: model(), others: [] as Computer[], thisPc: pc, battery: 'alleger' as const, start: null as string | null, inSession: true, version: '0.90',
    onback() {}, onremoved() {}, onfix() {},
    onwake: (id: string) => void ring(id),
  })
  const appProps = {
    start: null, update: null, progress: null, thisPc: pc, battery: 'alleger' as const, signingIn: false, signInError: null, lastRelay: null,
    accounts: [
      { key: 'a', name: d.personne, email: 'camille@exemple.org', relay: 'share.kybernow.app' },
      { key: 'b', name: 'Studio Méridien', email: 'camille@meridien.exemple', relay: 'relais.exemple.org' },
    ],
    ps: {
      accounts: [{ id: 'a', name: 'Camille_K', consoles: 2 }, { id: 'b', name: 'Leo-du-salon', consoles: 1 }],
      consoles: [{ id: 'c', host_id: 'c', name: fr ? 'PS5 du salon' : 'Living room PS5', model: 'PS5', status: 'standby' }],
      found: [{ host_id: 'd', name: fr ? 'PS4 de la chambre' : 'Bedroom PS4', model: 'PS4', state: 'ready' }], searched: true,
    } as never,
    onsignin: async () => null, oncancelsignin() {}, onbattery() {}, onback() {}, oninstall() {}, onwelcome() {}, onpsaccount() {}, onpshandoff() {}, onpair() {},
  }
  function refresh() {
    props.computer = model()
    props.others = d.ordinateurs.filter((o) => o.id !== at && o.liste === computer().liste).map((o) => model(o))
  }
  const target = document.getElementById('app')!
  let shown: object | null = null
  async function show() {
    if (shown) await unmount(shown)
    refresh()
    shown = scene === 'computer' ? mount(ComputerSettings, { target, props }) : mount(AppSettings, { target, props: appProps })
    flushSync()
    if (scene === 'computer') mount(Network, { target: document.querySelector('.rg-deux aside')!, props: { link, onpick: (v) => void ((link = v), show()) } })
  }

  // ── Les gestes de la maquette, sur les vrais boutons ──────────────────────
  const view = () => document.querySelector<HTMLElement>('.rg-page')!
  const press = (sel: string, i = 0) => {
    const el = document.querySelectorAll<HTMLElement>(sel)[i]
    if (!el) throw new Error(`rien à toucher : ${sel}`)
    // Le banc amène ce qu'il touche à l'écran.
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    el.click()
  }
  const row = (id: string, i = 0) => press(`[data-l=${id}] .rg-ctl button`, i)
  const RUBS: Record<string, number> = {}
  const rubric = (r: string) => {
    if (r === 'fiche') return press('.rg-id')
    const order = scene === 'computer' ? ['image', 'son', 'commandes', 'connexion', 'ecrans', 'veille', 'apps', 'invites', 'pret', 'videos', 'maj'] : ['comptes', 'general', 'appareil', 'manettes', 'raccourcis', 'playstation', 'majapp', 'apropos']
    press('.rg-rail nav li button', RUBS[r] ?? order.indexOf(r))
  }
  const type = (el: HTMLInputElement, text: string) => ((el.value = text), el.dispatchEvent(new Event('input', { bubbles: true })))
  let field: HTMLInputElement | null = null
  async function play(step: string) {
    const v = (k: string) => new RegExp(`${k}[=:]"?([^\\]"]+)`).exec(step)?.[1]
    const pick = /data-v="([\w]+)\|(\d+)"/.exec(step)
    if (step.startsWith('defile:')) return void (view().scrollTop = +step.split('=')[1])
    if (step.startsWith('js:MANETTES')) {
      const off: [number, number, number, number] = [0.14, -0.075, 0.01, 0.01]
      if (/derive:/.test(step)) return gamepads({ drifts: 'left', sticks: off })
      if (/z:/.test(step)) return gamepads({ zones: [18, 0], sticks: off })
      press('[data-side=left] .acts button')
      if (/use:/.test(step)) return gamepads({ measure: 'worn', sticks: [0.47, -0.16, 0.01, 0.01] })
      return /tenu:/.test(step) ? gamepads({ measure: 'going', held: true, sticks: [0.3, 0.22, 0.01, 0.01] }) : gamepads({ measure: 'going', done: 0.62, sticks: off })
    }
    if (step.startsWith('js:PARC')) return void (at = /liste/.test(step) ? 'montage' : ['main', 'studio', 'attic'][+/maison=(\d)/.exec(step)![1]])
    if (step.startsWith('js:const p')) {
      const l = document.querySelector(`[data-l=${/data-l=(\w+)/.exec(step)![1]}]`)!
      return void (view().scrollTop += l.getBoundingClientRect().top - view().getBoundingClientRect().top - 90)
    }
    if (step.startsWith('js:document')) {
      const first = document.querySelector('.rg-vids li')
      const all = [...(first?.querySelectorAll<HTMLElement>('button') ?? [])]
      return void (step.includes('data-a=conf') ? all.at(-1) : all[0])?.click()
    }
    if (step.startsWith('scene:')) return step.endsWith('computer') ? ((awake = /hors/.test(all3) ? ['attic'] : []), show()) : undefined
    if (step.startsWith('valeur:')) {
      const i = document.querySelector<HTMLInputElement>('.rg-deb input')!
      type(i, step.split('=').pop()!)
      return void i.dispatchEvent(new Event('change', { bubbles: true }))
    }
    if (step.startsWith('ecrit:')) return type(field!, step.slice(6))
    if (step.startsWith('touche:')) return
    if (step.includes('data-a=rub]')) return rubric(v('data-v')!)
    if (step.includes('.rg-prof button')) return press('.rg-prof button', +/type\((\d)\)/.exec(step)![1] - 1)
    if (step.includes('data-a=format')) return press('.rg-fmt button', ['auto', 'hevc', 'h264', 'av1', 'pyrowave'].indexOf(v('data-v')!))
    if (step.includes('.rg-q input') || step.includes('#rg-relais')) return void (field = document.querySelector(step.includes('.rg-q') ? '.rg-q input' : '.rg-relais input'))
    if (pick && step.includes('data-a=val')) {
      const [, id, i] = pick
      if (id === 'vue') return press('.rg-vues button', +i)
      if (id === 'net') {
        document.querySelector('.rg-res')!.scrollIntoView({ block: 'nearest' })
        const from = view().scrollTop
        link = (['wifi', 'cable', 'relay'] as const)[+i]
        await show()
        return void (view().scrollTop = from)
      }
      return press(`[data-l=${id}] [role=radio]`, id === 'def' ? [0, 2, 3, 1][+i] : +i)
    }
    if (step.includes('data-a=bascule')) return press(`[data-l=${v('data-v')}] [role=switch]`)
    if (step.includes('data-a=applique')) return press('.rg-test .primary')
    if (step.includes('data-a=reveille')) return at === 'main' ? row('essaireveil') : press('.rg-rev .primary')
    if (step.includes('data-a=autre')) return press('.rg-tuiles button', 3)
    if (step.includes('data-a=tout')) return press('.rg-tout')
    if (step.includes('data-a=partager')) return press('.rg-appel button')
    if (step.includes('data-a=accepte')) return press('.rg-dem button')
    if (step.includes('data-a=role')) return press('.rg-gens .rg-sel')
    if (step.includes('data-a=copier')) return press('.rg-code .rg-bts button')
    if (step.includes('data-a=preter')) return void ((lent = true), await show(), rubric('pret'))
    if (step.includes('data-a=ajapp')) return press('[data-l=permises] [aria-haspopup]')
    if (step.includes('data-a=montrer')) return press('.rg-titres .oe')
    if (step.includes('.rg-vids')) return press('.rg-vids [aria-label]', 1)
    if (step.includes('data-v="version') || step.includes('versionapp')) return row(step.includes('versionapp') ? 'versionapp' : 'version')
    if (step.includes('data-v=pc')) return press('.rg-ret button')
    if (step.includes('data-a=teinte')) return press('.rg-teintes button', 1)
    if (step.includes('data-a=badge')) return press('.o-conf button')
    if (step.includes('data-a=droit')) return void ((trusted = false), await show(), rubric('ecrans'))
    if (step.includes('data-a=relais')) return press('.rg-bts button', 1)
    if (step.includes('.rg-cpts')) return press('.rg-cpts li button', 1)
    throw new Error(`geste inconnu : ${step}`)
  }
  const all3 = (e.etapes ?? []).join(' ')
  await document.fonts.ready
  await Promise.all([...document.fonts].map((f) => f.load().catch(() => {})))
  await show()
  await wait(900)
  // Le banc clique à la souris dans les maquettes : pas d'anneau de focus.
  const blur = () => !document.activeElement?.matches('input:not([type=range])') && (document.activeElement as HTMLElement | null)?.blur()
  let before = 'attend'
  for (const step of e.etapes ?? []) {
    const kind = step.split(':')[0]
    if (kind === 'attend') await wait(+step.slice(7))
    else {
      if (before !== 'attend') await wait(500)
      await play(step)
      flushSync()
    }
    before = kind
  }
  if (move) {
    await wait(e.repos ?? 900)
    await wait(17 - (performance.now() % 17))
    await play(move.geste)
    addEventListener('focusin', blur)
    blur()
  } else {
    // Le banc attend encore 1,2 s après l'annonce.
    await wait(Math.max(50, (e.repos ?? 1200) - 1200))
    blur()
    ;(field as HTMLInputElement | null)?.focus()
  }
  root.dataset.vitrine = 'prete'
}
