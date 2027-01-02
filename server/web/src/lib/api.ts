// Client de l'API kyber-admin.

import { send, WORK_MS } from './http'
import { t } from './i18n/index.svelte'
import type { RecordingState } from './recording'

export interface Choice {
  value: string
  label: string
  hint: string
}

export type Kind =
  | { type: 'bool' }
  | { type: 'int'; min: number; max: number }
  | { type: 'enum'; options: Choice[] }

export interface Field {
  id: string
  group: string
  kind: Kind
  default: unknown
  label: string
  help: string
  details: string
  advice: string
  caution?: string
  unit?: string
}

export interface Group {
  id: string
  label: string
  help: string
}

export interface FieldValue {
  id: string
  value: unknown
  explicit: boolean
}

export interface User {
  username: string
  insecure_default: boolean
  /** Appareil appairé par code dont c'est l'accès propre. */
  device: string | null
}

export type ServiceState = 'running' | 'stopped' | 'starting' | 'stopping' | 'not_installed' | 'unknown'

export type GpuVendor = 'nvidia' | 'amd' | 'intel' | 'apple'

export interface GpuDevice {
  name: string
  vendor: GpuVendor
  driver?: string
  /** Un flux de Kyber est encodé par cette carte (toutes marques). */
  encoding: boolean
  gpu_utilization?: number
  encoder_utilization?: number
  decoder_utilization?: number
  /** NVIDIA seulement (NVML), comme les champs suivants. */
  encoder_sessions?: number
  encoder_fps?: number
  encoder_latency_us?: number
  temperature_c?: number
  memory_used_mb?: number
  memory_total_mb?: number
  power_w?: number
  pstate?: number
}

export interface ModeInfo {
  width: number
  height: number
  refresh: number
}

export type LaunchKind = 'app' | 'uri' | 'path'

/** App ouverte sur l'ordinateur au début de chaque session d'un appareil. */
export interface Launch {
  kind: LaunchKind
  /** Identifiant d'application Windows, adresse (`steam://…`) ou exécutable. */
  target: string
  name: string
  /** Fichier d'icône du catalogue (`/api/apps/icon/<nom>`). */
  icon?: string | null
  exe?: string | null
  /** Adresse qui ferme l'app (`steam://close/bigpicture`). */
  close?: string | null
  close_at_end: boolean
  skip_desktop: boolean
}

/** L'app sait-elle se fermer proprement à la fin de la session ? (Même règle que le serveur.) */
export function canCloseLaunch(l: Launch): boolean {
  return !!l.close || !!l.exe || l.kind !== 'uri'
}

export interface AppEntry {
  id: string
  name: string
  icon?: string | null
  exe?: string | null
}

export interface Suggestion {
  id: string
  name: string
  kind: LaunchKind
  target: string
  close?: string | null
  exe?: string | null
  icon?: string | null
}

export interface AppRoot {
  /** `programs`, `programs86`, `desktop`, `userPrograms` */
  id: string
  path: string
}

export interface Catalogue {
  refreshed_at: number
  user: string | null
  apps: AppEntry[]
  suggestions: Suggestion[]
  roots: AppRoot[]
  error?: string | null
}

export interface BrowseEntry {
  name: string
  path: string
}

export interface Browse {
  roots?: AppRoot[]
  path?: string
  root?: string
  parent?: string | null
  folders?: BrowseEntry[]
  files?: BrowseEntry[]
}

export interface Device {
  id: string
  name: string
  kind: string
  os: string | null
  app: string | null
  user: string
  first_seen: number
  last_seen: number
  sessions: number
  last_mode: ModeInfo | null
  latency_ms: number | null
  /** `user` est le compte propre de l'appareil (appairage par code). */
  own_account: boolean
  /** App ouverte au début de ses sessions, si réglée. */
  launch?: Launch | null
}

/** Accès d'un appareil que Kyber en marche ne connaît pas encore (il redémarre dès qu'il est libre). */
export interface PendingAccess {
  account: string
  device: string
  /** Vrai : accès donné ; faux : accès retiré. */
  grant: boolean
}

/** Une app d'avant la 0.90 a demandé l'accès par code : elle est à mettre à jour. */
export interface OldApp {
  id: string
  name: string
}

/** Un appareil sans compte demande l'accès avec le code qu'il affiche. */
export interface PairRequest {
  id: string
  code: string
  name: string
  kind: string
  os: string | null
  app: string | null
  address: string
  expires_at: number
}

export interface LiveSession {
  device_id: string
  name: string
  kind: string
  user: string
  started_at: number
  mode: ModeInfo | null
  /** Modes des écrans d'une session à plusieurs écrans (le principal en premier). */
  screens?: ModeInfo[]
  profile: string | null
  latency_ms: number | null
  end_requested: boolean
}

export interface LastSession {
  device_id: string
  name: string
  started_at: number
  ended_at: number
}

export interface ActivityEvent {
  at: number
  kind: 'info' | 'warn'
  text: string
  /** Le message d'origine (`events.connected`…) et ses valeurs ; absents d'un événement d'avant la 0.3.0. */
  key?: string
  params?: Record<string, string | number>
  /** Une précision sous la phrase. */
  detail?: string
}

export interface Status {
  hostname?: string
  os?: string | null
  lan_ip?: string
  admin_version: string
  /** La version de Kyber, quand Admin la donne (sinon `KYBER_VERSION`, celle livrée avec la Station). */
  kyber_version?: string
  kyber_dir: string
  config_path: string
  config_found: boolean
  service: { state: ServiceState; simulated: boolean }
  controller: { port: number; reachable: boolean }
  restart_pending: boolean
  pending_access: PendingAccess[]
  gpu: { driver?: string; devices: GpuDevice[] } | null
  activity: { live: LiveSession | null; last: LastSession | null }
  update_available: string | null
  pair_requests: PairRequest[]
  pair_old_apps?: OldApp[]
  /** Appareils ajoutés avant les rôles, à décider (page Accès). */
  rights_review?: number
  rights_notice?: 'damaged' | 'unread' | null
  /** Cartes réseau pour le réveil par le réseau, Ethernet d'abord (absent avant la 0.5.0). */
  wake?: WakeCard[]
  /** Partage en cours (KyberNow Share), qu'il vienne d'un appareil ou du PC (absent avant la 0.8.0). */
  share?: ShareView | null
  /** Faux si le partage est coupé (`network.multi_client`) ; absent avant la 0.8.0. */
  share_enabled?: boolean
  /** Prêt de l'ordinateur (docs/pret.md, « L'hôte ») : la vue du prêt ; absente avant la 0.9.0. */
  lend?: LendView | null
}

/** Compte Steam d'un prêt : celui de l'ami (« Son compte Steam ») ou celui de l'hôte (« Votre compte Steam »). */
export type LendSteam = 'friend' | 'host'

/** Celui qui a l'ordinateur (docs/pret.md, « L'hôte »). */
export interface LendBorrower {
  name: string
  /** Venu avec un code, son compte d'ami, ou son créneau. */
  kind: 'code' | 'friend' | 'slot'
  /** Son app : `mac`, `windows`, `linux`, `ios`, `tvos`, `android`, `webos` ou `web`. */
  app: string
  via: 'lan' | 'relay'
  since: number
  /** Fin prévue (durée du code, fin du créneau), en secondes Unix ; `null` : « Jusqu'à ce que je reprenne ». */
  until: number | null
  steam: LendSteam
  /** Son image arrive (faux : fenêtre fermée ou réseau perdu, il a 15 min pour revenir). */
  connected: boolean
  /** Son image n'a pas démarré dans son navigateur : la raison qu'il a donnée, jusqu'à ce qu'elle parte. */
  image_error?: string | null
}

/**
 * Préavis en cours : reprise par l'hôte (`taken_back`), fin prévue (`time_up`), fin du créneau
 * (`slot_end`), ou créneau d'un ami qui commence (`slot_start`, côté hôte). `at` : l'heure de la fin.
 */
export interface LendNotice {
  reason: 'taken_back' | 'time_up' | 'slot_end' | 'slot_start'
  at: number
  /** Prénom de l'ami du créneau qui commence (`slot_start`), s'il n'est pas encore `borrower`. */
  name?: string
}

/** Un ami attend l'accord de l'hôte (ordinateur utilisé). */
export interface LendRequest {
  id: string
  name: string
  kind: 'code' | 'friend'
  app: string
  via: 'lan' | 'relay'
  since: number
  /** Le compte Steam proposé (celui du code, ou du compte d'ami). */
  steam?: LendSteam
  /**
   * Son créneau commence pendant que l'ordinateur est utilisé : il lui est prêté dans 2 min sans
   * attendre de réponse (« Créneau de Léa : l'ordinateur lui est prêté dans 2 min. »).
   */
  slot?: boolean
}

/** Code pour une séance (docs/pret.md, « Trois façons de prêter »). */
export interface LendCode {
  code: string
  /** `kybernow://join?…` : pour les apps (QR code). */
  link: string
  /** Le client web (`/link/?join=…`), lien du relais quand il est joint : « Copier le lien ». */
  web: string
  duration: LendDuration
  steam: LendSteam
  /** Le code ne sert plus après cette heure (24 h). */
  expires: number
  /** Le relais, comme pour le partage (lien du relais en préparation) ; absent : pas de relais. */
  relay?: { state: 'connecting' | 'joined' | 'unreachable' } | null
}

/** La vue du prêt (`GET /api/lend`, signe de vie de l'hôte, `/api/status`). */
export interface LendView {
  enabled: boolean
  state: 'free' | 'preparing' | 'lent' | 'ending'
  borrower: LendBorrower | null
  notice: LendNotice | null
  requests: LendRequest[]
  code: LendCode | null
  /** Nom de l'ordinateur. */
  computer?: string
  /** Prénom de l'hôte (le nom du compte Windows de la session). */
  host?: string
  available?: boolean
  /** « Durée proposée » d'un nouveau code (absente : Station d'avant, 2 heures). */
  proposed_duration?: LendDuration
}

/** Durées d'un code pour une séance, en secondes (`null` : « Jusqu'à ce que je reprenne »). */
export type LendDuration = 3600 | 7200 | 14400 | null

/** Ce que sait faire le panneau du prêt : mêmes routes pour Admin et le client web côté hôte. */
export interface LendOps {
  view(): Promise<LendView>
  code(duration: LendDuration, steam: LendSteam): Promise<LendView>
  cancelCode(): Promise<LendView>
  answer(id: string, accept: boolean, steam: LendSteam): Promise<LendView>
  takeBack(now: boolean): Promise<LendView>
}

/** Réglages du prêt (`GET`/`PUT /api/lend/settings`, Admin seulement). */
export interface LendSettings {
  enabled: boolean
  /** Apps permises, choisies dans le catalogue (même forme que l'app au début d'une session). */
  apps: Launch[]
  /** Steam (en Big Picture) permis. */
  steam: boolean
  /** Steam est installé sur l'ordinateur. */
  steam_found?: boolean
  /** « Votre prénom » (vide : `host_default`). */
  host_name?: string
  /** Ce que lisent les amis sans « Votre prénom » : le prénom du compte Windows, sinon le nom de l'ordinateur. */
  host_default?: string
  /** « Durée proposée » d'un nouveau code. */
  duration?: LendDuration
}

/** « Titres que voient les invités ». */
export type TitlesGuests = 'none' | 'favourites' | 'home'

/** Un jeu ou une app de l'ordinateur (docs/titres.md) ; `image` : `/api/titles/image/<nom>`. */
export interface HomeTitle {
  id: string
  name: string
  kind: 'game' | 'app'
  source: string
  image: string | null
  favourite: boolean
  shown: boolean
}

/** Jeux et apps à l'accueil (`/api/computer/titles`) ; `reading` : la Station lit ses bibliothèques pour la première fois. */
export interface TitlesSettings {
  show: boolean
  guests: TitlesGuests
  found: number
  shown: number
  reading: boolean
  /** Titres laissés de côté parce qu'il y en a trop. */
  cut: number
  /** Station Mac : bibliothèques sur un disque externe, lues seulement après « Relire la liste ». */
  left_out: number
  titles: HomeTitle[]
}

/** Un autre ordinateur, présenté à celui-ci pour qu'ils se réveillent (docs/reveil.md). */
export interface WakingComputer {
  id: string
  name: string
  /** « {name} peut être réveillé d'ici ». */
  allowed: boolean
  /** En ligne ou non : absent, une Station ne sonde pas un ordinateur qui dort (docs/reveil.md). */
  online?: boolean
  /** Il a dit à cet ordinateur comment le réveiller. */
  from_here: boolean
  /** Il peut réveiller cet ordinateur ; sinon, pourquoi (`code`). */
  wakes_this: boolean
  code: string | null
}

export interface Waking {
  others: boolean
  /** « Réveillé par… » ; `null` : Auto. */
  by: string | null
  computers: WakingComputer[]
  /** « Oublier » : ils ne reviennent que si on le demande. */
  forgotten: { id: string; name: string }[]
  /** La dernière demande partie d'ici ; `back_after` : revenu en ligne après ce temps (secondes). */
  last: { id: string; name: string; by: string; at: number; back_after: number | null } | null
}

/** Réglages de l'ordinateur que Link règle aussi (`GET /api/computer`, docs/droits.md) : ceux de la page « Système ». */
export interface ComputerSettings {
  /** « Rester éveillé pendant une session ». */
  awake: { session: boolean }
  /** « Sessions inactives » : 0 (jamais), 15, 30 ou 60 minutes. */
  idle: { minutes: number; choices: number[] }
  /** « Démarrer la Station avec l'ordinateur », tel que le système le dit ; `null` s'il ne le dit pas. */
  startup: { with_computer: boolean } | null
  /** Le réveil entre ordinateurs ; `null` : pas possible ici (Admin sans certificat). */
  waking: Waking | null
  /** Le pilote des manettes (vraie DualSense) ; absent d'une Station qui n'en a qu'un. */
  pads?: { driver: 'dualsense' | 'installing' | 'legacy'; set?: (driver: 'dualsense' | 'legacy') => void }
}

/** Un prêt fini (`GET /api/lend/history`, le plus récent d'abord, 20 au plus). */
export interface LendPast {
  name: string
  kind: 'code' | 'friend' | 'slot'
  /** Le compte d'ami (absent pour un code). */
  friend?: string
  app: string
  since: number
  end: number
  reason: 'left' | 'taken_back' | 'time_up' | 'slot_end' | 'idle' | 'stopped'
}

/** Un créneau : jours (1 = lundi … 7 = dimanche), heures locales du PC, `end` après `start`. */
export interface LendSlot {
  days: number[]
  start: string
  end: string
}

/** Un compte d'ami (jamais de mot de passe). */
export interface LendFriend {
  id: string
  name: string
  login: string
  steam: LendSteam
  slots: LendSlot[]
  enabled: boolean
  last_used: number | null
}

/** Ce qu'on envoie pour créer ou changer un compte d'ami (`password` absent : inchangé). */
export interface LendFriendInput {
  name: string
  login: string
  password?: string
  steam: LendSteam
  slots: LendSlot[]
  enabled: boolean
}

/** Droits d'un invité : il regarde, il joue (ses manettes), ou il a aussi le clavier et la souris. */
export type ShareRole = 'spectator' | 'player' | 'kbm' | 'player_kbm'

export interface ShareGuest {
  id: string
  name: string
  /** App qui a rejoint : `mac`, `windows`, `linux`, `ios`, `tvos`, `android`, `webos` ou `web`. */
  app: string
  device: string
  role: ShareRole
  since: number
  last_beat: number
  /** Son image (correctif Kyber 0020) ; absente d'une Station qui ne la connaît pas. */
  image?: GuestImage | null
  /**
   * Une demande venue par le relais, pas encore acceptée (docs/relais.md, « Partage ») : spectatrice,
   * `since` est l'heure de la demande ; elle ne compte pas dans les invités.
   */
  pending?: boolean
  /** Par où l'invité est venu : le réseau (`lan`) ou le relais (`relay`, « hors de chez vous »). */
  via?: 'lan' | 'relay'
}

/** « Qualité de l'image » d'un invité (docs/kybernow-share.md, « L'image d'un invité »). */
export type ShareQuality = 'auto' | 'host' | '2160p60' | '1080p60' | '720p30'

/**
 * L'image d'un invité (`image` de son signe de vie, réponse de `POST /api/share/quality`,
 * `guests[].image` de la vue de l'hôte) : la qualité demandée, puis ce que Kyber en a fait, `null`
 * tant qu'il ne le sait pas. `reason` : `asked` (ce qui est demandé), `capped` (bornée par l'image de
 * l'hôte), `limit` (pas d'image de plus : la plus proche, plus légère), `lag` (allégée pour suivre).
 */
export interface GuestImage {
  quality: ShareQuality
  width: number | null
  height: number | null
  fps: number | null
  codec: string | null
  follows_host: boolean | null
  reason: 'asked' | 'capped' | 'limit' | 'lag' | null
}

/** Un partage ouvert (KyberNow Share, docs/kybernow-share.md). */
export interface ShareView {
  open: true
  /** Depuis la session d'un appareil (`host`), ou depuis le PC lui-même (`local`). */
  origin: 'host' | 'local'
  /** Nom de l'appareil hôte, ou nom de l'ordinateur. */
  host: string
  /** Six chiffres. */
  code: string
  /** `kybernow://join?…` : pour les apps (QR code). */
  link: string
  /** Adresse du client web en invité : pour un navigateur (« Copier le lien ») ; le lien du relais quand il est joint. */
  web: string
  /** Adresse du client web sur le réseau, même quand `web` est le lien du relais. */
  web_local?: string
  /** Le relais du partage : `null` (pas de relais réglé), joint ou injoignable (absent avant le relais). */
  relay?: { state: 'connecting' | 'joined' | 'unreachable' } | null
  display: { id: number; index: number; label: string; width: number; height: number; refresh: number }
  guests: ShareGuest[]
  max_guests: number
  opened_at: number
  /**
   * Ouvert pour regarder (droit « Regarder » d'un compte KyberNow, docs/comptes.md) : le prénom de qui
   * l'a fait ouvrir ; pas de code à montrer (il ne fait entrer personne), il se ferme quand son dernier
   * invité part. `null` (ou absent avant la 0.10) : un partage ordinaire.
   */
  watch?: string | null
  /** « Laisser les invités parler » (docs/micro.md) : leur micro arrive sur l'ordinateur. Absent avant la Station du micro. */
  guests_speak?: boolean
}

/** Un écran physique du PC, à partager (`GET /api/local/displays`, l'écran principal d'abord). */
export interface LocalDisplay {
  id: number
  /** `\\.\DISPLAY1` */
  name: string
  index: number
  /** « Écran 1 », dans la langue de la requête. */
  label: string
  width: number
  height: number
  refresh: number
  primary: boolean
  x: number
  y: number
}

/** Les invités entrés : une demande venue par le relais n'en est pas un tant qu'elle n'est pas acceptée. */
export function joinedGuests(view: ShareView | null | undefined): ShareGuest[] {
  return view?.guests.filter((g) => !g.pending) ?? []
}

/** Les demandes venues par le relais, en attente de l'accord de l'hôte. */
export function shareRequests(view: ShareView | null | undefined): ShareGuest[] {
  return view?.guests.filter((g) => g.pending) ?? []
}

/**
 * Ce que le panneau de partage sait faire : les routes du PC (`/api/local/share…`,
 * Admin) ou celles de l'hôte (`/api/share…`, client web).
 */
/** Le micro virtuel de la Station (`GET /api/micro`, docs/micro.md). */
export type MicroStatus =
  | { state: 'ready'; device: string }
  | { state: 'missing'; reason: string; installable: boolean }
  | { state: 'unsupported'; reason: string }

export interface ShareOps {
  code(): Promise<ShareView>
  role(id: string, role: ShareRole): Promise<ShareView>
  remove(id: string): Promise<ShareView>
  /** Accepte ou refuse une demande venue par le relais. */
  accept(id: string): Promise<ShareView>
  refuse(id: string): Promise<ShareView>
  stop(): Promise<unknown>
  /** « Laisser les invités parler » (docs/micro.md) ; absent : pas d'interrupteur. */
  speak?(on: boolean): Promise<ShareView>
}

/**
 * Le relais de KyberNow (`GET /api/relay`, docs/relais.md, « Admin ») : l'adresse du relais (vide :
 * pas de relais), « Accès hors de chez vous », l'identifiant de la Station, l'état de la connexion
 * (`reason` dans la langue d'Admin), le blocage après trop d'essais et les sessions par le relais.
 */
export interface RelayStatus {
  server: string
  remote_access: boolean
  id: string
  state: 'off' | 'connecting' | 'joined' | 'unreachable'
  reason: string | null
  transport: 'quic' | 'tcp' | null
  /** Accès par le relais bloqué jusqu'à cette heure (secondes Unix), après trop d'essais. */
  locked_until: number | null
  sessions: { device: string; since: number }[]
  /** « Admin à distance » (docs/comptes.md, « Admin depuis KyberNow Share »). */
  remote_admin?: boolean
  /** Rattachée à un compte KyberNow qui accepte les comptes : l'interrupteur peut servir. */
  remote_admin_ready?: boolean
  /** Qui a Admin ouvert à distance en ce moment. */
  remote_admin_sessions?: string[]
  /** Navigateur chiffré de bout en bout (docs/relais.md) : le certificat de la Station pour `<id>.<zone>`. */
  remote_tls?: {
    state: 'off' | 'pending' | 'ready' | 'error' | 'unsupported' | 'lost'
    name: string | null
    until: number | null
    reason: string | null
    /** Un certificat que la Station n'a pas demandé existe pour son nom : « Admin à distance » suspendu. */
    foreign: boolean
    /** La Station a déjà été de bout en bout avec ce relais : plus rien en clair. */
    e2e: boolean
  }
  /** « Connexion directe » : absent d'une Station qui ne la propose pas. */
  direct?: boolean
  /** Cette page est ouverte à distance, par le relais. */
  via_relay?: boolean
  /** Clés d'Admin à distance (Admin 0.11.8, STWIN-17 ; absent d'un Admin plus ancien) : `added`, `used` en secondes
   * Unix ; `current` faux : une clé d'un ancien relais. */
  remote_keys?: { id: string; name: string; added: number; used: number | null; current: boolean; detached?: boolean; person?: string | null }[]
  /** L'écran dans un navigateur (docs/ouvrir-dans-le-navigateur.md). `keys` : les clés d'écran, et toutes celles qui
   * attendent d'être confirmées, ici, avant de servir. `suspended` : pourquoi (`foreign`, `lost`) ; `certificates` : les
   * numéros à montrer avant de reprendre. `browsers` : ceux qui l'ont ouvert. */
  screen?: {
    suspended?: string | null
    certificates?: string[]
    keys: { id: string; name: string; added: number; used?: number | null; current?: boolean; usage: 'admin' | 'screen'; confirmed: boolean; person: string | null; code: string | null }[]
    browsers?: ScreenBrowser[]
  }
}

/** Un navigateur, pour un compte. `blocked` : lui seul ; `account_blocked` : le compte entier, apps comprises. */
export interface ScreenBrowser {
  id: string
  account: string
  person: string
  name: string
  last: number
  blocked: boolean
  account_blocked: boolean
  open: boolean
}

/**
 * Une carte réseau physique en service, pour le réveil par le réseau (`wake` de
 * `/api/status` et de `/api/stream/info`). `armed` : Windows permet à la carte de
 * réveiller l'ordinateur (`null` : inconnu).
 */
export interface WakeCard {
  mac: string
  ipv4: string | null
  broadcast: string | null
  kind: 'ethernet' | 'wifi'
  armed: boolean | null
  name: string
}

export interface LogFile {
  name: string
  size: number
  modified: number
}

export type Trigger = 'off' | 'apps' | 'all'

/** Si le mode de l'écran virtuel change en session : laisser faire ou le remettre. */
export type ModePolicy = 'follow' | 'restore'

/** Vérification du HDR d'un écran virtuel : `GetDesc1` et blanc SDR relus, comparés aux valeurs de l'appareil (5 % près). */
export type HdrCheck = {
  status: 'ok' | 'profile' | 'white' | 'not_hdr' | 'unread'
  wanted: { max: number; full_frame: number; min: number; sdr_white: number }
  seen?: { min: number; max: number; max_full_frame: number } | null
  sdr_white?: number | null
}

/** HDR proposé aux apps (docs/hdr.md) : « Si l'appareil le demande » ou « Jamais ». */
export type HdrSetting = 'auto' | 'never'
export type DesktopGamma = '2.2' | 'srgb'

export interface VdSettings {
  trigger: Trigger
  width: number
  height: number
  refresh: number
  on_mode_change: ModePolicy
  /** Absent d'une Station d'avant le HDR. */
  hdr?: HdrSetting
  /** « Bureau en HDR » : gamma 2.2 (conseillé) ou la courbe sRGB de Windows. */
  hdr_desktop_gamma?: DesktopGamma
}

export interface DisplayStatus {
  supported: boolean
  settings: VdSettings
  driver: { available: boolean; info?: { version: string; watchdog_seconds: number }; error?: string }
  session: null | {
    origin: 'app' | 'auto' | 'test'
    mode: { width: number; height: number; refresh: number }
    /** Écrans virtuels de la session, à leur mode courant et à leur place (le principal en premier). */
    screens?: { width: number; height: number; refresh: number; x: number; y: number; primary?: boolean }[]
    screens_requested?: number
    user: string | null
    started_at: number
    seconds_left: number | null
    applied: { gdi_name?: string; width?: number; height?: number; refresh?: number; disabled_others?: number }
    mode_policy: ModePolicy
    /** HDR en place pour chaque écran, dans l'ordre de la demande. */
    hdr?: boolean[]
    /** Vérification du HDR de chaque écran au début de la session (ce que Windows annonce aux jeux) ; `null` : écran en SDR. */
    hdr_check?: (HdrCheck | null)[]
  }
  /** HDR proposé par cette Station ; sinon pourquoi (`off` : réglé sur « Jamais » ; `windows` : avant Windows 11 24H2 ; `encoder` : x264 ou carte sans 10 bits ; `display` : sans écran virtuel, écran du PC en SDR). */
  hdr?: { available: boolean; reason?: 'off' | 'windows' | 'encoder' | 'display' }
  /** Mode courant de l'écran virtuel et écrans actifs, relus chaque seconde en session. */
  mode: { width: number; height: number; refresh: number } | null
  displays: number | null
  last_error: string | null
}

export type AudioChannels = 'auto' | 'stereo' | '5.1' | '7.1'

export interface AudioSettings {
  trigger: Trigger
  channels: AudioChannels
}

export interface AudioEndpoint {
  id: string
  name: string
  channels: number
}

export interface AudioStatus {
  supported: boolean
  settings: AudioSettings
  devices: { speakers?: AudioEndpoint | null; default?: AudioEndpoint | null; error?: string }
  session: null | { origin: 'app' | 'auto' | 'test'; channels: number; started_at: number }
  last_error: string | null
}

export type UpdateChannel = 'stable' | 'beta'

export interface UpdateStatus {
  current: string
  /** Canal suivi : versions publiées, ou aussi les préversions. */
  channel: UpdateChannel
  latest: string | null
  available: boolean
  /** Préversion GitHub (canal bêta). */
  prerelease: boolean
  notes: string | null
  published: string | null
  page: string | null
  /** Manifeste signé vérifié, compatible avec cet ordinateur. */
  installable: boolean
  /** Pourquoi la version ne s'installe pas depuis la console (signature, canal, version). */
  verify_error: string | null
  /** La version s'installe avec l'installateur (`setup`). */
  requires_setup: boolean
  /** Installateur de la Station listé par le manifeste signé : KyberNow-Station-Setup.exe,
   *  ou KyberNow-Server-Setup.exe pour une version publiée avant le renommage. */
  setup?: string
  /** Version gardée dans les dossiers .prev (retour en arrière possible). */
  rollback: string | null
  checked_seconds_ago: number | null
  error: string | null
  installing: string | null
  /** Dernière installation arrêtée en route, avec la fin de son journal. */
  install_error?: string | null
  /** Échec écrit par l'applicateur : console muette après la mise à jour, version précédente remise. */
  last_failure?: { version: string; message: string; rolled_back: boolean; log: string } | null
  repo: string
}

/** Un appareil ajouté par une invitation (`name`… absents si Admin ne le connaît plus). */
export interface InviteDevice {
  id: string
  name?: string
  kind?: string
  last_seen?: number
}

/** Une invitation (docs/invitations.md) : jamais son mot de passe, montré une seule fois. */
export interface Invite {
  id: string
  name: string
  code: string
  created: number
  expires: number
  devices: InviteDevice[]
  max_devices: number
  last_used: number | null
  /** Lien des apps (`kybernow://join?…&code=…`), avec le relais quand il tient le code. */
  link: string
  relay: { state: 'connecting' | 'joined' | 'unreachable' } | null
}

/** Un droit d'un compte KyberNow sur cet ordinateur (docs/comptes.md). */
export type AccountRight = 'session' | 'lend' | 'share' | 'admin'

/**
 * `GET /api/account` : le compte KyberNow rattaché (docs/comptes.md, « Rattacher une
 * Station »), la clé du relais épinglée et « Accepter les comptes KyberNow ».
 */
export interface AccountView {
  attached: boolean
  relay: string | null
  owner: { kind: 'person' | 'organization'; id: string; name: string; email?: string | null } | null
  keys: { kid: string; fingerprint: string | null }[]
  /** Date du rattachement (secondes). */
  pinned_at: number | null
  accept: boolean
  /** Mode d'essai (`KYBERNOW_ACCOUNT_TEST`) : clé locale, pas de relais. */
  test: boolean
  /** Identifiant de la Station chez le relais. */
  station: string | null
  /** La console du relais (« Gérer dans la console »). */
  console: string | null
  /** Un relais est réglé (« Hors de chez vous ») : « Se connecter » actif. */
  can_attach: boolean
  /** « Se connecter » attend la confirmation dans la console du relais (15 min au plus). */
  attaching: boolean
}

/** Un compte et un appareil entrés par un jeton (`GET /api/account/access`). */
export interface AccountAccess {
  id: string
  account: string
  device: string
  name: string
  email?: string | null
  device_name: string
  rights: AccountRight[]
  first_seen: number
  last_seen: number
  via: 'lan' | 'relay'
  /** Bloqué ici (date), l'appareil ou tout son compte. */
  blocked: number | null
  account_blocked: boolean
  /** Le propriétaire de l'ordinateur. */
  owner: boolean
}

/** Un appareil ou un compte et son rôle (`GET /api/rights`, docs/droits.md). */
export interface RightsSubject {
  id: string
  /** `device` (appairé), `invited`, `install` et `account` (comptes tapés, peut-être partagés), `kybernow`. */
  kind: 'device' | 'invited' | 'install' | 'account' | 'kybernow'
  name: string
  device_kind?: string | null
  account: string
  /** `legacy` : ajouté avant les rôles, comme avant en attendant une décision. */
  role: 'invited' | 'added' | 'legacy' | 'trusted'
  devices: string[]
  changeable: boolean
  /** Compte KyberNow : le droit Administrer, et le code de la clé de l'appareil (absent : app d'avant). */
  admin?: boolean
  code?: string | null
  /** La clé de ce code : elle repart avec la décision, qui vaut pour elle seule. */
  key?: string | null
  /** De confiance, mais l'appareil a prouvé une autre clé depuis. */
  key_changed?: boolean
  can_trust: boolean
  until?: number | null
}

export interface RightsView {
  /** Combien attendent une décision après la mise à jour. */
  review: number
  /** Le registre était abîmé (à lire et à fermer), ou ne se lit pas pour l'instant. */
  notice: 'damaged' | 'unread' | null
  subjects: RightsSubject[]
}

/** Celui qui a donné un accord entre appareils, ou celui à qui il l'a donné ; `null` : la personne devant l'ordinateur. */
export interface NearWho {
  id: string
  name: string
  code: string | null
}

/** `displays` : « Appareils comme écrans » ; `null` si cet ordinateur ne sait pas. */
export interface NearView {
  consents: NearConsent[]
  displays: boolean | null
  /** « Continuer sur un autre appareil » (docs/envoyer.md). */
  sessions: boolean
}

/** `GET /api/near/consents` : ce que les appareils proches ont accepté une fois pour toutes (docs/ecran-en-plus.md). */
export interface NearConsent {
  id: string
  use: 'display' | 'adds' | 'receive' | 'give' | 'live' | 'window'
  never: boolean
  since: number
  giver: NearWho | null
  other: NearWho | null
}

/** `GET /api/invites` : les invitations ouvertes, le maximum, les durées et le relais. */
export interface InvitesView {
  invites: Invite[]
  max: number
  days: number[]
  relay: { set: boolean; remote_access: boolean }
}

/** Une invitation créée, ou son nouveau mot de passe : le mot de passe en clair, seulement ici. */
export interface InviteShown extends InvitesView {
  invite: Invite
  password: string
  /** « Accès hors de chez vous » vient d'être activé (création seulement). */
  remote_access_turned_on?: boolean
}

export interface Pairing {
  link: string
  hostname: string
  address: string
  port: number
  fingerprint: string | null
}

/** Un fichier du dossier des enregistrements (`GET /api/recording`). */
export interface RecordingFile {
  name: string
  size: number
  /** Secondes Unix. */
  modified: number | null
  /** Lue dans le fichier ; `null` pour celui qui s'écrit, ou illisible. */
  duration_ms: number | null
  in_progress: boolean
}

/** La page « Enregistrements » d'Admin (docs/enregistrement.md). */
export interface RecordingView {
  settings: { allowed: boolean; folder: string; custom_folder: boolean; default_folder: string; keep_days: number }
  state: RecordingState
  /** L'appareil qui l'a lancé (`null` : Admin). */
  by: string | null
  /** L'appareil en session, ou `null`. */
  session: string | null
  /** Octets libres dans le dossier. */
  free: number | null
  files: RecordingFile[]
}

export class ApiError extends Error {
  /**
   * `code` : raison stable d'un refus, quand Admin en donne une (`session`, `too_soon`…) ;
   * `retryAfter` : secondes à attendre avant de refaire la demande (429 avec `Retry-After`).
   */
  constructor(public status: number, message: string, public code?: string, public retryAfter?: number, /** Le reste de la réponse (`left`, `seconds`). */ public data?: Record<string, unknown>) {
    super(message)
  }
}

/** Appelé quand une requête renvoie 401 (session expirée). */
let onUnauthorized: () => void = () => {}
export function setUnauthorizedHandler(fn: () => void) {
  onUnauthorized = fn
}

async function request<T>(method: string, path: string, body?: unknown, timeout?: number): Promise<T> {
  const { res, data } = await send(method, path, body, { timeout })
  if (!res.ok) {
    if (res.status === 401 && path !== '/api/login') onUnauthorized()
    throw new ApiError(res.status, data?.error ?? t('common.error', { status: res.status }), typeof data?.code === 'string' ? data.code : undefined, undefined, data ?? undefined)
  }
  return data as T
}

/** La version de Kyber livrée avec les Stations (WEB-27 : un seul endroit, en attendant qu'Admin la donne). */
export const KYBER_VERSION = '0.30'

export const api = {
  session: () =>
    request<{ configured: boolean; authenticated: boolean; setup_code_file: string; hostname?: string | null; platform?: string; kybernow_login?: boolean; remote_admin?: boolean }>(
      'GET',
      '/api/session',
    ),
  setup: (code: string, password: string) => request('POST', '/api/setup', { code, password }),
  login: (password: string) => request('POST', '/api/login', { password }),
  /** « Se connecter avec KyberNow » (comptes, lot 4) : la page de la console du relais à ouvrir, sur le réseau seulement. */
  kybernowLogin: (origin: string, lang: string) => request<{ url: string; expires: number }>('POST', '/api/login/kybernow', { origin, lang }),
  logout: () => request('POST', '/api/logout'),
  changePassword: (current: string, next: string) => request('POST', '/api/password', { current, new: next }),

  /** Relu toutes les trois secondes : une réponse qui tarde compte comme un silence. */
  status: () => request<Status>('GET', '/api/status', undefined, 5000),
  /** Ce que la Station propose aux apps ; ici, si PyroWave est possible et sinon pourquoi. */
  streamInfo: () => request<{ pyrowave?: { available: boolean; reason?: string } }>('GET', '/api/stream/info'),
  schema: () => request<{ groups: Group[]; fields: Field[] }>('GET', '/api/schema'),
  config: () => request<{ values: FieldValue[] }>('GET', '/api/config'),
  updateConfig: (changes: Record<string, unknown>) =>
    request<{ values: FieldValue[]; restart_pending: boolean }>('PUT', '/api/config', { changes }),
  rawConfig: () => request<{ text: string }>('GET', '/api/config/raw'),
  updateRawConfig: (text: string) => request('PUT', '/api/config/raw', { text }),

  users: () => request<{ users: User[] }>('GET', '/api/users'),
  upsertUser: (username: string, password: string) =>
    request<{ users: User[] }>('PUT', `/api/users/${encodeURIComponent(username)}`, { password }),
  deleteUser: (username: string) =>
    request<{ users: User[] }>('DELETE', `/api/users/${encodeURIComponent(username)}`),

  service: (action: 'start' | 'stop' | 'restart') =>
    request<{ state: ServiceState }>('POST', `/api/service/${action}`),

  display: () => request<DisplayStatus>('GET', '/api/display'),
  displaySettings: (settings: VdSettings) => request<DisplayStatus>('PUT', '/api/display/settings', settings),
  displayTest: (mode: { width: number; height: number; refresh: number }, seconds: number) =>
    request<DisplayStatus>('POST', '/api/display/test', { ...mode, seconds }),
  displayStop: () => request<DisplayStatus>('POST', '/api/display/stop'),
  audio: () => request<AudioStatus>('GET', '/api/audio'),
  pairing: () => request<Pairing>('GET', '/api/pairing'),
  update: () => request<UpdateStatus>('GET', '/api/update'),
  updateCheck: () => request<UpdateStatus>('POST', '/api/update/check', undefined, 0),
  updateChannel: (channel: UpdateChannel) => request<UpdateStatus>('PUT', '/api/update', { channel }),
  /** 409 si un appareil est en session, sauf `force`. */
  /** La réponse vient une fois le paquet téléchargé : aussi long que la connexion est lente. L'avis de silence, lui, veille toujours. */
  updateInstall: (force = false) => request<{ ok: boolean; version: string }>('POST', '/api/update/install', force ? { force } : undefined, 0),
  updateRollback: (force = false) => request<{ ok: boolean; version: string }>('POST', '/api/update/rollback', force ? { force } : undefined, 0),
  /** Redémarre la Station entière (Kyber et Admin) : 409 (`code` : `session`) si un appareil est en session, sauf `force`. */
  stationRestart: (force = false) => request<{ ok: boolean }>('POST', '/api/station/restart', force ? { force } : undefined),
  audioSettings: (settings: AudioSettings) => request<AudioStatus>('PUT', '/api/audio/settings', settings),

  devices: () => request<{ devices: Device[] }>('GET', '/api/devices'),
  /** Règle (ou retire, avec `null`) l'app ouverte au début des sessions d'un appareil. */
  setLaunch: (id: string, launch: Launch | null) =>
    request<{ devices: Device[] }>('PUT', `/api/devices/${encodeURIComponent(id)}/launch`, { launch }),
  /** Catalogue des apps de l'ordinateur (lu à la première demande). */
  /** La première lecture parcourt l'ordinateur. */
  apps: () => request<Catalogue>('GET', '/api/apps', undefined, WORK_MS),
  appsRefresh: () => request<Catalogue>('POST', '/api/apps/refresh'),
  appsBrowse: (path?: string) => request<Browse>('GET', `/api/apps/browse${path ? `?path=${encodeURIComponent(path)}` : ''}`),
  appIconUrl: (name: string) => `/api/apps/icon/${encodeURIComponent(name)}`,
  forgetDevice: (id: string) =>
    request<{ devices: Device[]; revoked: boolean; restart_pending: boolean; pending_access: PendingAccess[] }>('DELETE', `/api/devices/${encodeURIComponent(id)}`),
  /** `trust` : appareil de confiance ou non ; sans lui, la Station décide (le premier d'une Station neuve l'est). */
  pairAccept: (id: string, trust?: boolean) =>
    request<{
      username: string
      restarted: boolean
      restart_pending: boolean
      pending_access: PendingAccess[]
      pair_requests: PairRequest[]
      devices: Device[]
    }>(
      'POST',
      `/api/pair/accept/${encodeURIComponent(id)}`,
      trust === undefined ? undefined : { trust },
    ),
  pairRefuse: (id: string) => request<{ pair_requests: PairRequest[] }>('POST', `/api/pair/refuse/${encodeURIComponent(id)}`),
  events: (limit = 50) => request<{ events: ActivityEvent[] }>('GET', `/api/events?limit=${limit}`),
  endSession: () => request<{ ok: boolean; method: 'app' | 'restart' | 'none' }>('POST', '/api/session/end'),
  /** Adresse de l'aperçu de l'écran (JPEG). */
  previewUrl: (width: number, bust: number) => `/api/preview?width=${width}&t=${bust}`,

  logs: () => request<{ files: LogFile[] }>('GET', '/api/logs'),
  logTail: (name: string, lines: number) =>
    request<{ text: string }>('GET', `/api/logs/${encodeURIComponent(name)}?lines=${lines}`),

  // Partage depuis le PC (KyberNow Share) : les routes de l'icône, avec la session d'Admin.
  // Elles gèrent aussi le partage d'un appareil hôte (retirer un invité, arrêter).
  displays: () => request<LocalDisplay[]>('GET', '/api/local/displays'),
  /** Refus : `code` vaut `disabled` (partage coupé), `session` (un appareil est en session) ou `unknown_display`. */
  shareOpen: (display: number) => request<ShareView>('POST', '/api/local/share/open', { display }),
  share: () => request<ShareView | { open: false }>('GET', '/api/local/share'),
  shareCode: () => request<ShareView>('POST', '/api/local/share/code'),
  shareRole: (id: string, role: ShareRole) =>
    request<ShareView>('POST', `/api/local/share/guest/${encodeURIComponent(id)}`, { role }),
  shareRemove: (id: string) => request<ShareView>('DELETE', `/api/local/share/guest/${encodeURIComponent(id)}`),
  /** Une demande venue par le relais : `404` (`unknown_guest`) si elle n'est plus là, `409` (`full`) si les quatre places sont prises. */
  shareAccept: (id: string) => request<ShareView>('POST', `/api/local/share/guest/${encodeURIComponent(id)}/accept`),
  shareRefuse: (id: string) => request<ShareView>('POST', `/api/local/share/guest/${encodeURIComponent(id)}/refuse`),
  shareStop: () => request<{ open: false }>('DELETE', '/api/local/share'),
  shareSpeak: (on: boolean) => request<ShareView>('POST', '/api/local/share/speak', { on }),

  // Micro virtuel de la Station (docs/micro.md) : carte d'Image et son.
  micro: () => request<MicroStatus>('GET', '/api/micro'),
  microInstall: () => request<MicroStatus>('POST', '/api/micro/install'),

  // Relais de KyberNow (« Hors de chez vous ») : session d'Admin, jamais par le relais.
  relay: () => request<RelayStatus>('GET', '/api/relay'),
  /** `server` vide : pas de relais ; adresse invalide : `400` avec le texte d'Admin. */
  setRelay: (changes: { server?: string; remote_access?: boolean; remote_admin?: boolean; direct?: boolean }) => request<RelayStatus>('PUT', '/api/relay', changes),
  /** « Ajouter une clé » : le lien d'ajout (QR code), une fois, 10 minutes ; sur le réseau seulement. */
  addRemoteKey: (password: string, who: { account?: string; usage?: 'admin' | 'screen' } = {}) => request<{ url: string; expires: number }>('POST', '/api/relay/keys', { password, ...who }),
  /** Pour qui une clé peut être ajoutée ; `partial` : d'autres personnes ont un droit et ne sont pas nommées. */
  keyPeople: () => request<{ people: { account: string; name: string }[]; partial: boolean }>('GET', '/api/relay/people'),
  /** Une clé d'Admin déjà là est celle de cette personne. */
  linkRemoteKey: (id: string, password: string, account: string) => request<RelayStatus>('PUT', `/api/relay/keys/${encodeURIComponent(id)}/account`, { password, account }),
  blockBrowser: (b: { account: string; browser: string }, blocked: boolean, whole = false) => request<RelayStatus>('POST', '/api/relay/screen/block', { ...b, blocked, whole }),
  confirmRemoteKey: (id: string) => request<RelayStatus>('POST', `/api/relay/keys/${encodeURIComponent(id)}/confirm`),
  resumeScreen: (password: string, certificates: string[]) => request<RelayStatus>('POST', '/api/relay/screen/resume', { password, certificates }),
  removeRemoteKey: (id: string) => request<RelayStatus>('DELETE', `/api/relay/keys/${encodeURIComponent(id)}`),

  // Compte KyberNow (docs/comptes.md) : session d'Admin, jamais par le relais.
  account: () => request<AccountView>('GET', '/api/account'),
  /** `accept` : l'interrupteur ; `detach` : détacher la Station (liste effacée). */
  setAccount: (changes: { accept?: boolean; detach?: boolean; cancel_attach?: boolean }) => request<AccountView>('PUT', '/api/account', changes),
  /**
   * « Se connecter » : Admin demande un code de rattachement au relais (par sa connexion
   * de contrôle) et rend la page de sa console à ouvrir. Refus : `409` `no_relay` ou
   * `no_accounts`, `503` `relay_unreachable`.
   */
  attachAccount: () => request<{ url: string; expires: number }>('POST', '/api/account/attach', {}),
  accountAccess: () => request<{ entries: AccountAccess[] }>('GET', '/api/account/access'),
  /** `account` : tout le compte (tous ses appareils), pas seulement cet appareil. */
  blockAccess: (id: string, blocked: boolean, account = false) =>
    request<{ entries: AccountAccess[] }>('POST', `/api/account/access/${encodeURIComponent(id)}/block`, { blocked, account }),

  // Invitations (docs/invitations.md) : session d'Admin, jamais par le relais.
  rights: () => request<RightsView>('GET', '/api/rights'),
  setRight: (id: string, role: 'added' | 'trusted', key?: string | null) => request<RightsView>('PUT', `/api/rights/${encodeURIComponent(id)}`, { role, key }),
  /** Réponse à l'avis d'après la mise à jour : les autres qui attendaient deviennent de simples appareils ajoutés. */
  reviewRights: (trusted: string[]) => request<RightsView>('POST', '/api/rights/review', { trusted }),
  invites: () => request<InvitesView>('GET', '/api/invites'),
  /** Refus `400` : nom vide, durée inconnue, deux invitations déjà. */
  createInvite: (name: string, days: number) => request<InviteShown>('POST', '/api/invites', { name, days }),
  near: () => request<NearView>('GET', '/api/near/consents'),
  setNear: (changes: { displays?: boolean; sessions?: boolean }) => request<NearView>('PUT', '/api/near/settings', changes),
  revokeNear: (id: string) => request<unknown>('DELETE', `/api/near/consents/${encodeURIComponent(id)}`),
  deleteInvite: (id: string) => request<InvitesView>('DELETE', `/api/invites/${encodeURIComponent(id)}`),
  invitePassword: (id: string) => request<InviteShown>('POST', `/api/invites/${encodeURIComponent(id)}/password`),

  computer: () => request<ComputerSettings>('GET', '/api/computer'),
  titles: () => request<TitlesSettings>('GET', '/api/computer/titles'),
  setTitles: (changes: { show?: boolean; guests?: TitlesGuests }) => request<TitlesSettings>('PUT', '/api/computer/titles', changes),
  setTitle: (id: string, changes: { favourite?: boolean; shown?: boolean }) =>
    request<TitlesSettings>('PUT', `/api/computer/titles/${encodeURIComponent(id)}`, changes),
  titleImageUrl: (name: string) => `/api/titles/image/${encodeURIComponent(name)}`,
  setAwake: (session: boolean) => request<Pick<ComputerSettings, 'awake'>>('PUT', '/api/computer/awake', { session }),
  setIdle: (minutes: number) => request<Pick<ComputerSettings, 'idle'>>('PUT', '/api/computer/idle', { minutes }),
  /** Couper demande `confirm` : l'ordinateur ne sera plus joignable à distance une fois éteint puis rallumé. */
  setStartup: (with_computer: boolean, confirm: boolean) => request<Pick<ComputerSettings, 'startup'>>('PUT', '/api/computer/startup', { with_computer, confirm }),

  /** « Réveiller » : la demande part de cet ordinateur ; son retour se lit dans `waking.last`. */
  wakeComputer: (id: string) => request<{ sent: boolean }>('POST', `/api/wake/computers/${id}`),
  setWakesOthers: (enabled: boolean) => request<Pick<ComputerSettings, 'waking'>>('PUT', '/api/computer/wake/others', { enabled }),
  setWokenBy: (computer: string | null) => request<Pick<ComputerSettings, 'waking'>>('PUT', '/api/computer/wake/by', { computer }),
  setWakes: (id: string, allowed: boolean) => request<Pick<ComputerSettings, 'waking'>>('PUT', `/api/computer/wake/computers/${id}`, { allowed }),
  forgetWakeComputer: (id: string) => request<Pick<ComputerSettings, 'waking'>>('DELETE', `/api/computer/wake/computers/${id}`),

  // Prêt de l'ordinateur (docs/pret.md) : réglages et comptes d'amis, session d'Admin seulement.
  lendSettings: () => request<LendSettings>('GET', '/api/lend/settings'),
  /** Chaque champ est facultatif. */
  setLendSettings: (changes: Partial<Omit<LendSettings, 'steam_found' | 'host_default'>>) => request<LendSettings>('PUT', '/api/lend/settings', changes),
  lendHistory: () => request<LendPast[]>('GET', '/api/lend/history'),
  lendFriends: () => request<LendFriend[]>('GET', '/api/lend/friends'),
  addLendFriend: (friend: LendFriendInput) => request<LendFriend>('POST', '/api/lend/friends', friend),
  updateLendFriend: (id: string, changes: Partial<LendFriendInput>) =>
    request<LendFriend>('PUT', `/api/lend/friends/${encodeURIComponent(id)}`, changes),
  deleteLendFriend: (id: string) => request<unknown>('DELETE', `/api/lend/friends/${encodeURIComponent(id)}`),
  lendInvite: (id: string) => request<{ link: string; web: string }>('GET', `/api/lend/friends/${encodeURIComponent(id)}/invite`),

  // Enregistrements (docs/enregistrement.md).
  recording: () => request<RecordingView>('GET', '/api/recording'),
  /** `folder` : chaîne vide pour le dossier par défaut ; `keep_days` : 7, 30, 90, ou 0 (toujours). */
  setRecording: (changes: { allowed?: boolean; folder?: string; keep_days?: number }) => request<RecordingView>('PUT', '/api/recording/settings', changes),
  /** Admin lance ou arrête l'enregistrement de la session en cours ; rend l'état. */
  record: (record: boolean) => request<RecordingState>('POST', '/api/recording', { record }),
  recordingFileUrl: (name: string, download = false) => `/api/recording/files/${encodeURIComponent(name)}${download ? '?download=1' : ''}`,
  deleteRecording: (name: string) => request<RecordingView>('DELETE', `/api/recording/files/${encodeURIComponent(name)}`),
}

/**
 * Le prêt côté hôte (`/api/lend…`) : Admin, et le client web dans la session de l'hôte, avec la session
 * d'Admin. `extra` : champs en plus dans les corps (`device_id` du client web : un code créé depuis la
 * session vaut accord, docs/pret.md).
 */
export function lendOps(extra: () => Record<string, unknown> = () => ({})): LendOps {
  return {
    view: () => request<LendView>('GET', '/api/lend'),
    code: (duration, steam) => request<LendView>('POST', '/api/lend/code', { duration, steam, ...extra() }),
    cancelCode: () => request<LendView>('DELETE', '/api/lend/code'),
    answer: (id, accept, steam) => request<LendView>('POST', `/api/lend/requests/${encodeURIComponent(id)}`, { accept, steam, ...extra() }),
    takeBack: (now) => request<LendView>('POST', '/api/lend/take-back', { now, ...extra() }),
  }
}

/** Le panneau du prêt d'Admin. */
export const adminLend: LendOps = lendOps()

/** Le panneau de partage d'Admin : routes du PC. */
export const localShare: ShareOps = {
  code: api.shareCode,
  role: api.shareRole,
  remove: api.shareRemove,
  accept: api.shareAccept,
  refuse: api.shareRefuse,
  stop: api.shareStop,
  speak: api.shareSpeak,
}
