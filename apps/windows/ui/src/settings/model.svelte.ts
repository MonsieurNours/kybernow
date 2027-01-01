// Les réglages d'un ordinateur sur ce PC : une copie de travail, enregistrée à chaque changement, et ce que le cœur
// en déduit (`displays_info`, le même calcul que la session). Aucune règle n'est refaite ici.
import { invoke, listen, isMacStation, pyrowaveOffered, values, type BarPen, type Battery, type Computer, type DisplaysInfo, type MicSettings, type SessionPlan, type Settings, type ThisPc } from '../lib/api'

export type Profile = Settings['profile']
export const PROFILES: Profile[] = ['jeu', 'bureau', 'max', 'auto']
export type Codec = NonNullable<Settings['codec']>
/** Couleurs : un seul choix à trois valeurs, texte net et HDR s'excluent. */
export type Colours = 'standard' | 'sharp' | 'hdr'

export class Room {
  computer: Computer = $state.raw()!
  thisPc: ThisPc | null = $state.raw(null)
  battery: Battery = $state('alleger')
  s: Settings = $state.raw()!
  info: DisplaysInfo | null = $state.raw(null)
  /** Ce que chaque profil demanderait, sans retouche. */
  plans: Partial<Record<Profile, SessionPlan>> = $state.raw({})
  /** Ce PC rejoint l'ordinateur par un câble. */
  wired: boolean | null = $state(null)
  hasMic = $state(false)
  pen: BarPen | null = $state.raw(null)
  /** Un réglage vient d'être enregistré. */
  saved = $state(0)
  /** Choix dessinés dont la fonction n'existe pas encore (`available`) : ils ne quittent pas cette page. */
  drawn = $state({ rate: 'match', direct: false })
  private epoch = $state(0)
  private saving: Promise<unknown> = Promise.resolve()
  private pending = 0
  /** Les réglages gardés par l'app, tels que cette page les a vus en dernier. */
  private kept: Settings
  /** Les mêmes, avant le dernier enregistrement d'ici. */
  private before: Settings | null = null
  private savedAt = 0
  private turn = 0

  constructor(computer: Computer, thisPc: ThisPc | null, battery: Battery) {
    this.computer = computer
    this.thisPc = thisPc
    this.battery = battery
    this.kept = $state.snapshot(computer.settings) as Settings
    this.s = structuredClone(this.kept)
  }

  start() {
    invoke<MicSettings>('mic_settings').then((m) => (this.hasMic = m.devices.length > 0), () => {})
    invoke<BarPen>('pen_texts').then((p) => (this.pen = p), () => {})
    invoke<boolean>('computer_wired', { id: this.computer.id }).then((w) => (this.wired = w), () => {})
    const off = listen<null>('displays', () => this.epoch++)
    return () => void off.then((f) => f())
  }

  /** L'ordinateur a été relu, ou changé ailleurs (barre, raccourcis, icône) : ce qui a changé là-bas suit ici, sinon le
   *  prochain réglage de cette page l'effacerait. Une nouvelle partie avant notre enregistrement ne nous fait pas revenir
   *  en arrière : la suivante dira ce qui vaut. */
  follow(computer: Computer) {
    this.computer = computer
    const now = $state.snapshot(computer.settings) as Settings
    const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null)
    const before = this.pending || Date.now() - this.savedAt < 2000 ? this.before : null
    const keys = [...new Set([...Object.keys(this.kept), ...Object.keys(now)])] as (keyof Settings)[]
    const moved = Object.fromEntries(keys.filter((k) => !same(this.kept[k], now[k]) && !(before && same(before[k], now[k]))).map((k) => [k, now[k]])) as Partial<Settings>
    this.kept = { ...this.kept, ...moved }
    if ((Object.keys(moved) as (keyof Settings)[]).some((k) => !same(this.s[k], now[k]))) this.s = { ...this.s, ...moved }
  }

  /** Revu quand un réglage, un écran ou ce que ce PC décode change ; lu dans un `$effect`. */
  read() {
    void this.epoch
    const id = this.computer.id
    const settings = $state.snapshot(this.s) as Settings
    void this.thisPc
    void this.battery
    const n = ++this.turn
    invoke<DisplaysInfo>('displays_info', { id, settings }).then((i) => n === this.turn && (this.info = i), () => {})
    void Promise.all(
      PROFILES.map(async (profile) => {
        if (profile === 'auto' && !this.auto) return [profile, undefined] as const
        const plain = { ...settings, profile, codec: null, yuv444: null, mbps: null, reliable: null }
        const i = await invoke<DisplaysInfo>('displays_info', { id, settings: plain }).catch(() => null)
        return [profile, i?.plan] as const
      }),
    ).then((l) => n === this.turn && (this.plans = Object.fromEntries(l)))
  }

  save(patch: Partial<Settings>) {
    this.s = { ...this.s, ...patch }
    const settings = $state.snapshot(this.s)
    const change = $state.snapshot(patch)
    this.saved++
    // À la suite, et seulement ce qui change : la barre ou le compte ont pu changer le reste. Refusé (ordinateur retiré entre-temps) : noté, la suite part quand même.
    if (!this.pending) this.before = this.kept
    this.pending++
    this.kept = settings as Settings
    this.saving = this.saving
      .then(() => invoke('save_settings', { id: this.computer.id, change }))
      .catch((e) => console.error('save_settings :', e))
      .finally(() => (this.pending--, (this.savedAt = Date.now())))
  }

  /** Agrandissement (docs/agrandissement.md) : le choix de la personne, sinon la valeur du profil, donnée par le cœur. */
  get upscale() {
    return { on: this.s.upscale ?? this.info?.upscale ?? false, sharpness: this.s.sharpness ?? 40, held: this.s.upscale == null ? (this.info?.upscale_held?.help ?? null) : null }
  }
  get auto() {
    return this.computer.auto ?? null
  }
  get plan() {
    return this.info?.plan ?? null
  }
  get base() {
    return this.plan?.base ?? null
  }
  get mac() {
    return isMacStation(this.computer.info?.os || this.computer.os)
  }
  get windows() {
    return /^windows/i.test(this.computer.info?.os || this.computer.os)
  }
  get codec(): Codec {
    return this.s.codec ?? this.base?.codec ?? 'hevc'
  }
  get reliable() {
    return this.s.reliable ?? this.base?.reliable ?? false
  }
  get mbps() {
    return this.plan?.mbps ?? this.s.mbps ?? 0
  }
  get hdr() {
    return this.info?.hdr ?? null
  }
  get relayed() {
    return !!(this.computer.via_relay || this.computer.away)
  }
  get link(): 'cable' | 'wifi' | 'relay' {
    return this.relayed ? 'relay' : this.wired ? 'cable' : 'wifi'
  }

  // ── Écarts au profil ──────────────────────────────────────────────────────
  /** Combien de choix du profil sont changés à la main. */
  get changed() {
    const s = this.s
    return [s.codec, s.yuv444, s.mbps, s.reliable].filter((x) => x != null).length
  }
  get custom() {
    return this.plan?.custom ?? this.changed > 0
  }

  pick(profile: Profile) {
    this.save({ profile, codec: null, yuv444: null, mbps: null, reliable: null })
  }
  /** « Revenir à {profil} ». */
  back() {
    this.pick(this.s.profile)
  }
  async applyAuto() {
    await this.saving
    this.s = await invoke<Settings>('autotest_apply', { id: this.computer.id, result: $state.snapshot(this.auto) })
    this.saved++
  }

  /** Le test vient d'enregistrer ses réglages. */
  applied(s: Settings) {
    this.s = s
    this.saved++
  }

  // ── Format et couleurs ────────────────────────────────────────────────────
  /** Pourquoi un format est impossible ; rien s'il est possible. */
  why(c: Codec): 'computer' | 'device' | null {
    const pc = this.thisPc
    if (c === 'pyrowave') return !pyrowaveOffered(this.computer.info) ? 'computer' : !pc?.pyrowave ? 'device' : null
    if (c === 'av1') return this.computer.info?.av1 === false ? 'computer' : pc?.av1 ? null : 'device'
    if (c === 'hevc') return pc?.hevc === false ? 'device' : null
    return null
  }
  format(c: Codec | null) {
    const leaving = this.s.codec === 'pyrowave' && c !== 'pyrowave' && this.s.mbps != null
    this.save(leaving ? { codec: c, mbps: Math.min(this.s.mbps!, values.hevc_after_pyrowave_mbps) } : { codec: c })
  }
  /** Le décodage du texte net sur ce PC, avec le format du moment. */
  get sharpWhy(): 'format' | 'device' | null {
    if (this.codec === 'pyrowave') return this.thisPc?.pyrowave ? null : 'device'
    return this.codec !== 'hevc' ? 'format' : this.thisPc?.hevc444 ? null : 'device'
  }
  get colours(): Colours {
    if (this.info?.hdr_on) return 'hdr'
    return (this.s.yuv444 ?? this.base?.yuv444) && !this.sharpWhy ? 'sharp' : 'standard'
  }
  colour(c: Colours) {
    const base = this.base?.yuv444 ?? false
    const sharp = c === 'sharp'
    this.save({ yuv444: sharp === base ? null : sharp, ...(this.hdr?.shown ? { hdr: c === 'hdr' } : {}) })
  }
  transport(reliable: boolean) {
    this.save({ reliable: reliable === (this.base?.reliable ?? false) ? null : reliable })
  }
  /** Taille paire, dans les limites de l'écran virtuel (7680 × 4320, 24 à 240 Hz). */
  size(patch: Partial<NonNullable<Settings['custom']>>) {
    const c = { ...(this.s.custom ?? { width: this.thisPc?.width ?? 1920, height: this.thisPc?.height ?? 1080, refresh: this.thisPc?.refresh ?? 60 }), ...patch }
    c.width = Math.min(7680, Math.max(640, c.width || 1920)) & ~1
    c.height = Math.min(4320, Math.max(360, c.height || 1080)) & ~1
    c.refresh = Math.min(240, Math.max(24, c.refresh || 60))
    this.save({ custom: c })
  }
}

// ── Le curseur du débit : une échelle où chaque doublement prend la même place ──
export const topRate = (c: Codec) => (c === 'pyrowave' ? values.manual_mbps.max_pyrowave : values.manual_mbps.max)
export const toSlider = (mbps: number, top: number) => Math.round((Math.log(Math.max(5, mbps) / 5) / Math.log(top / 5)) * 1000)
export const fromSlider = (p: number, top: number) => Math.max(5, Math.round((5 * (top / 5) ** (p / 1000)) / 5) * 5)

/**
 * « Ce que ça change » : des rangs de 1 à 5, un ordre entre les choix, jamais une mesure
 * (docs/refonte-0.90/REGLAGES.md).
 */
export function ranks(p: { width: number; height: number; refresh: number; mbps: number }, codec: Codec, sharp: boolean, reliable: boolean, screen: { width: number; height: number }, holds: number | null, link: 'cable' | 'wifi' | 'relay') {
  const bits = ((p.mbps * 1e6) / (p.width * p.height * p.refresh)) * { hevc: 1, h264: 0.65, av1: 1.25, pyrowave: 0.45 }[codec]
  let net = bits < 0.018 ? 1 : bits < 0.06 ? 2 : bits < 0.3 ? 4 : 5
  if (!sharp && net === 5) net = 4
  if (!sharp && net === 4 && bits < 0.17) net = 3
  if (sharp && net === 4) net = 5
  if (p.width * p.height < screen.width * screen.height * 0.8) net = Math.max(1, net - 1)
  const over = (holds != null && p.mbps > holds) || (holds == null && codec === 'pyrowave' && link !== 'cable')
  let delay = codec === 'pyrowave' ? 1 : 2
  let words = delay - 1
  if (reliable) [delay, words] = [4, 3]
  else if (p.refresh <= 60) [delay, words] = p.refresh <= 30 ? [4, 5] : [3, 2]
  if (over) [delay, words] = [5, 4]
  return { net, delay, words, rate: p.mbps <= 40 ? 0 : p.mbps <= 120 ? 1 : p.mbps <= 300 ? 2 : 3, over }
}
