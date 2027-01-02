// Appels à l'app (commandes Tauri de src/ui.rs) et ses nouvelles (événements).
// L'API de Tauri est exposée en global (`withGlobalTauri`).


type Tauri = {
  core: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> }
  event: { listen<T>(name: string, cb: (e: { payload: T }) => void): Promise<() => void> }
  window: { getCurrentWindow(): { minimize(): Promise<void>; toggleMaximize(): Promise<void>; close(): Promise<void> } }
}

import { i18n, t } from './i18n/index.svelte'

// Dans un navigateur (développement), une imitation de l'app, chargée à la
// demande : dans l'app, `import.meta.env.DEV` est faux, la branche disparaît
// et `mock.ts` (faux comptes, faux ordinateurs, textes de l'imitation) n'est
// ni livré ni exécuté.
const tauri: Tauri =
  (window as unknown as { __TAURI__?: Tauri }).__TAURI__ ??
  (import.meta.env.DEV ? ((await import('./mock')).mockTauri() as unknown as Tauri) : (undefined as never))

export const invoke = <T>(cmd: string, args?: Record<string, unknown>) => tauri.core.invoke<T>(cmd, args)
export const listen = <T>(name: string, cb: (payload: T) => void) => tauri.event.listen<T>(name, (e) => cb(e.payload))
export const currentWindow = () => tauri.window.getCurrentWindow()

/**
 * Les valeurs communes du cœur (`plan::values_json`, TRANS-40 à 42) : bornes du débit réglé à la main, nombre de
 * sessions, délais, port et exemple d'adresse d'Admin, relais public. Lues une fois au chargement de la fenêtre :
 * l'interface n'en garde aucune copie.
 */
export type Values = {
  /** Débit réglé à la main (Mbit/s) : de `min` à `max` par pas de `step`, jusqu'à `max_pyrowave` en PyroWave. */
  manual_mbps: { min: number; step: number; max: number; max_pyrowave: number; lg_tv_max: number }
  /** PyroWave quitté pour un autre format : le débit réglé à la main au plus (Mbit/s, `HEVC_AFTER_PYROWAVE_MBPS`). */
  hevc_after_pyrowave_mbps: number
  /** Débit quand la fenêtre est cachée (bit/s), par appareil ; ce PC : `computer`. */
  background_bitrate: { computer: number }
  max_guests: number
  max_sessions: number
  /** Lien du relais en préparation : au-delà, « Pas encore joignable hors de chez vous. ». */
  relay_link_wait_secs: number
  admin_port: number
  address_example: string
  /** Le relais public, proposé d'abord (« Ajouter un compte », « Connecter un compte »). */
  default_relay: string
}
export const values: Values = await invoke<Values>('common_values')

export type Settings = {
  /** `auto` : le profil Auto, avec le test gardé (`Computer.auto`). */
  profile: 'jeu' | 'bureau' | 'max' | 'auto'
  codec: 'h264' | 'hevc' | 'av1' | 'pyrowave' | null
  yuv444: boolean | null
  mbps: number | null
  reliable: boolean | null
  /** « Débit adaptatif » (carte « Débit ») : hors du profil ; absent des fichiers d'avant : allumé. */
  adaptive?: boolean
  /** « Agrandir l'image à la taille de l'écran » (docs/agrandissement.md) ; `null` ou absent : pas touché, suit le profil (`DisplaysInfo.upscale`). */
  upscale?: boolean | null
  /** Sa netteté, de 0 à 100. */
  sharpness?: number
  max_4k: boolean
  /** « Comme la fenêtre » (docs/ecran-fenetre.md). */
  window?: boolean
  /** Écran virtuel sur mesure ; sinon comme cet écran. */
  custom: { width: number; height: number; refresh: number } | null
  /** Écrans de ce PC pris par la session : Auto (tous en Bureau et Max, un seul en Jeu et en Personnalisé), Cet écran, Tous les écrans. */
  displays: 'auto' | 'this' | 'all'
  vsync: boolean
  mouse: 'auto' | 'bureau' | 'jeu'
  gamepad: 'xbox360' | 'fidele'
  /** « Manette vue par les jeux » ; absent : repris de `gamepad` (lib/pads.ts). */
  pad_view?: 'auto' | 'dualsense' | 'xbox' | 'asis'
  clipboard: boolean
  /** « Définition de la caméra » (docs/webcam.md) : 1080p, sinon 720p. */
  camera_1080?: boolean
  /** « Ctrl agit comme ⌘ », face à une Station Mac ; `null` ou absent : jamais changé, allumé. */
  ctrl_command?: boolean | null
  /** « Mode immersif » (docs/link-ui.md) ; absent des fichiers d'avant : en plein écran. */
  immersive?: 'fullscreen' | 'always' | 'never'
  /** « Menu de session » (docs/link-ui.md « Bouton flottant ») : la barre en haut (par défaut) ou le bouton flottant ; absent : la barre. */
  menu?: 'bar' | 'button'
  audio: 'auto' | '2' | '6' | '8' | '0'
  virtual_display: boolean
  /** Repris par les réglages de l'app (`AppInfo.battery`) ; gardé pour l'aller-retour. */
  battery: 'alleger' | 'garder'
  keep_last_image: boolean
  auto_reconnect: boolean
  /** « Connexion directe hors de chez vous » (docs/connexion-directe.md), sur ce PC ; absent : éteinte. */
  direct?: boolean
  /** Le choix « HDR » (docs/hdr.md), hors du profil ; `null` ou absent : jamais changé, allumé. */
  hdr?: boolean | null
  /** « Micro » pour cet ordinateur (docs/micro.md) : coupé par défaut, le dernier choix ensuite. */
  microphone?: boolean
  /** « Stylet » pour cet ordinateur (docs/link-ui.md « Stylet ») : `pressure` (par défaut) ou `mouse` ; absent : « Pression ». */
  pen?: PenMode
}

/** Mise à jour de la Station, telle qu'Admin la connaît (`installable` : depuis l'app ; `requires_setup` : avec l'installateur, sur l'ordinateur). */
export type StationUpdate = { available: boolean; version: string | null; installable: boolean; requires_setup: boolean; installing: boolean }

/** La Station de l'ordinateur (rubrique « Station » de ses réglages). */
export type StationInfo = { version: string; update: StationUpdate; restarting: boolean }

/**
 * Refus de `station_restart` et `station_update` : `in_session` (redemander avec `force` coupe la
 * session de `device`), `too_soon` (attendre `seconds`), `nothing_to_install`, `requires_setup`,
 * `busy` (installation ou redémarrage en cours), `unsupported` (Station 0.4.9 ou plus ancienne), `other`.
 */
export type StationRefusal = {
  kind: 'in_session' | 'too_soon' | 'nothing_to_install' | 'requires_setup' | 'busy' | 'unsupported' | 'other'
  message: string
  device: string | null
  seconds: number | null
}

/**
 * Une carte réseau de l'ordinateur pour le réveiller par le réseau (commande `wake`) : `ipv4`, sa
 * dernière adresse ; `broadcast`, la diffusion de son sous-réseau ; `armed`, Windows la laisse
 * réveiller l'ordinateur (`null` : inconnu) ; `name`, son nom (vide s'il est inconnu).
 */
export type WakeTarget = {
  mac: string
  ipv4: string | null
  broadcast: string | null
  kind: 'ethernet' | 'wifi' | ''
  armed: boolean | null
  name: string
}

/**
 * `station` : nul avec une Station 0.4.9 ou plus ancienne (ni redémarrage ni mise à jour depuis l'app).
 * `wake` : ses cartes réseau pour le réveil, Ethernet d'abord (vide avant la Station 0.5.0).
 */
export type Info = {
  hostname: string
  os: string
  gpu: string | null
  av1: boolean
  /** Version d'Admin, donnée aussi par les Stations d'avant `station`. */
  admin_version?: string | null
  /** `max_screens` : écrans que la Station sait créer (absent : un seul, Station antérieure). */
  virtual_display: { available: boolean; max_screens?: number }
  station: StationInfo | null
  wake?: WakeTarget[]
  /** `own_device` : un compte créé pour cet appareil par l'appairage par code (Station 0.5.0 et suivantes). */
  account?: { own_device: boolean }
  /** KyberNow Share (Station 0.8.0 et suivantes) ; `enabled` faux : partage coupé sur l'ordinateur. Absent : Station antérieure. */
  share?: { available: boolean; enabled: boolean }
  /** Prêt de l'ordinateur (Station 0.9.0 et suivantes) ; `enabled` faux : prêt coupé dans Admin. Absent : Station antérieure. */
  lend?: { available: boolean; enabled: boolean }
  /** Le relais de la Station (Station 0.8.0 et suivantes, relais réglé) : gardé pour chaque ordinateur (`Computer.relay`). */
  relay?: RelayInfo | null
  /** Connexion directe hors de chez soi (docs/connexion-directe.md) ; absent : Station d'avant. */
  direct?: { allowed: boolean; reason?: string | null } | null
  /** PyroWave proposé par la Station (docs/pyrowave.md) ; absent : Station d'avant PyroWave. */
  pyrowave?: boolean | { available: boolean; reason?: string | null } | null
}

/** Ce qu'Admin permet de la connexion directe ; `relay`, `lent` : pas maintenant, sans qu'Admin l'ait refusée. */
export const directAllowed = (info: Info | null | undefined) => !!info?.direct && (info.direct.allowed || ['relay', 'lent'].includes(info.direct.reason ?? ''))

/** La Station propose PyroWave (`info.pyrowave`, booléen ou `{ available }`). */
export const pyrowaveOffered = (info: Info | null | undefined) =>
  info?.pyrowave === true || (typeof info?.pyrowave === 'object' && !!info.pyrowave?.available)

/**
 * Le relais d'un ordinateur (`info.relay`) : le relais (`share.kybernow.app`), son identifiant chez lui, et
 * « Accès hors de chez vous » actif dans Admin. L'app en fait la route pour l'ouvrir hors de chez soi
 * (docs/relais.md).
 */
export type RelayInfo = { server: string; id: string; remote_access: boolean }

/** `transport` d'une session : sur le réseau, par le relais (QUIC), par le relais en repli TCP (l'UDP ne passe pas). */
export type Transport = 'direct' | 'relay' | 'relay_tcp' | 'direct_away'

/** Le chemin gardé avec la dernière session (`LastSession.route`) : ligne « Chemin » des statistiques. Allers-retours en ms. */
export type RouteInfo = { transport: Transport; relay?: string | null; rtt_client?: number | null; rtt_station?: number | null }

/**
 * Par où passe une session (événement `session-route`, et dans `bar-shown`) : la puce « Par le relais » de la
 * barre (`via_relay`), et `label` (« Direct », « Par le relais », « Par le relais (TCP) ») dans la langue de l'app.
 */
export type RouteView = { transport: Transport; label: string; via_relay: boolean; rtt_client: number | null; rtt_station: number | null }

/** Événement `session-route` : le chemin de la session `id` a changé. */
export type RouteEvent = { id: string; route: RouteView }

/**
 * Dernière session d'au moins 3 s (rubrique Statistiques) : ce qui a été transmis
 * (`width` à `mbps`) manque dans celles gardées par la 0.4.x, qui ont `label` à la place.
 */
export type LastSession = {
  median_ms: number | null
  p95_ms: number | null
  seconds: number
  /** Fin, en secondes depuis 1970. */
  at: number
  width?: number | null
  height?: number | null
  refresh?: number | null
  /** Écrans de la session (absent : un seul) ; `width` à `refresh` sont ceux de l'écran principal, `mbps` le débit total. */
  screens?: number | null
  codec?: string | null
  mbps?: number | null
  /** Par où est passée la session : ligne « Chemin » (absent des sessions d'avant le relais). */
  route?: RouteInfo | null
  /** Un écran au moins a été en HDR : « HDR » après le format. */
  hdr?: boolean
  /** Le trajet moyen d'une image, étape par étape (ms) : capture, encodage, envoi, réseau, décodage, affichage. */
  stages?: number[] | null
  /** « Bureau · HEVC 4:4:4 », en français (0.4.x). */
  label?: string
}

export type Computer = {
  id: string
  name: string
  /** L'ordinateur a déjà proposé la caméra (docs/webcam.md) : son réglage apparaît. */
  camera_offered?: boolean
  host: string
  port: number
  user: string
  fingerprint: string | null
  /** L'empreinte telle que link-ui la montre (« 7C41 E09B AABB CCDD », l'app la met en forme) ; vide sans empreinte. */
  fingerprint_short: string
  /** L'adresse et le port d'Admin tels qu'on les montre (IPv6 entre crochets), donnés par l'app. */
  address: string
  /** L'erreur sous le nom à l'accueil (il répond mais refuse) : mot de passe refusé, Station réinstallée. */
  problem?: 'password_refused' | 'reinstalled' | null
  /** Le relais d'un ordinateur d'un compte, tel qu'on le montre (sans empreinte) ; vide sinon. */
  relay_label: string
  os: string
  gpu: string | null
  settings: Settings
  last: LastSession | null
  /** Profil Auto : le dernier test appliqué pour cet ordinateur (choisir Auto sans lui ouvre le test). */
  auto?: AutoResult | null
  /** Ajouté avec un code : un compte propre à ce PC. */
  by_code?: boolean
  /**
   * Ses cartes réseau gardées pour le réveiller une fois éteint (commande `wake`) : celles du
   * dernier `info` qui en donnait ; vide sans Station 0.5.0 vue allumée.
   */
  wake: WakeTarget[]
  /** Son relais, gardé du dernier `info` (absent d'une Station antérieure ou sans relais réglé). */
  relay?: RelayInfo | null
  online: boolean | null
  /**
   * Joignable seulement par le relais : l'état est « Hors de chez vous » (`online` est alors vrai : on peut s'y
   * connecter).
   */
  away?: boolean
  /**
   * Par le relais : `away`, ou une session de cet ordinateur y passe. Admin refuse alors le redémarrage et la mise à
   * jour de la Station : la rubrique Station les désactive, avec la raison.
   */
  via_relay?: boolean
  info: Info | null
  preview: string | null
  /** last : dernière image de votre session ; preview : aperçu de son écran. */
  preview_source: 'last' | 'preview' | null
  /** Réveil par le réseau envoyé : l'app attend l'ordinateur (2 min au plus), toutes les 2 s. */
  waking?: boolean
  /** Hors ligne : qui a envoyé la demande de réveil, puis quoi vérifier si l'ordinateur ne revient pas (texte du cœur). */
  wake_note?: string | null
  /** La Station redémarre ou s'installe : l'app attend son retour (`station-outcome` à la fin). */
  station_pending?: 'restart' | 'update' | null
  /** Prêté à un ami : « Prêté à {prénom} », « Reprendre l'ordinateur » (absent : rien de prêté). */
  lend?: HomeLend | null
  lend_ask?: HomeAsk | null
  /**
   * Un ordinateur d'un compte KyberNow qui n'est pas appairé sur ce PC (docs/comptes.md) : ouvert avec le jeton d'accès du
   * relais, sans compte ni mot de passe (`user` vide) ; il quitte l'accueil avec son compte. Absent : un ordinateur appairé.
   */
  account?: AccountComputer | null
  /**
   * La pastille d'origine, seulement quand un compte est connecté : « Compte », « Compte · {relais} », le nom de
   * l'organisation, « Ouvert par {prénom} », « Appairé » (texte du cœur, dans la langue de l'app).
   */
  origin?: string | null
  /**
   * La mise à jour de sa Station proposée à l'accueil (docs/link-ui.md « Mise à jour des Stations », calcul du cœur) :
   * le bandeau de l'ordinateur choisi et la puce « · Mise à jour » de la rangée.
   */
  offer?: StationOffer
}

/**
 * Le bandeau de l'accueil (`station_offer::Banner` du cœur) : `update` (« Mettre à jour », « Plus tard »),
 * `installing` (« Mise à jour de la Station… »), `setup` (l'installateur, sur l'ordinateur) et `away` (hors de chez
 * vous) avec « Plus tard » seul.
 */
export type StationBanner = { kind: 'none' } | { kind: 'installing' } | { kind: 'update' | 'setup' | 'away'; version: string }

/** `chip` : la puce « · Mise à jour » (« Plus tard » ne l'enlève pas). */
export type StationOffer = { banner: StationBanner; chip: boolean; /** Lancée de loin : ce que l'ordinateur fera pendant ce temps. */ away_text?: string | null }

/**
 * L'avis au premier lancement après une mise à jour de l'app (`take_station_notice`, après l'événement
 * `station-notice`) : la version de l'app et les Stations qu'elle peut mettre à jour maintenant.
 */
export type StationNotice = { app: string; stations: { id: string; name: string; version: string }[] }

/** Un refus de `station_update` (ou `station_restart`), quelle que soit sa forme. */
export const stationRefusal = (e: unknown): StationRefusal =>
  (typeof e === 'object' && e && 'kind' in e ? e : { kind: 'other', message: String(e), device: null, seconds: null }) as StationRefusal

/**
 * Le texte d'un refus de la mise à jour, comme la rubrique Station des réglages ; `null` pour `in_session` (la
 * confirmation « {appareil} est connecté » à la place).
 */
export function stationRefusalText(r: StationRefusal, version: string): string | null {
  switch (r.kind) {
    case 'in_session':
      return null
    case 'too_soon':
      return t('station.too_soon')
    case 'unsupported':
      return t('station.too_old')
    case 'requires_setup':
      return t('station.requires_setup', { version })
    default:
      return r.message
  }
}

/**
 * Un ordinateur d'un compte, tel que le relais le donne (`/v1/computers`) : `account`, le compte qui le donne ;
 * `rights` (`session`, `view`, `lend`, `share`, `admin`) ; `mine` : rattaché à ce compte (et non ouvert par quelqu'un d'autre).
 */
export type AccountComputer = {
  account: string
  relay: string
  station: string
  name: string
  rights: string[]
  owner: { kind: string; id: string; name: string }
  mine: boolean
  online: boolean
  admin_fp: string | null
  attached_at: number
}

/**
 * Un compte KyberNow connecté sur ce PC (réglages de l'app, « Comptes ») : `key` (« Gérer le compte », « Se
 * déconnecter »), `name` (le nom, sinon l'e-mail), l'e-mail, `relay` (« share.kybernow.app »). Jamais son jeton.
 */
export type AccountView = { key: string; name: string; email: string; relay: string }

/**
 * « Un autre relais… » vérifié pendant la frappe (`account_probe`, `account::probe` du cœur, docs/relais-prive-et-sso.md,
 * 1) : le relais joint, avec ses textes dans la langue de l'app (`status`, et `help` pour un relais sans comptes).
 */
export type RelayProbe = { relay: string; version: string; accounts: boolean; approval: boolean; sso: string[]; status: string; help: string | null }

/**
 * Relais à appareils approuvés (docs/relais-prive-et-sso.md, 3) : « Code de cet appareil : {code} » et son aide
 * (`account_device_code`, textes du cœur ; `code` seul, sélectionnable dans le texte), `null` sans clé.
 */
export type DeviceCode = { text: string; help: string; code: string }

/**
 * « Demander l'accès » (`account_request_access`, puis `account_access_status` relu toutes les 5 s) : la décision du
 * gestionnaire (`pending`, `accepted`, `denied`) et son texte du cœur.
 */
export type AccessRequest = { relay: string; code: string; status: 'pending' | 'accepted' | 'denied' | string; text: string }

/**
 * Événement `account-sign-in`, la fin d'une connexion par la page du relais : connecté (l'avis « Connecté à {compte}. »),
 * refusée (le texte du cœur), annulée sur la page (rien).
 */
export type AccountSignIn = { kind: 'signed_in'; account: string } | { kind: 'failed'; message: string } | { kind: 'cancelled' }

/**
 * Accueil au premier lancement et incitation au compte (`welcome_state`, docs/link-ui.md « Accueil et compte
 * KyberNow ») : l'accueil en trois écrans à montrer, un compte connecté, la carte du compte et sa croix
 * (« Ne plus afficher » quand elle est revenue), le relais de « Connecter un compte » tel qu'on le montre.
 */
/**
 * `last_relay` (« Dernier relais », docs/relais-prive-et-sso.md, 5) : sans compte, le relais du dernier compte connecté
 * quand ce n'est pas share.kybernow.app (forme normale, à passer à `account_sign_in`) ; `last_relay_label` : tel qu'on
 * le montre (« Se connecter à {relais} »).
 */
export type WelcomeView = {
  show: boolean
  has_account: boolean
  card: boolean
  card_final: boolean
  relay: string
  last_relay: string | null
  last_relay_label: string | null
}

/**
 * Le bandeau de la mise à jour de la Station est sous la rangée « Se connecter » de cet ordinateur (jamais en session) :
 * il passe avant le bandeau après un appairage (un seul bandeau à la fois, docs/link-ui.md).
 */
export const stationBannerFor = (c: { offer?: StationOffer | null } | null | undefined, sessions: string[] = []) =>
  sessions.length === 0 && !!c?.offer && c.offer.banner.kind !== 'none'

export type Found = { id: string; name: string; host: string; port: number; fingerprint: string | null }

/** `fingerprint_short` : l'empreinte à comparer à celle d'Admin (« 7C41 E09B AABB CCDD », donnée par l'app). */
export type Candidate = { host: string; port: number; name: string | null; fingerprint: string | null; fingerprint_short?: string }

export type ThisPc = {
  name: string
  gpu: string
  h264: boolean
  hevc: boolean
  hevc444: boolean
  av1: boolean
  /** La carte décode le HEVC Main 10 (ou l'AV1 10 bits) : le HDR est possible sur un écran HDR. */
  hdr: boolean
  /** PyroWave : la sonde du lancement l'a décodé (docs/pyrowave-client-windows.md). */
  pyrowave?: boolean
  /** La carte sait agrandir l'image (docs/agrandissement.md) ; absent : oui. */
  upscale?: boolean
  width: number
  height: number
  refresh: number
  audio_channels: number
  os: string
  on_battery: boolean
}

export type Update = { version: string; channel: 'stable' | 'beta'; notes: string; page: string; file: string; size: number }

/** Sur batterie : alléger (30 Hz au plus) ou garder, pour toutes les sessions de ce PC. */
export type Battery = 'alleger' | 'garder'

/**
 * `language` : choix des réglages ; `lang` : langue appliquée. `open_at_login` : « Ouvrir à
 * l'ouverture de session », tel que Windows le fera (décoché si on l'a désactivé dans le
 * Gestionnaire des tâches).
 */
export type AppInfo = {
  version: string
  channel: 'stable' | 'beta'
  language: 'auto' | 'fr' | 'en'
  lang: 'fr' | 'en'
  update: Update | null
  battery: Battery
  open_at_login: boolean
  /** « Synchroniser les réglages des ordinateurs » (comptes KyberNow ; allumé par défaut) et ses textes, ceux du cœur. */
  sync_settings: boolean
  sync_settings_title: string
  sync_settings_help: string
  /** « Rappel à chaque session » (rubrique « Raccourcis », allumé par défaut). */
  shortcuts_reminder: boolean
  /** « Sons de l'interface », pour ce PC. */
  interface_sounds: boolean
}

/**
 * La liste des raccourcis (docs/link-ui.md, « Raccourcis »), écrite par le cœur (`kybernow_rules::shortcuts`) : ses
 * rubriques dans l'ordre (`keyboard`, `immersive`, `playstation`…), chacune ses lignes : les touches, ce qu'elles
 * font, et quand ça marche.
 */
export type ShortcutRow = { keys: string; action: string; when?: string }
export type ShortcutSection = { id: string; title: string; note?: string; rows: ShortcutRow[] }
export type ShortcutSheet = { title: string; close: string; sections: ShortcutSection[] }
/** Les textes autour de la liste, ceux du cœur : l'entrée, l'infobulle du bouton, le raccourci, la rubrique des réglages. */
export type ShortcutTexts = {
  entry: string
  tooltip: string
  shortcut: string
  see: string
  reminder: string
  reminder_help: string
  title: string
  close: string
}

/**
 * Ce que l'ouverture demande (lien, barre des tâches, notification, installateur, menu de
 * l'icône près de l'horloge) : `show`, l'accueil sur cet ordinateur ; `settings`, ses réglages
 * (sur la rubrique `rubric`) ; `app`, les réglages de l'app (`check` : en cherchant une mise à jour).
 */
export type Action =
  | { kind: 'connect'; id: string }
  /** « Regarder » (menu de l'icône) : un ordinateur d'un compte avec le droit « Regarder ». */
  | { kind: 'watch'; id: string }
  /** Un jeu ou une app (menu ou panneau de l'icône). */
  | { kind: 'title'; id: string; title: string }
  | { kind: 'add' }
  /** « Rejoindre avec un code » (menu de l'icône) ; `link` : `kybernow://join?…` (lien ou QR code d'un partage). */
  | { kind: 'join'; link: string | null }
  /** Le lien d'invitation d'un compte d'ami (`kybernow://borrow?…`) : « Ordinateur de {hôte} » à ajouter. */
  | { kind: 'borrow'; link: string }
  | { kind: 'link'; link: string }
  | { kind: 'updated' }
  | { kind: 'open' }
  | { kind: 'show'; id: string }
  | { kind: 'settings'; id: string; rubric: string | null }
  | { kind: 'app'; check: boolean }
  /** « Réglages de {nom} » depuis la barre d'une partie : les réglages de la console. */
  | { kind: 'ps_settings'; id: string }
  /** L'ajout, sur l'onglet PlayStation (pas encore demandé par l'app). */
  | { kind: 'add_console' }
  /** Le panneau du test du profil Auto (Auto sans test dans le menu de l'icône, ou demandé pendant la session). */
  | { kind: 'autotest'; id: string }
  /** « Se déconnecter » d'un compte (menu de l'icône) : confirmé dans le menu du bouton du compte. */
  | { kind: 'account_sign_out'; key: string }

// Profil Auto et débit adaptatif (docs/profil-auto.md, textes de docs/link-ui.md « Profil Auto et débit adaptatif »).

/** Une étape du test (`autotest::Progress` du cœur) : titre, état, mesure (cochée) ou raison (passée), dans la langue de l'app. */
export type AutoStep = {
  step: 'link' | 'latency' | 'bandwidth' | 'decode' | 'encoder'
  title: string
  state: 'waiting' | 'running' | 'done' | 'skipped'
  text?: string
}

/** Événement `autotest-progress` : l'avancement du test de l'ordinateur `id`. */
export type AutoProgress = { id: string; progress: { steps: AutoStep[] } }

/** Une ligne de « Réglages proposés » (`AutoResult::choices`) : titre, valeur, raison. */
export type AutoChoice = { key: string; title: string; value: string; reason: string }

/**
 * Le résultat du test (`autotest::AutoResult`, JSON stable gardé par l'app) : la date (secondes), le réseau du test
 * (`relay` par le relais, `null` inconnu), les mesures et les réglages choisis.
 */
export type AutoResult = {
  at: number
  network: string | null
  measures: { link: 'cable' | 'wifi' | 'relay'; [k: string]: unknown }
  codec: 'h264' | 'hevc' | 'av1' | 'pyrowave'
  yuv444: boolean
  width: number
  height: number
  refresh: number
  mbps: number
  mode_mbps: number
  reliable: boolean
  reasons: Record<string, unknown>
  station?: string
}

/** Réponse de `autotest_run` : le résultat et son résumé, « Annuler » (`cancelled`), ou l'échec (`error`). */
export type AutoOutcome = { result: AutoResult | null; choices: AutoChoice[]; error: string | null; cancelled: boolean }

/** Réponse de `set_profile` : réglages appliqués, panneau du test à ouvrir, ou ouvert à la fin de la session. */
export type Chosen = 'applied' | 'test' | 'later'

/** « Choisi par le test du {date} ({réseau}). » : la date du test, le réseau (le relais, la liaison s'il est inconnu). */
export function chosenBy(r: AutoResult) {
  const locale = i18n.lang === 'fr' ? 'fr-FR' : 'en-GB'
  const date = new Date(r.at * 1000).toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' })
  const link = r.measures?.link ?? 'wifi'
  const network = r.network === 'relay' || (!r.network && link === 'relay') ? t('autotest.link_relay') : (r.network ?? t(`autotest.link_${link}`))
  return t('autotest.chosen_by', { date, network })
}

/**
 * Événement `station-outcome` : fin du suivi d'un redémarrage ou d'une mise à jour de la Station,
 * lancés depuis les réglages ou le menu de l'icône. `silent` : revenue sans être partie (rien à dire) ;
 * `follow_refused` et `restart_refused` : hors de chez soi, la Station ne répond plus à cet appareil.
 */
export type StationOutcome = { id: string; outcome: 'restarted' | 'updated' | 'update_failed' | 'slow_back' | 'follow_refused' | 'restart_refused' | 'silent'; version: string | null }

/** `sessions` : les ordinateurs en session, dans l'ordre d'ouverture (plusieurs ordinateurs, quatre au plus). */
export type Snapshot = { computers: Computer[]; discovered: Found[]; this_pc: ThisPc | null; sessions: string[]; version: string }

export type Phase = { id: string; phase: 'preparing' | 'connecting' | 'first_images' | 'streaming' | 'reconnecting' | 'ending' | 'ended'; detail: string | null }

/**
 * Événement `session-station-restarting` : dernier recours de la connexion,
 * la Station redémarre (l'image n'arrivait pas, ou Kyber ne répondait pas).
 * L'écran de connexion affiche « La Station redémarre… » jusqu'au prochain
 * `session-status` (`preparing` si elle revient, `ending` puis `ended`
 * sinon). Il suit toujours un `session-status` à `connecting`, l'étape
 * montrée tant qu'on ne l'écoute pas.
 */
export type StationRestarting = { id: string }

/** `cause` : `remote_off`, l'accès hors de chez vous est coupé dans Admin. */
export type Summary = { error: string | null; median_ms: number | null; p95_ms: number | null; seconds: number; /** La fin a été demandée ici. */ requested?: boolean; cause?: string | null; idle?: { who: string; text: string; come_back: string | null } | null }

export type Stats = {
  /** PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. », le texte du cœur. */
  lowered?: string | null
  /** L'agrandissement de l'image : son aide, et s'il s'est coupé tout seul ; absent : la carte ne sait pas le faire. */
  upscale?: { help: string; cut: boolean; on?: boolean }
  /**
   * « Débit visé » sous « Débit » (docs/link-ui.md « Statistiques ») : le débit demandé à l'ordinateur
   * (Mbit/s, niveau du trait sur la courbe), la ligne et son libellé, textes du cœur. Absent avant l'image
   * et pour un invité sur l'image de l'hôte.
   */
  target?: { mbps: number; text: string; label: string } | null
  latency_ms: number | null
  fps: number
  /** Définition de l'écran principal. */
  width: number
  height: number
  decoder: string
  relative: boolean
  rtt_ms: number | null
  audio_ms: number | null
  audio_gaps: number | null
  /** Écrans de la session. */
  screens: number
  /**
   * Trajet d'une image (docs/link-ui.md « Statistiques ») : capture, encodage, envoi, réseau, décodage,
   * affichage, médianes de la seconde en ms ; `null` pour une étape sans mesure. Sans les mesures de
   * l'ordinateur, le décodage et l'affichage sont ceux de ce PC.
   */
  chain: (number | null)[]
  /** Un écran au moins de l'image est en HDR. */
  hdr: boolean
  /** Fréquence de l'écran principal de la session ; 0 tant qu'elle n'est pas connue. */
  refresh?: number
  /** Débit de l'image dans la seconde (Mbit/s). */
  mbps?: number
  /** Pertes de la seconde : images jamais montrées, paquets perdus, images clés redemandées. */
  lost_frames?: number
  lost_packets?: number
  keyframes?: number
  /** Part des images montrées dont la latence est mesurée (0 à 100) ; mesures écartées. */
  measured_pct?: number | null
  rejected?: number
  /** Son : voies de la session (0 : son coupé), tampon et sortie (ms). */
  audio_channels?: number
  audio_buffer_ms?: number | null
  audio_output_ms?: number | null
}

/** Événement `stats` de la barre : les mesures de la session `id` (une seule barre, elle garde celles de la session qu'elle sert). */
/** `slow` : le débit reste loin de celui voulu depuis trois secondes, à cause du réseau. */
export type SessionStats = Stats & { id: string; slow?: boolean; pads?: number[] }

/**
 * Un ordinateur du menu « Ordinateurs » de la barre (`bar_computers`, événement `bar-computers`) :
 * son état et son point de couleur comme dans le menu de l'icône, et ce que fait un clic
 * (`show` : en session, sa fenêtre passe devant ; `connect` : sa session s'ouvre, en fenêtre ;
 * `full` : quatre ordinateurs sont déjà en session ; `wake`, `waking`, `retry` : comme l'accueil ;
 * `busy` : la Station redémarre ou s'installe).
 */
export type BarComputer = {
  id: string
  name: string
  state: 'online' | 'away' | 'offline' | 'searching'
  dot: 'ok' | 'bad' | 'warn' | 'faint'
  pick: 'show' | 'connect' | 'full' | 'wake' | 'waking' | 'retry' | 'busy'
  /** Droit « Regarder » seul : « Regarder » (mot du cœur), et un clic regarde au lieu de se connecter. */
  watch?: string | null
}

/** Événement `session-keep-sound` : « Garder le son » de la session `id`. */
export type KeepSound = { id: string; on: boolean }

/**
 * `connexion_state` : ce que montre la fenêtre de connexion d'une session suivante (plusieurs
 * ordinateurs) à son ouverture ; ensuite, les mêmes événements que l'accueil. `error` : la
 * session s'est terminée avant sa première image, avec cette raison.
 */
export type ConnexionView = {
  id: string
  phase: Phase['phase']
  restarting: boolean
  error: string | null
  /** Session d'invité (KyberNow Share) : « Invité sur {nom} », la teinte de l'ordinateur qui partage ; la raison d'un échec se lit telle quelle. */
  title?: string | null
  fingerprint?: string | null
  guest?: boolean
  /** Session d'emprunt (prêt de l'ordinateur) : « Préparation de l'ordinateur » en première étape. */
  borrow?: boolean
  /** Partie sur une console PlayStation : son nom (titre, teinte) et `wakes` (« Réveil de la console » en première étape). */
  console?: { name: string; wakes: boolean } | null
}

/**
 * Réponse de `displays_info` : le réglage « Écrans » tel que le cœur le décide (`enabled` : il se
 * change, sinon il est inactif sur « Cet écran » ; `shown` : sa valeur montrée), le nombre
 * d'écrans que la session prendra (1 : un seul) et si l'écran virtuel servira (`virtual_display` :
 * demandé et utilisable sur la Station ; sinon « Les écrans de l'ordinateur, tels quels »). Le
 * même calcul que la session.
 */
/**
 * La puce « HDR » (`profile::hdr_state` du cœur) : `shown` seulement sur un écran HDR (ailleurs, aucune
 * trace du HDR) ; inactive (`available` faux) avec la raison traduite.
 */
export type HdrState = { shown: boolean; available: boolean; reason: string | null; kind: string | null }

/** `hdr_on` : le HDR sera demandé (allumé et possible, sur un écran HDR) : « …, en HDR », 4:4:4 inactif. */
export type DisplaysInfo = { enabled: boolean; shown: Settings['displays']; count: number; virtual_display: boolean; hdr: HdrState; hdr_on: boolean; plan: SessionPlan; line?: string | null
  /** L'agrandissement est allumé (le choix, sinon la valeur du profil), et pourquoi il ne servirait pas ici. */
  upscale?: boolean
  upscale_why?: string | null
  /** Éteint sans que la personne l'ait choisi (batterie, coupure retenue) : le texte ; `cut` : il s'est coupé tout seul. */
  upscale_held?: { help: string; cut: boolean } | null
}

/**
 * Ce que la session demandera, calculé par le cœur (`plan::plan`, WINAPP-52) : `custom` (« Personnalisé »),
 * `base` les valeurs du profil choisi sur ce PC (Auto : celles du test), le mode demandé à l'ordinateur et le
 * débit de la session pour ce mode (Mbit/s), le nom (« Jeu · HEVC »). L'interface n'en refait aucun calcul.
 */
export type SessionPlan = {
  custom: boolean
  base: { codec: NonNullable<Settings['codec']>; yuv444: boolean; mbps: number; reliable: boolean }
  width: number
  height: number
  refresh: number
  mbps: number
  label: string
}

/** La puce « HDR » de la barre de session (absente sans écran HDR, et pour un invité). */
export type BarHdr = { on: boolean; available: boolean; reason: string | null }

/**
 * La puce « Micro » de la barre (docs/link-ui.md « Micro ») telle que le cœur la décrit (`MicUi::ui_json`) : `on` le
 * choix, `state` sa réponse (`waiting` : allumé, réponse de l'ordinateur pas encore venue ; `refused` : l'ordinateur
 * ne le prend pas, `reason`), `lit` la puce allumée, et ses textes : `label`, `tooltip` (la raison d'un refus, sinon
 * l'état et le raccourci), `tile`. Absente sans micro sur ce PC.
 */
export type BarMic = {
  on: boolean
  state: 'off' | 'waiting' | 'on' | 'refused'
  lit: boolean
  sent: boolean
  reason: string | null
  label: string
  tooltip: string
  tile: string
}

/** « Stylet : Pression / Souris » (docs/link-ui.md « Stylet ») : le vrai stylet, ou le stylet en souris. */
export type PenMode = 'pressure' | 'mouse'

/**
 * La ligne « Stylet » telle que le cœur la décrit (`PenChoice::ui_json`) : `shown` (un stylet a servi ou ce PC en a
 * un, et l'ordinateur le reçoit), `mode` le choix, et ses textes : `title` (« Stylet »), `label` (le choix),
 * `choices` (« Pression », « Souris »), `help` (l'aide de la rubrique Commandes). Dans la barre, absente tant
 * qu'elle ne se montre pas ; `pen_texts` donne les mêmes textes aux réglages de l'ordinateur.
 */
export type BarPen = {
  shown: boolean
  mode: PenMode
  title: string
  label: string
  choices: { key: PenMode; label: string }[]
  help: string
}

/** Les micros de ce PC (Réglages de l'app) : `device` nul, celui du système ; `voice` : « Réduire l'écho et le bruit ». */
export type MicSettings = { devices: { id: string; name: string }[]; device: string | null; voice: boolean }

/**
 * Réponse de `connect` : les écrans que la session prend (« Préparation des écrans ») ;
 * `windowed` : une session suivante (plusieurs ordinateurs), qui s'ouvre dans sa fenêtre avec sa
 * propre fenêtre de connexion, sans passage sur l'accueil, ou un ordinateur déjà en session, dont
 * la fenêtre passe devant.
 */
export type ConnectInfo = { screens: number; windowed: boolean }

/** Événements `session-screens` (écrans de la session) et `session-replan` (la connexion reprend en session, avec ce nombre d'écrans). */
export type ScreensEvent = { id: string; screens: number }

/** `fond_state` et événement `fond-state` : ce que montre le fond de la connexion d'un écran (la ligne d'un écran que l'ordinateur n'a pas pu créer). */
export type FondState = { not_created: boolean }

// KyberNow Share (docs/kybernow-share.md, textes de docs/link-ui.md « Partage »).

/**
 * Le rôle d'un invité, deux droits indépendants que l'hôte donne ou reprend chacun sans toucher à
 * l'autre : `spectator` (aucun droit : voit et entend), `player` (ses manettes), `kbm` (le clavier et
 * la souris), `player_kbm` (les deux).
 */
export type ShareRole = 'spectator' | 'player' | 'kbm' | 'player_kbm'

/** Ses manettes partent vers l'ordinateur. */
export const rolePads = (r: ShareRole) => r === 'player' || r === 'player_kbm'
/** Son clavier et sa souris partent vers l'ordinateur. */
export const roleKbm = (r: ShareRole) => r === 'kbm' || r === 'player_kbm'
/** Un droit au moins : la barre dit « Joueur » (« Spectateur » sinon). */
export const rolePlays = (r: ShareRole) => r !== 'spectator'
/** Le rôle de ces deux droits. */
export const roleOf = (pads: boolean, kbm: boolean): ShareRole => (pads ? (kbm ? 'player_kbm' : 'player') : kbm ? 'kbm' : 'spectator')

/**
 * La « Qualité de l'image » d'un invité : `auto` (proposée : l'écran de ce PC et ce que son décodeur
 * suit), `host` (« Comme l'hôte »), `2160p60` (« 4K · 60 Hz »), `1080p60`, `720p30`. L'image d'un invité
 * n'est jamais au-dessus de celle de l'hôte. Retenue dans `app.json` pour la fois suivante.
 */
export type ShareQuality = 'auto' | 'host' | '2160p60' | '1080p60' | '720p30'

/** Dans l'ordre du choix. */
export const shareQualities: ShareQuality[] = ['auto', 'host', '2160p60', '1080p60', '720p30']

/**
 * Un invité de la liste de l'hôte. `app` : `mac`, `windows`, `linux`, `ios`, `tvos`, `android`, `webos`
 * ou `web` ; `since` : son arrivée, en secondes Unix de la Station ; `image` : sa qualité d'image
 * (« 1080p · 60 Hz »), seulement quand ce n'est pas celle de l'hôte.
 */
export type ShareGuest = { id: string; name: string; app: string; role: ShareRole; since: number | null; image: string | null; away: boolean }

/** Un QR code : `size` modules de côté, `path` le tracé SVG de ses modules sombres (sans marge). */
export type ShareQr = { size: number; path: string }

/**
 * Le panneau de l'hôte (`bar-shown`, événement `share-state`, réponses des actions) : ce que « Partager »
 * peut faire (`availability` : `unsupported` Station trop ancienne, `disabled` partage coupé, `unknown`
 * l'ordinateur n'a rien dit encore ; `text` : le texte du cœur quand « Partager » est inactif), puis le
 * partage ouvert : `code` « 123 456 », `link` (apps, le QR code) et `web` (« Copier le lien »), l'écran
 * partagé, les invités, `full` (quatre invités).
 */
export type Share = {
  availability: 'available' | 'unsupported' | 'disabled' | 'unknown'
  text: string | null
  open: boolean
  code: string
  link: string
  web: string
  display: string | null
  /** Les invités qui ont une place (une demande n'en prend pas). */
  guests: ShareGuest[]
  /** Les demandes venues par le relais, qui attendent « Accepter » ou « Refuser ». */
  requests: ShareGuest[]
  /**
   * Le relais du partage : `joined`, `connecting` (lien du relais en préparation : « Préparation du lien hors de
   * chez vous… », copie et QR code retenus 10 s au plus), `unreachable` (« Pas encore joignable hors de chez vous. »),
   * `null` sans relais.
   */
  relay: RelayState | null
  full: boolean
  qr: ShareQr | null
  /** « Laisser les invités parler » ; `null` : Station d'avant le micro, pas d'interrupteur. */
  guests_speak?: boolean | null
}

/** Le relais d'un code (partage, prêt) : tenu (`joined`), lien du relais en préparation (`connecting`), injoignable. */
export type RelayState = 'joined' | 'connecting' | 'unreachable'

/**
 * L'invité que la barre sert (barre réduite) : son rôle, l'hôte du partage, la « Qualité de l'image »
 * demandée (`quality`) et la qualité reçue (`image`, « 1080p · 60 Hz » ; `null` tant que Kyber ne la
 * connaît pas : la barre ne dit alors que la qualité demandée).
 */
export type GuestBar = { role: ShareRole; host: string; quality: ShareQuality; image: string | null; watch?: WatchBar | null }

/**
 * Regarder avec un compte (droit « Regarder », docs/link-ui.md « Regarder, barre ») : mots du cœur. `stop` (« Arrêter
 * de regarder ») remplace « Quitter le partage » ; `screen` (« Écran ») et `screens` (« Écran 1 — 3840 × 2160 »,
 * l'écran principal d'abord) : le menu « Écran », seulement quand on peut changer d'écran (liste vide sinon).
 */
export type WatchBar = { stop: string; screen: string; screens: { id: number; label: string }[] }

/** `share_watch_words` : « Regarder » (carte, menu) et le titre du passage, « Regarder {nom} » (mots du cœur). */
export type WatchWords = { action: string; title: string }

/** Le droit « Regarder » (`view`) d'un ordinateur d'un compte ; `only` : sans « Ouvrir le bureau » (`session`). */
export const watchRight = (c: { account?: AccountComputer | null }) => {
  const rights = c.account?.rights ?? []
  return rights.includes('view') ? { only: !rights.includes('session') } : null
}

/** Réponse de `share_join` quand l'invité entre : la session d'invité à ouvrir (`share_connect`), son titre (« Invité sur Atelier ») et la teinte du passage. */
export type ShareJoined = { id: string; title: string; host: string; role: ShareRole; fingerprint: string | null }

/**
 * Réponse de `share_join` : l'invité entre (`joined`), ou sa demande attend l'accord de l'hôte (`pending`, par le
 * relais) : l'écran « Rejoindre » montre « En attente de l'accord de l'hôte… » et rappelle `share_wait` avec ce numéro.
 * Un code de prêt (`lend`) : l'app emprunte avec le ticket. Un code d'invitation (`invite`, docs/invitations.md) :
 * l'app demande le mot de passe (« Ajouter {ordinateur} », `computer` vide : « Ajouter l'ordinateur ») et ajoute
 * l'ordinateur avec le ticket (`invite_redeem`).
 */
export type ShareJoinOutcome =
  | ({ kind: 'joined' } & ShareJoined)
  | { kind: 'pending'; wait: number }
  | { kind: 'lend'; ticket: number }
  | { kind: 'invite'; ticket: number; computer: string }

/** Réponse de `invite_redeem` : l'ordinateur ajouté (ou mis à jour : même Admin), que l'accueil sélectionne. */
export type InviteAdded = { id: string; name: string }

/**
 * Refus de `invite_redeem`, montré sous le champ : « Mot de passe refusé. » (`bad_password`), « Ce code ne sert plus. »
 * (`no_invite`), « Cette invitation a déjà ajouté tous ses appareils. » (`full`), « Trop d'essais : réessayez dans {n}
 * min. » (`too_many`), accès hors de chez vous coupé (`access_off`), le reste (`other`) : le texte du cœur.
 */
export type InviteRefusal = { kind: 'bad_password' | 'no_invite' | 'full' | 'too_many' | 'access_off' | 'other'; message: string }

/**
 * Réponse de `share_wait` (un appel tenu 25 s au plus) : `waiting` (rappeler), `joined` (l'hôte a accepté : la session
 * s'ouvre), `cancelled` (« Annuler » est passé). Le refus (« L'hôte a refusé. », « L'hôte n'a pas répondu. », « Le
 * relais ne répond pas. ») est l'erreur de la commande.
 */
export type ShareWaitOutcome = { kind: 'waiting' } | ({ kind: 'joined' } & ShareJoined) | { kind: 'cancelled' }

/**
 * Événements `share-role` (le rôle de l'invité de la session `id` a changé), `share-image` (l'image
 * qu'il reçoit : qualité demandée et qualité reçue) et `share-state` (le panneau de l'hôte de la session `id`).
 */
export type ShareRoleEvent = { id: string; role: ShareRole }
export type ShareImageEvent = { id: string; quality: ShareQuality; label: string | null }
export type ShareStateEvent = { id: string; share: Share }

/**
 * Événements `share-request` (une demande à rejoindre arrive pendant que la barre est ouverte sur la session `id` :
 * l'avis « {prénom} demande à rejoindre. », que la barre ne montre pas si son panneau de « Partager » est ouvert) et
 * `share-open-panel` (le choix d'une notification de demande : le panneau de « Partager » de la session s'ouvre ;
 * charge : l'identifiant de la session).
 */
/**
 * Les bandeaux du début de session (docs/link-ui.md) : PyroWave en Wi-Fi ou par le relais, réseau qui sature
 * (« Passer en HEVC ») ; profil Auto sur un autre réseau que celui du test (`auto_network`, « Refaire le test »).
 */
export type PyroWaveBanner = 'pyrowave_wifi' | 'pyrowave_relay' | 'pyrowave_strained' | 'auto_network'
export type ShareRequestEvent = { id: string; text: string; panel?: 'share' | 'lend' | 'camera_settings' | PyroWaveBanner }

/** Une pseudo-fiche d'ordinateur pour le passage et la connexion d'une session d'invité (ni dans la liste, ni gardée). */
export const guestComputer = (j: { title: string; fingerprint: string | null }) => ({ name: j.title, preview: null, fingerprint: j.fingerprint })

/**
 * « moins d'une minute », « 3 min », « 1 h 12 » : depuis combien de temps un invité est là
 * (docs/link-ui.md, « Durée »). `since` : son arrivée en secondes Unix de la Station, `now` :
 * l'heure de ce PC en secondes ; jamais négative (horloges décalées).
 */
export const sinceText = (since: number, now = Date.now() / 1000) => {
  const s = Math.max(0, Math.floor(now - since))
  return s < 60 ? t('share.under_minute') : duration(s)
}

/** « 8,9 » en français, « 8.9 » en anglais. */
/**
 * La Station est un Mac : son système (« macOS 26.1 ») commence par « macOS » (la règle du cœur,
 * `keymap::station_is_mac` ; docs/link-ui.md « Face à une Station Mac »).
 */
export const isMacStation = (os: string | null | undefined) => /^\s*macos/i.test(os ?? '')

export const ms = (v: number | null | undefined, digits = 1) => {
  if (v == null) return '—'
  const s = v.toFixed(digits)
  return i18n.lang === 'fr' ? s.replace('.', ',') : s
}

/** « 42 min », « 1 h 05 » (une minute au moins, comme sur Mac). */
export const duration = (s: number) => {
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  return h > 0 ? t('time.hours', { h, m: String(m).padStart(2, '0') }) : t('time.minutes', { m: Math.max(1, m) })
}

/** Quand : « à l'instant », « aujourd'hui, 14 h 05 », « hier, 14 h 05 », « il y a 3 jours », « le 3 octobre ». */
export function moment(at: number, now = Date.now()) {
  const date = new Date(at * 1000)
  const locale = i18n.lang === 'fr' ? 'fr-FR' : 'en-GB'
  const time =
    i18n.lang === 'fr'
      ? `${String(date.getHours()).padStart(2, '0')}\u00a0h\u00a0${String(date.getMinutes()).padStart(2, '0')}`
      : date.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const days = Math.round((day(new Date(now)) - day(date)) / 86_400_000)
  if (days <= 0) return now - date.getTime() < 120_000 ? t('time.just_now') : t('time.today', { time })
  if (days === 1) return t('time.yesterday', { time })
  if (days < 7) return t('time.days_ago', { days })
  return t('time.on_day', { day: date.toLocaleDateString(locale, { day: 'numeric', month: 'long' }) })
}

/** Noms des profils tels que le côté Rust les écrit (« Bureau · HEVC 4:4:4 » : barre, et dernière session de la 0.4.x). */
const profileNames: Record<string, string> = { Jeu: 'jeu', Bureau: 'bureau', Max: 'max', Auto: 'auto', Personnalisé: 'custom' }

/** « Bureau · HEVC 4:4:4 » dans la langue de l'interface. */
export const localLabel = (label: string) => {
  const [first, ...rest] = label.split(' · ')
  const key = profileNames[first]
  return key ? [t(`profiles.${key}`), ...rest].join(' · ') : label
}

/** Teinte de la signature d'un ordinateur, tirée de l'empreinte de son Admin. */
export const hue = (fp: string | null, salt = 0) => {
  let h = 2166136261 + salt
  for (const c of fp ?? 'kybernow') h = Math.imul(h ^ c.charCodeAt(0), 16777619)
  return Math.abs(h) % 360
}

// Prêt de l'ordinateur (KyberNow Share, docs/pret.md, textes de docs/link-ui.md « Prêt de l'ordinateur »).

/**
 * L'état de l'ordinateur d'un ami : ceux du cœur (`free` « Disponible », `busy` « Occupé », `lent` « Prêté à quelqu'un
 * d'autre », `locked` « Verrouillé », `off` « Prêt coupé »), `offline` (« Hors ligne »), `refused` (« Identifiant ou mot
 * de passe refusé. »), `unsupported` (Station trop ancienne), `password` (mot de passe ni retenu ni donné : il est
 * demandé à « Emprunter »), `unknown` (pas encore su).
 */
export type FriendState = 'free' | 'busy' | 'lent' | 'locked' | 'off' | 'offline' | 'refused' | 'unsupported' | 'password' | 'unknown'

/** Le créneau d'un compte d'ami, en secondes Unix : en cours (`now`), et le prochain. */
export type LendSlot = { now: boolean; next: { start: number; end: number } | null }

/**
 * Un ordinateur emprunté (`lend_friends`, événement `lend-friends`) : la carte « Ordinateur de {hôte} » de l'accueil,
 * gardée à part des ordinateurs appairés. `owner` : le prénom de l'hôte (ou le nom de l'ordinateur, ou son adresse).
 */
export type Friend = { id: string; owner: string; computer: string; login: string; remember: boolean; state: FriendState; slot: LendSlot | null; relay: boolean }

/**
 * `lend_invite` : le lien d'invitation, pour l'écran d'ajout. `host` : le prénom de l'hôte qu'il porte (« {hôte} vous
 * prête son ordinateur. ») ; `null` pour un lien d'avant (titre « Avec un compte d'ami »).
 */
export type LendInvite = { login: string; host: string | null; relay: boolean }

/** La session d'emprunt à ouvrir (`lend_connect`) : son titre « Ordinateur de {hôte} » et la teinte de son Admin. */
export type LoanReady = { id: string; title: string; host: string; fingerprint: string | null }

/** Réponse de `lend_borrow` et `lend_come_back` : le prêt démarre, ou « En attente de {hôte}… » (`lend_wait`). */
export type BorrowOutcome = ({ kind: 'ready' } & LoanReady) | { kind: 'pending'; wait: number; host: string }

/** Réponse de `lend_wait` (30 s au plus) ; le refus (« {hôte} a refusé. ») est l'erreur de la commande. */
export type LendWaitOutcome = { kind: 'waiting' } | ({ kind: 'ready' } & LoanReady) | { kind: 'cancelled' }

/** Un préavis de 2 minutes : sa raison, l'heure de la fin (secondes Unix) et son texte (celui du cœur). */
export type LendNotice = { reason: 'taken_back' | 'time_up' | 'slot_end' | 'slot_start'; at: number; text: string }

/** La barre de l'ami qui emprunte (`bar-shown`, événement `lend-borrow`) : « Prêté par {hôte} », la fin (`null` : « Jusqu'à ce que {hôte} reprenne »), le préavis. */
export type BorrowBar = { host: string; until: number | null; notice: LendNotice | null }

/** L'ami qui a l'ordinateur, chez l'hôte. */
export type LendBorrower = { name: string; kind: 'code' | 'friend' | 'slot'; app: string; away: boolean; since: number; until: number | null; steam: 'friend' | 'host'; connected: boolean }

/**
 * Une demande d'emprunt : « {prénom} veut emprunter l'ordinateur. », « Accepter », « Refuser » ; pendant un créneau
 * (`slot`), le texte du créneau et « Accepter » seul (l'ami passe avant l'hôte).
 */
export type LendRequest = { id: string; name: string; kind: 'code' | 'friend' | 'slot'; app: string; away: boolean; since: number }

/**
 * Le code de séance, comme le partage : « 123 456 », le lien des apps (QR code), l'adresse du client web (« Copier le
 * lien »), et son relais (`relay`, comme `Share.relay`).
 */
export type LendCode = { code: string; link: string; web: string; duration: number | null; steam: 'friend' | 'host'; expires: number; relay: RelayState | null; qr: ShareQr | null }

/**
 * Le panneau « Prêter l'ordinateur… » de l'hôte (`bar-shown`, événement `lend-state`, réponses des actions) :
 * `availability` (`unsupported` Station trop ancienne, `unavailable` prêt impossible sur cet ordinateur, `disabled` prêt
 * coupé dans Admin, `unknown` pas encore su), l'état
 * du prêt, l'ami qui a l'ordinateur, le préavis, les demandes et le code de séance.
 */
export type LendPanel = {
  availability: 'available' | 'unsupported' | 'unavailable' | 'disabled' | 'unknown'
  state: 'free' | 'preparing' | 'lent' | 'ending'
  borrower: LendBorrower | null
  notice: LendNotice | null
  requests: LendRequest[]
  code: LendCode | null
  /** La durée que propose l'ordinateur, en secondes ; `null` : jusqu'à ce qu'on reprenne. */
  duration?: number | null
}

/** Événements `lend-state` (le panneau de la session d'hôte `id`) et `lend-borrow` (la barre de la session d'emprunt `id`). */
export type LendStateEvent = { id: string; lend: LendPanel }
export type BorrowEvent = { id: string; borrow: BorrowBar }

/**
 * Enregistrement de la session (docs/link-ui.md « Enregistrement de la session ») : l'état et les textes du cœur
 * (`RecordingState::ui_json`), `{time}` et `{shortcut}` à remplir. `elapsed` : les secondes écoulées quand l'état est parti.
 */
export type RecordingTexts = {
  record: string
  pill: string
  record_tooltip: string
  stop_tooltip: string
  stop: string
  on_computer: string
  record_menu: string
  stop_menu: string
  guest_pill: string
  guest_tooltip: string
  disabled: string
}
export type RecordingView = { available: boolean; allowed: boolean; active: boolean; elapsed: number; texts: RecordingTexts }
/** `recording-state` : l'enregistrement de la session `id` (nul : la Station n'enregistre pas). */
export type RecordingEvent = { id: string; recording: RecordingView | null }


/** Un texte du cœur, `{time}` et `{shortcut}` remplis. */
export const fillRecording = (text: string, time: string, shortcut: string) => text.split('{time}').join(time).split('{shortcut}').join(shortcut)

/**
 * Quelqu'un attend une réponse de l'hôte, à l'accueil : une demande d'emprunt (`id`), ou un créneau qui commence (`slot`).
 * `ends` : quand la question s'en va (secondes Unix).
 */
export type HomeAsk = { id: string | null; name: string; slot: boolean; app: string; away: boolean; steam: 'friend' | 'host'; ends: number }
/** Un ordinateur demande cet écran (docs/ecran-en-plus.md) ; textes du cœur. `adds` : un autre appareil, pendant ma session. */
export type NearAsk = { id: string; computer: string; name: string; screen: boolean; place: 'left' | 'right'; title: string; text: string; origin: string; until: number; adds: boolean; /** Reprendre la session ouverte ici : trois réponses. */ bring?: boolean; /** Ce qui s'arrêtera si la session passe. */ stops?: string[]; never: string; once?: string; always?: string }
export type NearAnswer = 'once' | 'always' | 'no' | 'never'
/** `near` : la demande à montrer, les ordinateurs à qui proposer ce PC, et celui dont on attend l'écran. */
export type NearView = { ask: NearAsk | null; computers: string[]; waits: string | null; /** Change à chaque attente, même pour le même ordinateur. */ rank?: number; there?: NearThere[] }
/** Un autre appareil est en session sur cet ordinateur : sa ligne, « Reprendre ici », et si l'on attend sa réponse. */
export type NearThere = { id: string; /** L'appareil, quand on peut le dire. */ name?: string | null; line: string; bring: string; waiting: boolean }
/** La session continue sur un autre appareil (`to`), ou n'est pas passée ici. */
export type NearAside = { to: string | null; title: string; text: string }
export type NearTaker = { id: string; name: string; kind: string; busy: boolean }
/** `near-desk` : les autres appareils, vus de la session de cet ordinateur. */
export type NearDesk = { passes: boolean; devices: NearTaker[]; going: NearTaker | null; takes: { id: string; title: string; text: string } | null; help: string; nobody: string; busy: string }
/** Ce que la page posée sur l'image dit d'un écran en plus. */
export type NearBar = { text: string; stop: string; leaving: boolean; lost: string }
/** « Appareils acceptés ». */
export type NearLine = { key: string; name: string; detail: string; here: boolean }
export type NearWords = { title: string; help: string; drop: string; lines: NearLine[] }

/** L'accueil de l'hôte pendant un prêt : « Prêté à {prénom} » (jusqu'à `until`), « Reprise dans 1:42 » jusqu'à `notice_at`. */
export type HomeLend = { state: 'preparing' | 'lent' | 'ending'; name: string; since: number; until: number | null; connected: boolean; notice_at: number | null; notice: LendNotice['reason'] | null }

/**
 * La fin d'une session d'emprunt (dans `session-ended`) : la carte de fin avec le texte du prêt, ou `come_back`
 * (« Revenir », 15 min) ; `left` : l'ami a rendu l'ordinateur, pas de carte mais l'avis « Vous avez rendu l'ordinateur. ».
 */
export type LendEnd = { host: string; text: string | null; come_back: boolean; left: boolean }

/** « Durée » : 1, 2 (proposée) ou 4 heures, ou `null` (« Jusqu'à ce que je reprenne »), en secondes. */
export const lendDurations: (number | null)[] = [3600, 7200, 14400, null]

/** « 18 h », « 18 h 30 » ; “6 PM”, “6:30 PM” : l'heure de ce PC. */
export function clock(at: number) {
  const d = new Date(at * 1000)
  const h = d.getHours()
  const m = d.getMinutes()
  if (i18n.lang === 'fr') return m ? `${h}\u00a0h\u00a0${String(m).padStart(2, '0')}` : `${h}\u00a0h`
  const h12 = h % 12 || 12
  const suffix = h < 12 ? 'AM' : 'PM'
  return m ? `${h12}:${String(m).padStart(2, '0')}\u00a0${suffix}` : `${h12}\u00a0${suffix}`
}

/** « 1:42 » : le compte à rebours d'un préavis (jamais négatif). */
export function countdown(at: number, now = Date.now() / 1000) {
  const s = Math.max(0, Math.ceil(at - now))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}

/** « Encore 1 h 20 » / “1 h 20 left” : le temps restant d'un prêt. */
export const leftText = (until: number, now = Date.now() / 1000) => t('lend.left', { duration: duration(Math.max(1, Math.ceil((until - now) / 60)) * 60) })

/** « Votre créneau : mercredi, 14 h – 18 h » ou, pendant le créneau, « Votre créneau, jusqu'à 18 h ». */
export function slotText(slot: LendSlot | null) {
  if (!slot?.next) return null
  if (slot.now) return t('lend.slot_until', { time: clock(slot.next.end) })
  const day = new Date(slot.next.start * 1000).toLocaleDateString(i18n.lang === 'fr' ? 'fr-FR' : 'en-GB', { weekday: 'long' })
  return t('lend.slot_range', { day, start: clock(slot.next.start), end: clock(slot.next.end) })
}

/** Le texte de l'état d'un ordinateur emprunté (carte de l'accueil) ; `password` : rien à dire. */
export function friendStateText(s: FriendState) {
  switch (s) {
    case 'offline':
      return t('home.offline')
    case 'unknown':
      return t('common.searching')
    case 'refused':
      return t('lend.refused_credentials')
    case 'unsupported':
      return t('lend.unsupported')
    case 'password':
      return ''
    default:
      return t(`lend.state_${s}`)
  }
}

/**
 * Les feuilles du prêt côté ami (LendSheet.svelte) : lien d'invitation, mot de passe à redonner, préparation de
 * l'ordinateur pendant une autre session, attente de l'hôte, carte de fin.
 */
export type LendSheetKind =
  | { kind: 'invite'; link: string; invite: LendInvite }
  | { kind: 'password'; friend: Friend; refused?: string }
  | { kind: 'preparing'; host: string }
  | { kind: 'waiting'; wait: number; host: string }
  | { kind: 'end'; end: LendEnd }

// Consoles PlayStation (docs/playstation.md, textes de docs/link-ui.md « Consoles PlayStation »). Les
// identifiants de session d'une console sont `ps-<HOSTID>` : c'est aussi `PsConsole.id`.

export type PsModel = 'PS5' | 'PS4'
/** Un compte PlayStation Network gardé sur ce PC. `name` nul : compte d'une version précédente (« Compte PlayStation »). `consoles` : nombre de consoles associées avec lui. */
export type PsAccount = { id: string; name: string | null; consoles: number }
/** Une console qui répond (réseau, adresse retenue). `target` : à repasser tel quel à `ps_pair`. */
export type PsFound = { host_id: string; name: string; model: PsModel; address: string; state: 'ready' | 'standby' | 'unknown'; target: string; running_app: string | null }
/**
 * Une console gardée (associée au moins une fois). `status` : `searching` (« Recherche… »), `on` (« Allumée »),
 * `standby` (« En veille »), `offline` (« Hors ligne »), `away` (« Hors de chez vous » : par une Station et le relais).
 * `accounts` : les comptes associés (ordre des comptes) ; vide : « Associer » ; `chosen` : le compte choisi (puce).
 * `free_accounts` : comptes gardés pas encore associés à cette console (« Associer avec un autre compte »).
 * `custom` : réglages « Personnalisé » (sinon « Auto »). `waking` : « Réveil de la console… » ; `reaching` : hors de
 * chez soi, la Station est jointe (« Connexion à la console… »). `in_session` : sa partie est ouverte (« Afficher la session »).
 * `found` : sa dernière réponse (nul si elle ne répond pas), pour l'association.
 */
export type PsConsole = {
  id: string
  host_id: string
  name: string
  model: PsModel
  address: string
  status: 'searching' | 'on' | 'standby' | 'offline' | 'away'
  running_app: string | null
  accounts: { id: string; name: string | null }[]
  chosen: string | null
  free_accounts: number
  custom: boolean
  /** La puce « HDR » allumée (PS5 seulement ; montrée sur un écran HDR, avec `ThisPc.hdr`). */
  hdr: boolean
  waking: boolean
  reaching: boolean
  in_session: boolean
  found: PsFound | null
}
/** Tout l'état des consoles (`ps_state`, événement `ps-state`). `found` : TOUTES les consoles qui répondent (onglet PlayStation) ; `searched` : une recherche au moins a abouti. */
export type PsState = { accounts: PsAccount[]; consoles: PsConsole[]; found: PsFound[]; searched: boolean }

/** Réglages d'une console (JSON stable du cœur, apps/core/src/playstation/settings.rs). `upscale`/`sharpness` : gardés tels quels, jamais montrés (agrandissement : Apple seulement). `hdr` : gardé tel quel ; la puce « HDR » de l'accueil est `PsConsole.hdr` (demandée au lancement de la partie). */
export type PsSettings = {
  resolution: 'auto' | 'p1080' | 'p720' | 'p540' | 'p360'
  fps: number
  bitrate_kbps: number | null
  codec: 'auto' | 'h264' | 'h265'
  hdr: boolean
  fullscreen: boolean
  upscale: boolean
  sharpness: number
  rumble: number
  triggers: number
}
/** Une touche (usage USB HID, page 7 : la place de la touche) ou un bouton de la souris (0 gauche, 1 droit, 2 milieu, 3 et 4 latéraux). */
export type PsInput = { key: number } | { mouse: number }
/** Disposition du clavier et de la souris (apps/core/src/playstation/keymouse.rs `Layout`) : `bindings` en `[input, action]`. */
export type PsLayout = { bindings: [PsInput, string][]; mouse_stick: boolean; sensitivity: number; curve: number; deadzone: number; invert_y: boolean }
/** Les actions de la manette, dans l'ordre du cœur (`Action::ALL`) : l'ordre de la liste des réglages. */
export const psActions = ['left_stick_up', 'left_stick_down', 'left_stick_left', 'left_stick_right', 'cross', 'circle', 'square', 'triangle', 'l1', 'r1', 'l2', 'r2', 'l3', 'r3', 'dpad_up', 'dpad_down', 'dpad_left', 'dpad_right', 'options', 'create', 'ps', 'touchpad', 'right_stick_up', 'right_stick_down', 'right_stick_left', 'right_stick_right']
/** « Réactivité au départ » : Douce, Normale, Vive. */
export const psCurves = [1.2, 1.0, 0.8]
/** `ps_settings` : réglages, disposition, et le nom de chaque touche (usage HID → « Z », « Espace »… dans la disposition du clavier de ce PC, donné par Windows). */
export type PsSettingsView = { id: string; name: string; model: PsModel; settings: PsSettings; layout: PsLayout; key_names: Record<string, string> }
/** Un appareil qui attend un envoi (`ps_handoff_discover`) : `platform` `macos`, `ios`, `ipados`, `tvos`, `windows`, `linux`, `steamdeck`, `raspberrypi`, `android`, `androidtv`, `webos` ; `address` « ip:port ». */
export type PsWaiting = { name: string; platform: string; address: string }
/** Événement `ps-handoff` (attente d'un envoi, « Recevoir d'un autre appareil ») : reçu (`text` : « 2 comptes et 1 console reçus. »), nouveau code (après 3 échecs), expiré (5 min). */
/** `code` : déjà mis en forme par l'app (« 482 913 », `format_code` du cœur). */
export type PsHandoffEvent = { event: 'received'; text: string } | { event: 'new_code'; code: string } | { event: 'expired' }
/** Barre d'une partie (dans `bar-shown`, champ `console`, et événement `ps-bar`) : `pad` une manette est branchée (pas de « Prendre la souris ») ; `captured` souris prise ; `muted` ; `fullscreen` ; `pad_mode` la barre est pilotée par la manette (ouverte par Options + Create + L1 + R1). */
export type PsBar = { id: string; name: string; pad: boolean; captured: boolean; muted: boolean; fullscreen: boolean; pad_mode: boolean }
/** Événement `ps-stats` (une fois par seconde pendant une partie) : ce qui est demandé à la console, ce qui est reçu dans la seconde, et les pertes depuis le début de la partie. */
export type PsStats = { id: string; width: number; height: number; fps_asked: number; hevc: boolean; hdr: boolean; target_kbps: number; fps: number; mbps: number; lost: number; recovered: number }
/** Événement `ps-bar-nav` : barre ouverte par la manette, une touche de navigation. */
export type PsBarNav = { id: string; key: 'left' | 'right' | 'up' | 'down' | 'accept' | 'back' }
/** Réponse de `ps_login` et `ps_account_manual` : le compte gardé (`existed` : « Ce compte est déjà là. »). */
export type PsKept = { account: PsAccount; existed: boolean }

const bare = (f?: string | null) => (f ?? '').toLowerCase().replace(/^sha256|[^0-9a-f]/g, '')
/** Le même ordinateur, déjà là : même adresse, ou même empreinte à une autre adresse. */
/** Annoncée, elle doit être celle que l'ordinateur montre. */
export const samePrint = (said: string | null | undefined, seen: string | null | undefined) => !bare(said) || bare(said) === bare(seen)
export const sameComputer = (c: { host: string; port: number; fingerprint?: string | null }, x: { host: string; port: number; fingerprint: string | null }) => (c.host === x.host && c.port === x.port) || (!!bare(x.fingerprint) && bare(c.fingerprint) === bare(x.fingerprint))

/** Une session de console (`ps-<HOSTID>`) plutôt que d'ordinateur. */
export const isConsoleId = (id: string | null | undefined) => !!id && id.startsWith('ps-')

/** L'état d'une console gardée, comme l'accueil le dit : « Allumée », « En veille », « Hors ligne », « Recherche… », « Hors de chez vous ». */
export function psStatusText(c: Pick<PsConsole, 'status'>) {
  switch (c.status) {
    case 'on':
      return t('ps.on')
    case 'standby':
      return t('ps.standby')
    case 'offline':
      return t('home.offline')
    case 'away':
      return t('home.away')
    default:
      return t('common.searching')
  }
}

/** Le nom d'un compte : son pseudo, ou « Compte PlayStation » (compte d'une version précédente). */
export const psAccountName = (a: { name: string | null }) => a.name || t('ps.legacy_account')

/** « 2 consoles », « 1 console », « Aucune console ». */
export const psAccountCount = (n: number) => (n === 0 ? t('ps.accounts_none') : n === 1 ? t('ps.accounts_one') : t('ps.accounts_other', { n }))
export const psConsoleCount = (n: number) => (n === 0 ? t('ps.consoles_none') : n === 1 ? t('ps.consoles_one') : t('ps.consoles_other', { n }))

/**
 * Ce qu'il faut à l'association d'une console gardée : sa dernière réponse, sinon ce qu'on en sait (cible par défaut
 * de son modèle quand l'app n'en a pas retenu).
 */
export function psTarget(c: PsConsole): PsFound {
  const f = c.found ?? { host_id: c.host_id, name: c.name, model: c.model, address: c.address, state: 'unknown' as const, target: '', running_app: null }
  return f.target ? f : { ...f, target: f.model === 'PS4' ? 'ps4_v10' : 'ps5_v1' }
}

/** Réglages « Personnalisé » : définition, images par seconde, débit ou format s'écartent d'Auto (`is_custom` du cœur). */
export const psIsCustom = (s: PsSettings) => s.resolution !== 'auto' || s.fps !== 60 || s.bitrate_kbps != null || s.codec !== 'auto'

/** Débit d'Auto pour une définition, en kbit/s (comme le cœur : 15 Mbit/s en 1080p). */
export const psAutoBitrate = (r: PsSettings['resolution']) => ({ p720: 10_000, p540: 6_000, p360: 2_000 })[r as 'p720'] ?? 15_000

/** « Auto », « 1080p »… */
export const psResolutionLabel = (r: PsSettings['resolution']) => (r === 'auto' ? t('ps.auto') : r.slice(1) + 'p')

/** Le nom d'une plateforme (« Envoyer à un appareil ») : « Mac », « Apple TV », « LG »… ; inconnue, telle quelle. */
const platformNames: Record<string, string> = {
  macos: 'Mac',
  ios: 'iPhone',
  ipados: 'iPad',
  tvos: 'Apple TV',
  windows: 'PC',
  linux: 'Linux',
  steamdeck: 'Steam Deck',
  raspberrypi: 'Raspberry Pi',
  android: 'Android',
  androidtv: 'Android TV',
  webos: 'LG',
}
export const psPlatform = (p: string) => platformNames[p] ?? p

/** Identifiant de compte saisi à la main : 8 octets en base64 (12 caractères). */
export function psValidId(id: string) {
  const s = id.trim()
  if (!/^[A-Za-z0-9+/]{11}=$/.test(s)) return false
  try {
    return atob(s).length === 8
  } catch {
    return false
  }
}

/** Les trois lignes des statistiques d'une partie : demandé, reçu, pertes (depuis le début de la partie). */
export function psStatsLines(s: PsStats) {
  const asked = [`${s.width} × ${s.height}`, t('ps.fps', { n: s.fps_asked }), s.hevc ? 'H.265' : 'H.264', ...(s.hdr ? ['HDR'] : []), t('ps.stats_asked', { mbps: Math.round(s.target_kbps / 1000) })]
  return [
    asked.join(' · '),
    t('ps.stats_received', { fps: Math.round(s.fps), mbps: ms(s.mbps, 1) }),
    t('ps.stats_losses', { lost: s.lost, repaired: s.recovered }),
  ]
}

/** Même touche ou même bouton. */
export const psSameInput = (a: PsInput, b: PsInput) => ('key' in a && 'key' in b && a.key === b.key) || ('mouse' in a && 'mouse' in b && a.mouse === b.mouse)

/** Les touches d'une action, dans l'ordre de la disposition. */
export const psInputsOf = (l: PsLayout, action: string) => l.bindings.filter(([, a]) => a === action).map(([i]) => i)

/**
 * Lie `input` à `action` (à la place de `replacing`, sinon en plus) ; une touche déjà prise ailleurs y est retirée
 * (`PSLayout.bind` de l'app Mac).
 */
export function psBind(l: PsLayout, input: PsInput, action: string, replacing: PsInput | null): PsLayout {
  const list = l.bindings.map(([i, a]) => [i, a] as [PsInput, string])
  const at = replacing ? list.findIndex(([i, a]) => psSameInput(i, replacing) && a === action) : -1
  if (at >= 0) list[at] = [input, action]
  else list.push([input, action])
  const mine = at >= 0 ? at : list.length - 1
  return { ...l, bindings: list.filter(([i], n) => n === mine || !psSameInput(i, input)) }
}

/** Retire `input` de `action`. */
export const psUnbind = (l: PsLayout, input: PsInput, action: string): PsLayout => ({ ...l, bindings: l.bindings.filter(([i, a]) => !(a === action && psSameInput(i, input))) })

/** Le bouton de la souris d'un `MouseEvent.button` : 0 gauche, 2 droit → 1, 1 milieu → 2, 3 et 4 latéraux. */
export const psMouseButton = (button: number) => ({ 0: 0, 2: 1, 1: 2, 3: 3, 4: 4 })[button as 0] ?? null

/** `KeyboardEvent.code` (la place de la touche) → usage USB HID (page 7), comme le cœur les lit. */
export const codeToUsage: Record<string, number> = (() => {
  const m: Record<string, number> = {}
  for (let i = 0; i < 26; i++) m[`Key${String.fromCharCode(65 + i)}`] = 0x04 + i
  for (let i = 1; i <= 9; i++) m[`Digit${i}`] = 0x1d + i
  m.Digit0 = 0x27
  for (let i = 1; i <= 12; i++) m[`F${i}`] = 0x39 + i
  for (let i = 13; i <= 24; i++) m[`F${i}`] = 0x68 + i - 13
  for (let i = 1; i <= 9; i++) m[`Numpad${i}`] = 0x58 + i
  Object.assign(m, {
    Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c,
    Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f, BracketRight: 0x30, Backslash: 0x31, IntlHash: 0x32,
    Semicolon: 0x33, Quote: 0x34, Backquote: 0x35, Comma: 0x36, Period: 0x37, Slash: 0x38,
    CapsLock: 0x39, PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48, Insert: 0x49, Home: 0x4a, PageUp: 0x4b,
    Delete: 0x4c, End: 0x4d, PageDown: 0x4e, ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
    NumLock: 0x53, NumpadDivide: 0x54, NumpadMultiply: 0x55, NumpadSubtract: 0x56, NumpadAdd: 0x57, NumpadEnter: 0x58,
    Numpad0: 0x62, NumpadDecimal: 0x63, IntlBackslash: 0x64, ContextMenu: 0x65, NumpadEqual: 0x67, NumpadComma: 0x85,
    IntlRo: 0x87, KanaMode: 0x88, IntlYen: 0x89, Convert: 0x8a, NonConvert: 0x8b,
    ControlLeft: 0xe0, ShiftLeft: 0xe1, AltLeft: 0xe2, MetaLeft: 0xe3, ControlRight: 0xe4, ShiftRight: 0xe5, AltRight: 0xe6, MetaRight: 0xe7,
  })
  return m
})()

/** Événement `sticks` : les manettes de ce PC, page « Manettes » ouverte (docs/manettes.md). Positions de -1 à 1, zones en pour cent. */
export type SticksView = {
  /** Change quand une mesure en cours a été oubliée. */
  round: number
  /** `link` (« USB ») : les maquettes seulement, Windows ne le dit pas. */
  pads: { id: number; name: string; sony: boolean; battery: number | null; link?: string }[]
  pad: number | null
  ready: boolean
  sticks: [number, number, number, number]
  triggers: [number, number]
  down: string[]
  one: boolean
  drifts: 'left' | 'right' | null
  grew: 'left' | 'right' | null
  measure: 'going' | 'zone' | 'worn' | null
  done: number
  held: boolean
  zones: [number, number]
}
