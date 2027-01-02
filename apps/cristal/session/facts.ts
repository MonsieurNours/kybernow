// Ce que les commandes en session montrent (`…Facts`) et ce qu'elles demandent (`Ask`). Rien ici ne
// connaît Tauri, le navigateur ou la session : chaque app fait le pont (docs/link-ui.md, « La session »).

import type { Tint } from '../../../brand/v3/produits/web/symboles.js'

/** Les panneaux, dans l'ordre de la barre : le contenu entre du côté du bouton choisi. */
export const PANELS = ['computer', 'stats', 'picture', 'sound', 'controls', 'share', 'leave'] as const
export type Panel = (typeof PANELS)[number]
/** Une page dans un panneau : ajouter un écran, continuer ailleurs. */
export type SubPage = 'display' | 'elsewhere'

/** Un choix ; `why` : impossible, barré, avec sa raison. */
export type Option<T extends string | number = string> = { value: T; label: string; why?: string }
/** `value` nul : aucun des choix n'est celui en cours. */
export type Pick<T extends string | number = string> = { options: Option<T>[]; value: T | null; help?: string; warn?: boolean }
export type Flip = { on: boolean; help?: string; why?: string; warn?: boolean }

export type Role = 'host' | 'guest' | 'friend' | 'console'
export type LinkState = 'ok' | 'weak' | 'cut'

export type BarFacts = {
  /** Le nom de l'ordinateur ou de la console, pour les titres. */
  name: string
  /** Ce que la barre écrit : le nom, « Invité sur… », « Prêté par… ». */
  title: string
  /** Sous le nom : « Connexion directe », « Par le relais », le rôle, le temps qui reste. */
  under: string
  /** `rubis` : une partie sur une console. */
  tint: Tint | 'rubis'
  role: Role
  /** Le nom n'ouvre rien : cette app n'a ni autre écran ni autre ordinateur à proposer ici. */
  fixed?: boolean
  link: LinkState
  /** La latence du moment, unité comprise. */
  latency: string
  /** Les groupes montrés : leur état, et ce qui demande un regard (`alert`). */
  picture: string
  sound: string
  muted: boolean
  /** Absent : ce rôle ne commande rien. */
  controls?: string
  share?: { state: string; alert: boolean }
  /** Le temps d'enregistrement ; `locked` : la raison pour qui ne peut pas l'arrêter. */
  recording?: { time: string; locked?: string }
  mic?: Flip
  camera?: Flip
  /** Au toucher : le clavier de l'appareil, et la manette à l'écran. */
  keyboard?: Flip
  pad?: Flip
  /** Partie sur une console : prendre la souris, et mettre en veille. */
  capture?: boolean
  rest?: boolean
  leave: string
  /** Partir demande une question d'abord. */
  asks: boolean
}

export type ProfileName = 'game' | 'desktop' | 'max' | 'auto'
export type Slide = { value: number; min: number; max: number; step: number; text: string }

export type PictureFacts = {
  /** Le profil, ou celui d'où viennent les réglages faits à la main (`changed` réglages). */
  profile: ProfileName | null
  /** Les profils proposés ; absents : les quatre. Un réglage absent (débit adaptatif, couleurs…) ne se montre pas. */
  profiles?: ProfileName[]
  changed: number
  received: string[]
  restarting: boolean
  bitrate: { auto: boolean; mbps: number; max: number }
  adaptive?: Flip
  /** Agrandir l'image ; absent tant que l'app ne sait pas le faire. */
  upscale?: Flip & { sharpness: number }
  format: Pick
  colours?: Pick<number>
  size?: Pick<number>
  /** « Adapter l'écran » : la fenêtre a changé, l'ordinateur attend l'accord. */
  fit?: string
  custom?: Pick<number>
  pace?: Pick<number>
  displays?: Pick<number>
}
/** L'image d'un invité (qualité), d'un ami (HDR seulement), d'une partie (réglages de la suivante). */
export type GuestPicture = { quality: Pick; screen?: Pick<number>; received: string[]; restarting: boolean }
export type FriendPicture = { hdr?: Flip; received: string[]; restarting: boolean }
export type ConsolePicture = { received: string[]; upscale?: Flip & { sharpness: number }; size: Pick<number>; pace: Pick<number>; format?: Pick<number>; formatNote?: string }

export type SoundFacts = {
  channels?: Pick<number>
  mute?: Flip
  keep?: Flip
  mic?: Flip
  camera?: Flip
  sources?: Pick
}

export type Pad = { id: string; name: string; detail: string; seen?: Pick; works?: { label: string; note?: string; ok: boolean }[]; note?: string }
export type ControlsFacts = {
  keys: { id: string; name: string; does: string }[]
  mouse?: Pick
  /** Au toucher : pavé tactile ou toucher direct, et le clavier qui s'ouvre tout seul. */
  touch?: Pick
  autoKeyboard?: Flip
  /** La manette à l'écran, et le retour haptique : absents tant que l'app ne les a pas. */
  screenPad?: Pick
  haptics?: Flip
  pen?: Pick
  controlIsCommand?: Flip
  immersive?: Pick
  menu?: 'bar' | 'button'
  clipboard?: Flip
  pads: Pad[]
  padsNote?: string
}
export type ConsoleControls = { pad: boolean; rumble: number; triggers: number; capture: boolean; keys: boolean }

export type ComputerFacts = {
  displays: { id: number; name: string; size: string }[]
  shown: number | null
  /** Adapter la définition, la remettre. */
  offers: { id: string; label: string }[]
  /** Un écran de plus : une page le propose ; `added` : l'appareil qui sert d'écran. */
  extra?: { devices: Device[]; waiting?: Device; added?: Device; side: 'left' | 'right' }
  /** `what` absent : toute la session, sans choix. `help` : ce qui passe ; `nobody` : aucun appareil prêt. */
  elsewhere?: { devices: Device[]; waiting?: Device; help?: string; nobody?: string; what?: 'all' | 'window'; windows: Option<number>[]; window: number; sent?: { window: string; device: string } }
  others: { id: string; name: string; state: string; tint: 'spectre' | 'glacier'; alive: boolean; action?: string }[]
  /** Quatre ordinateurs ouverts : la raison sous la liste. */
  full: boolean
  settings: boolean
  /** Le refus de la dernière demande (réveil, connexion). */
  refusal?: string
}
export type Device = { id: string; name: string; icon: 'laptop' | 'tv' | 'tablet' | 'phone'; /** Pris : pourquoi, à la place du choix. */ busy?: string }

export type Step = { place: 'computer' | 'network' | 'here'; name: string; ms: number | null; help: string }
/** `crosses` : la mesure passe sur le repère (la latence) ; son nom se met alors dessous. */
export type Curve = { name: string; values: (number | null)[]; guide: number; guideName: string; crosses?: boolean; text: (v: number) => string }
export type StatsFacts = {
  latency: number | null
  /** La durée d'une image à la cadence en cours. */
  frame: number
  steps: Step[]
  curves: Curve[]
  rows: [string, string][]
  pinned: boolean
  /** « Connexion directe », hors de chez soi. */
  direct?: Flip
  /** Un invité par le relais : sa ligne sans interrupteur. */
  relayed?: string
}

export type Guest = { id: string; name: string; role: string; detail: string; pads: boolean; keyboard: boolean }
export type Asking = { id: string; title: string; detail: string; locked?: string }
export type ShareTab = 'share' | 'lend' | 'record'
export type ShareFacts = {
  tab: ShareTab
  /** L'onglet ne marche pas : pourquoi. */
  refused?: string
  error?: string
  busy: boolean
  /** Le lien par le relais se prépare : « Copier le lien » attend. */
  waiting: boolean
  note?: string
  copied?: 'ok' | 'fail'
  code?: string
  link?: string
  /** Le QR code : un carré de `n` modules et son tracé. */
  qr?: { n: number; d: string }
  requests: Asking[]
  guests: Guest[]
  /** Les quatre places sont prises. */
  full?: string
  speak?: boolean
  duration: number
  steam: number
  recording?: string
}

export type LeaveFacts = { recording?: string; guests: number; friend?: string }

export type NoticeButton = { label: string; run: () => void; primary?: boolean }
export type NoticeFacts = {
  text: string
  title?: string
  icon?: string
  tone?: '' | 'averti' | 'rouge'
  /** Les quatre touches de la manette, à la place de `{c}` dans le texte. */
  pads?: string[]
  buttons?: NoticeButton[]
  ms?: number
  low?: boolean
  /**
   * Une question qui a son heure, en grand dans le coin de l'image. `{t}` dans le titre : le temps qui reste jusqu'à `ends`
   * (millisecondes), sur `of` secondes. `brief` : un avis sans réponse, sur une ligne.
   */
  ask?: { who?: string; strong?: boolean; ends?: number; of?: number; brief?: boolean }
}
/** Une fenêtre au centre de l'image : on y répond. */
export type CardFacts = {
  kind: 'cut' | 'elsewhere' | 'away'
  title: string
  text: string
  state?: string
  /** Le compte à rebours, en secondes, sur `of`. */
  left?: { seconds: number; of: number }
  recording?: string
  buttons: NoticeButton[]
}
export type ShortcutSection = { title: string; text?: string; items: { keys: string; label: string; pads?: string[] }[] }
export type ShortcutFacts = { left: ShortcutSection[]; right: ShortcutSection[] }

/** Tout ce que la page peut lire ; un panneau absent ne s'ouvre pas. */
export type SessionFacts = {
  bar: BarFacts
  menu: 'bar' | 'button'
  picture?: PictureFacts
  guestPicture?: GuestPicture
  friendPicture?: FriendPicture
  consolePicture?: ConsolePicture
  sound?: SoundFacts
  controls?: ControlsFacts
  consoleControls?: ConsoleControls
  computer?: ComputerFacts
  stats?: StatsFacts
  share?: ShareFacts
  leave?: LeaveFacts
}

/** Ce que la page demande ; l'app répond en changeant les faits. */
export type Ask =
  | { do: 'profile'; value: ProfileName }
  | { do: 'back-to-profile' | 'bitrate-auto' | 'all-settings' | 'computer-settings' }
  | { do: 'bitrate'; value: number }
  | { do: 'adaptive' | 'upscale' | 'mute' | 'keep' | 'mic' | 'camera' | 'command' | 'clipboard' | 'keyboard' | 'pad' | 'haptics' | 'auto-keyboard' | 'pin' | 'direct' | 'speak' | 'friend-hdr'; on: boolean }
  | { do: 'fit' }
  | { do: 'sharpness' | 'colours' | 'size' | 'custom' | 'pace' | 'displays' | 'channels' | 'guest-screen' | 'display' | 'window' | 'duration' | 'steam'; value: number }
  | { do: 'format' | 'quality' | 'source' | 'key' | 'mouse' | 'touch' | 'screen-pad' | 'pen' | 'immersive' | 'offer' | 'other'; value: string }
  | { do: 'console-size' | 'console-pace' | 'console-format' | 'rumble' | 'triggers'; value: number }
  | { do: 'menu'; value: 'bar' | 'button' }
  | { do: 'pad-seen'; pad: string; value: string }
  | { do: 'tab'; value: ShareTab }
  | { do: 'code' | 'copy' | 'stop-sharing' | 'lend-code' | 'cancel-lend' | 'record' | 'capture' | 'rest' | 'fullscreen' | 'console-keys' | 'leave' | 'give-back' }
  | { do: 'answer'; id: string; yes: boolean }
  | { do: 'right'; id: string; right: 'pads' | 'keyboard' }
  | { do: 'remove'; id: string }
  | { do: 'extra-device' | 'elsewhere-device'; value: string }
  | { do: 'extra-cancel' | 'extra-remove' | 'elsewhere-cancel' | 'window-back' }
  | { do: 'extra-side'; value: 'left' | 'right' }
  | { do: 'elsewhere-what'; value: 'all' | 'window' }
export type Asks = (a: Ask) => void
