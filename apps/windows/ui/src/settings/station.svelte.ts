// Les réglages de l'ordinateur, vus d'ici : ce que sa Station ouvre à cet appareil (docs/droits.md). Une rubrique que
// la Station ne donne pas n'existe pas : elle ne se montre pas. Les refus viennent d'elle, déjà écrits.
import { invoke } from '../lib/api'

export type Rights = { kind: string; text: string; restart: boolean; update: boolean; startup_off: string }
export type Launch = { kind: string; target: string; name: string; icon?: string | null; close_at_end: boolean; can_close?: boolean; skip_desktop: boolean }
export type AppRef = { kind: string; target: string; name: string; icon?: string | null }
export type LaunchDevice = { id: string; name: string; kind: string | null; launch: Launch | null }
export type Friend = { id: string; name: string; enabled: boolean; slots: { days: number[]; start: string; end: string }[]; last_used?: number | null }
export type Video = { name: string; size: number; modified: number | null; duration_ms: number | null; in_progress: boolean }
export type TitleSetting = { id: string; name: string; kind: string; source: string; image: string | null; favourite: boolean; shown: boolean }
export type Guest = { id: string; name: string; role: string; pending?: boolean; since?: number; app?: string; via?: string }
export type Settings = {
  /** « Accès hors de chez vous » et « Connexion directe » d'Admin ; absents sans relais réglé. */
  away?: { remote_access: boolean; direct?: boolean } | null
  restart_pending?: boolean
  screen?: { trigger: 'apps' | 'all' | 'off'; on_mode_change: 'follow' | 'restore'; hdr: 'auto' | 'never'; hdr_desktop_gamma: '2.2' | 'srgb' | null }
  sound?: { trigger: 'apps' | 'all' | 'off'; channels: string; quality: 'standard' | 'hd' | 'studio' }
  waking?: { others: boolean; by: string | null; computers: { id: string; name: string; allowed: boolean }[] } | null
  awake?: { session: boolean } | null
  /** Sessions inactives : au bout de combien de minutes, parmi quoi. Absent : Station d'avant. */
  idle?: { minutes: number; choices: number[] } | null
  startup?: { with_computer: boolean } | null
  titles?: { show: boolean; guests: 'none' | 'favourites' | 'home'; titles?: TitleSetting[]; list?: TitleSetting[] } | null
  share?: { enabled: boolean; open: boolean }
  lend?: { available: boolean; enabled: boolean; steam: boolean; apps: Launch[]; host_name: string | null; duration?: number | null }
  recordings?: { allowed: boolean; keep_days: number; folder: string; custom_folder: boolean } | null
  update?: { current: string; channel: 'stable' | 'beta'; latest: string | null; available: boolean; installable: boolean; requires_setup: boolean; installing: boolean }
}
/** Ce que l'ami trouve dans un prêt : Steam s'il est permis (`steam`), puis les apps choisies. */
export const allowed = (l: Settings['lend'] | null) => [...(l?.steam ? [{ kind: 'steam', target: '', name: 'Steam' }] : []), ...(l?.apps ?? [])]
type Refusal = { kind: string; text: string }

/** Ce que chaque ordinateur a dit en dernier : hors ligne, ses pages se relisent, grisées. Le temps de l'app seulement. */
const seen = new Map<string, Settings>()
export const lastSeen = (id: string) => seen.get(id) ?? null
/** Et ce qu'il ouvrait à cet appareil. */
const opened = new Map<string, Rights>()
export const lastRights = (id: string) => opened.get(id) ?? null

export class StationSettings {
  rights: Rights | null = $state.raw(null)
  all: Settings | null = $state.raw(null)
  /** Le dernier refus, tel que la Station l'a écrit. */
  error = $state('')
  /** Un changement accepté. */
  saved = $state(0)
  /** À confirmer : la phrase, et ce qui part si l'on accepte. */
  confirm: { text: string; run: () => void } | null = $state.raw(null)
  // Lus seulement quand leur rubrique s'ouvre.
  apps: AppRef[] = $state.raw([])
  devices: LaunchDevice[] = $state.raw([])
  friends: Friend[] = $state.raw([])
  videos: { files: Video[]; free: number | null } | null = $state.raw(null)
  titles: TitleSetting[] = $state.raw([])
  share: { open: boolean; code?: string; link?: string; web?: string | null; guests?: Guest[]; guests_speak?: boolean } | null = $state.raw(null)

  constructor(readonly id: string) {
    this.all = seen.get(id) ?? null
  }

  /** Ouvertes, ou à lire seulement pendant un prêt. */
  get readable() {
    return this.rights?.kind === 'open' || this.rights?.kind === 'lent'
  }

  /** Les changements partent un par un, dans l'ordre des gestes : deux réglages rapprochés arrivent tous les deux. */
  private queue: Promise<unknown> = Promise.resolve()
  private waiting = 0
  private failed = ''
  /** Un changement de la file a été refusé : sa raison reste, et tout se relit quand elle est vide. */
  private refused = false
  private call<T>(method: string, path: string, body: unknown = null): Promise<T | null> {
    if (method === 'GET') return this.send<T>(method, path, body)
    if (!this.waiting++) this.refused = false
    const sent = this.queue.then(() => this.send<T>(method, path, body))
    this.queue = sent.finally(() => this.waiting--)
    return sent
  }
  private async send<T>(method: string, path: string, body: unknown): Promise<T | null> {
    try {
      const v = await invoke<T>('computer_call', { id: this.id, method, path, body })
      // La relecture qui suit un refus n'efface pas sa raison.
      if (method === 'GET' ? this.failed === 'GET' : !this.refused) this.error = ''
      if (method === 'PUT') this.saved++
      return v
    } catch (e) {
      this.failed = method
      if (method !== 'GET') this.refused = true
      const r = (typeof e === 'object' && e ? e : { kind: 'other', text: String(e) }) as Refusal
      if (r.kind === 'confirm') this.confirm = { text: r.text, run: () => void this.put(path, { ...(body as object), confirm: true }) }
      else this.error = r.text
      // Le droit a changé : tout se relit.
      if (['not_trusted', 'no_right', 'station_too_old', 'lent'].includes(r.kind)) void this.read()
      return null
    }
  }

  private reading = 0
  /** Les droits et les réglages, relus. Un changement parti entre-temps passe avant ce qui a été lu. */
  async read() {
    const n = ++this.reading
    const rights = await invoke<Rights>('computer_rights', { id: this.id }).catch(() => null)
    if (n !== this.reading) return
    this.rights = rights
    // Éteint, l'ordinateur n'a rien répondu (`kind` vide) : ce que l'on savait de lui reste.
    if (rights?.kind) opened.set(this.id, rights)
    if (!this.readable) return
    await this.queue
    const all = await this.call<Settings>('GET', '')
    if (all && n === this.reading && !this.waiting) this.keep(all)
  }
  private keep(all: Settings) {
    seen.set(this.id, (this.all = all))
  }
  /** Seuls les champs donnés changent ; la réponse dit ce qui vaut maintenant. */
  async put(path: string, body: object) {
    const part = this.all?.[path as keyof Settings]
    // Montré tout de suite ; la réponse, ou une relecture après un refus, dit ce qui vaut.
    if (this.all && part && typeof part === 'object') this.all = { ...this.all, [path]: { ...part, ...body } }
    const v = await this.call<Settings>('PUT', path, body)
    if (this.waiting) return
    // Un refus, même au milieu de la file : ce qui était montré d'avance ne vaut plus.
    if (!v || this.refused) return void this.read()
    const known = this.all && (Object.fromEntries(Object.entries(v).filter(([k]) => k in this.all!)) as Settings)
    if (known && Object.keys(known).length) this.keep({ ...this.all, ...known })
    else void this.read()
  }

  async readApps() {
    const [a, d, t] = await Promise.all([
      this.call<{ suggestions: AppRef[]; apps: AppRef[] }>('GET', 'apps'),
      this.call<{ devices: LaunchDevice[] }>('GET', 'apps/devices'),
      this.all?.titles ? this.call<{ titles?: TitleSetting[]; list?: TitleSetting[] }>('GET', 'titles') : null,
    ])
    if (a) this.apps = [...a.suggestions, ...a.apps]
    if (d) this.devices = d.devices
    if (t) this.titles = t.titles ?? t.list ?? []
  }
  async launch(device: string, launch: Omit<Launch, 'name'> | null) {
    if (await this.call('PUT', `apps/devices/${encodeURIComponent(device)}`, { launch: launch && { kind: launch.kind, target: launch.target, close_at_end: launch.close_at_end, skip_desktop: launch.skip_desktop } })) {
      const d = await this.call<{ devices: LaunchDevice[] }>('GET', 'apps/devices')
      if (d) this.devices = d.devices
    }
  }
  async title(t: TitleSetting, patch: { favourite?: boolean; shown?: boolean }) {
    if (await this.call('PUT', `titles/${encodeURIComponent(t.id)}`, patch)) this.titles = this.titles.map((x) => (x.id === t.id ? { ...x, ...patch } : x))
  }
  async readFriends() {
    const f = await this.call<{ friends: Friend[] }>('GET', 'lend/friends')
    if (f) this.friends = f.friends
  }
  async slots(friend: string, slots: Friend['slots']) {
    if (await this.call('PUT', `lend/friends/${encodeURIComponent(friend)}`, { slots })) this.friends = this.friends.map((f) => (f.id === friend ? { ...f, slots } : f))
  }
  async readVideos() {
    this.videos = (await this.call<{ files: Video[]; free: number | null }>('GET', 'recordings')) ?? this.videos
  }
  async removeVideo(name: string) {
    if (await this.call('DELETE', `recordings/files/${encodeURIComponent(name)}`)) this.videos = this.videos && { ...this.videos, files: this.videos.files.filter((f) => f.name !== name) }
  }
  async readShare() {
    this.share = await this.call('GET', 'share')
  }
  async shareCall(method: 'PUT' | 'POST' | 'DELETE', path: string, body: object | null = null) {
    this.share = (await this.call<NonNullable<StationSettings['share']>>(method, path, body)) ?? this.share
  }
  /** « Essayer 15 s », « Rallumer mes écrans ». */
  act = (path: string) => this.call<{ ok: boolean; seconds?: number }>('POST', path)
}
