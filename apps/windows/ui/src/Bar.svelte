<!--
  Barre de session : fenêtre transparente au-dessus de la session, montrée
  quand le pointeur reste contre le bord haut (l'app décide : src/window.rs),
  cachée 0,4 s après qu'il l'a quittée, jamais pendant qu'un de ses menus est
  ouvert (le clavier revient alors à la session). La même barre que sur Mac
  (docs/link-ui.md « Barre de session », SessionChrome.swift) : symbole et nom
  de l'ordinateur, « Ordinateurs », « Partager », « Prêter l'ordinateur… »,
  « Par le relais » | mesures (un clic ouvre « Statistiques »,
  lib/StatsPanel.svelte) | profil, son (« Garder le son » à deux sessions),
  souris, « Touches » (Windows), presse-papiers | « Raccourcis », plein écran,
  « Se déconnecter ». Des puces : icône, libellé, ▾ ; étroite (icônes seules) quand
  elle ne tient pas dans la session. Les avis brefs s'affichent dans une
  capsule seule, sans la barre. Un menu ouvert fait grandir la fenêtre vers le
  bas le temps de son affichage. Elle dit sa largeur à l'app, qui en fait la
  zone du bord haut où le pointeur l'ouvre et la largeur de sa fenêtre.

  KyberNow Share (docs/link-ui.md « Partage ») : pour une session d'hôte,
  « Partager » (icône de partage, comme les autres menus) ouvre le partage et son
  panneau (code, « Copier le lien », QR code, invités et leurs actions, « Nouveau
  code », « Arrêter le partage »), et une pastille « 2 invités » le rouvre ; impossible
  (Station trop ancienne, partage coupé), il est estompé : à la souris sans effet, avec la
  raison en infobulle ; au toucher, il ouvre le panneau réduit à la raison. Pour une session d'invité,
  la barre est réduite : son rôle (« Spectateur », « Joueur »), les statistiques,
  « Touches » et la souris seulement avec le clavier et la souris, le plein écran,
  « Quitter le partage » ; ni profil ni « Ordinateurs ». Sa « Qualité de l'image »
  (à la place du profil) montre la qualité reçue (« 1080p · 60 Hz ») et se change :
  « Auto », « Comme l'hôte », « 4K · 60 Hz », « 1080p · 60 Hz », « 720p · 30 Hz » (l'image de l'invité
  seulement, jamais celle de l'hôte). Un changement de rôle ou d'image (« Image allégée
  pour suivre. ») s'affiche quelques secondes dans la capsule d'un avis (sans prendre le
  clavier à la session). Dans le panneau de l'hôte, la
  qualité d'un invité est sous son nom quand ce n'est pas celle de l'hôte (lecture seule).

  Hors de chez vous (docs/relais.md) : une session qui passe par le relais montre la puce « Par le
  relais », dans la partie toujours visible de la barre. Dans le panneau de l'hôte, les invités
  venus par le relais sont acceptés un à un : la liste « Demandes » (« {prénom} demande à
  rejoindre », « {app} · hors de chez vous », « Accepter », « Refuser ») est au-dessus des
  invités, et une pastille « 1 demande » à côté de « 2 invités » rouvre le panneau ; un invité
  venu par le relais le dit après son app (« hors de chez vous »). L'aide dit « Sur le même réseau ou
  ailleurs » quand le relais tient le code, et « Pas encore joignable hors de chez vous. » quand il
  ne répond pas.

  Plusieurs ordinateurs (docs/plusieurs-ordinateurs.md) : une seule barre, qui
  sert la session de la fenêtre où elle s'ouvre (`id`) ; ses commandes et ses
  mesures sont celles de cette session. Le menu « Ordinateurs », présenté comme
  le menu « Touches » et absent sans autre ordinateur, liste les autres
  ordinateurs : un clic ouvre une session de plus (dans sa fenêtre), réveille
  un ordinateur hors ligne, ou montre la fenêtre d'un ordinateur déjà en
  session (coché, « Afficher »). « Garder le son » à partir de deux sessions.

  Prêt de l'ordinateur (docs/link-ui.md « Prêt de l'ordinateur ») : pour une session d'hôte,
  « Prêter l'ordinateur… » (icône de clé, comme les autres menus) ouvre son panneau : la durée
  (« 1 heure », « 2 heures », « 4 heures », « Jusqu'à ce que je reprenne »), le compte Steam,
  « Créer un code », puis le code, « Copier le lien » et le QR code comme le partage, « Pour une
  séance, valable 24 h. », « Votre session se fermera quand votre ami arrivera. », « Annuler le
  code » ; l'avertissement de confiance la première fois ; les demandes (« {prénom} veut emprunter
  l'ordinateur. », « Accepter », « Refuser », « Votre session va se fermer. ») avec leur pastille
  et leur avis bref. Station trop ancienne ou prêt coupé dans Admin : estompé, avec la raison.
  Pour l'ami qui emprunte, la barre est réduite : « Prêté par {hôte} », le temps restant
  (« Encore 1 h 20 », « Jusqu'à ce que {hôte} reprenne »), les statistiques, le son, le plein écran,
  la souris et les touches, et « Rendre l'ordinateur » (confirmation : « Rendre l'ordinateur à
  {hôte} ? ») ; ni profil de la Station, ni partage, ni « Ordinateurs ». Le préavis de 2 minutes
  s'affiche comme un avis bref.

  Enregistrement de la session (docs/link-ui.md « Enregistrement de la session ») : pour une session d'hôte
  face à une Station qui enregistre, « Enregistrer » (un rond plein) après « Prêter l'ordinateur… » ; pendant,
  la pastille rouge « Enregistrement · 02:14 » à sa place, le rond qui bat (fixe quand Windows demande moins
  d'animations), un clic l'arrête ; barre étroite : « 02:14 » seul. Coupé dans Admin : estompé, la raison en
  infobulle (au toucher, en avis). Un invité voit la pastille « Enregistrement », sans action ; l'ami qui
  emprunte ne voit rien. Les textes sont ceux du cœur (`recording-state`, `bar-shown`), le temps compte chaque
  seconde à partir de `elapsed`. Une Station qui n'enregistre pas : rien.

  Raccourcis (docs/link-ui.md « Raccourcis ») : le bouton « Raccourcis » (point d'interrogation dans un rond, juste avant
  le plein écran, aussi pour l'invité, l'ami et une partie ; dans « Plus » juste avant « Plein écran »), Ctrl+Alt+Maj+/
  et « Raccourcis » du menu de l'icône ouvrent la liste du cœur (lib/ShortcutsPanel.svelte). La fenêtre de la barre
  couvre alors l'image de la session (`bar_cover`, transparente) et la liste s'y centre ; elle garde le clavier (rien ne
  part à l'ordinateur ni à la console) ; Échap, la croix, le même raccourci ou un clic à côté la ferment.

  Consoles PlayStation (docs/link-ui.md « Consoles PlayStation », « Barre de la partie ») : la même
  barre, avec ce qui a du sens pour une console (`console` dans `bar-shown`, événement `ps-bar`) : son
  nom, les statistiques (un clic ouvre les mesures de la partie : demandé, reçu, pertes, chemin), « Par
  le relais », le son, la souris (absente avec une manette branchée), « Réglages de {nom} », le plein
  écran, « Mettre la console en veille » et « Se déconnecter ». Ni profil, ni touches, ni partage, ni
  prêt, ni « Ordinateurs ». Ouverte par la manette (Options + Create + L1 + R1), la manette la pilote
  (`ps-bar-nav` : un anneau passe d'un élément à l'autre, Croix choisit, Rond referme) et un bandeau
  le dit sous la barre.
-->
<script lang="ts">
  import { menuKeys } from './lib/menukeys'
  import { onMount, tick, untrack, type Snippet } from 'svelte'
  import Icon from './lib/Icon.svelte'
  import StatsPanel from './lib/StatsPanel.svelte'
  import ShortcutsPanel from './lib/ShortcutsPanel.svelte'
  import Mark from './lib/Mark.svelte'
  import Segmented from './lib/Segmented.svelte'
  import Switch from './lib/Switch.svelte'
  import LendPanelView from './bar/LendPanel.svelte'
  import SharePanel from './bar/SharePanel.svelte'
  import { contentBottom, nextShape, oneAtATime } from './bar/fit'
  import PsBarView, { type PsItem } from './bar/PsBar.svelte'
  import type { BarHdr, BarMic, BarPen, Chosen, PenMode, PyroWaveBanner, PsBar, PsBarNav, PsStats, ShortcutSheet, ShortcutTexts } from './lib/api'
  import { psStatsLines } from './lib/api'
  import type { AppInfo, BarComputer, BorrowBar, BorrowEvent, GuestBar, KeepSound, LendPanel, LendRequest, LendStateEvent, RecordingEvent, RecordingView, RouteEvent, RouteView, SessionStats, Share, ShareGuest, ShareImageEvent, ShareQr, ShareQuality, ShareRequestEvent, ShareRole, ShareRoleEvent, ShareStateEvent, Stats } from './lib/api'
  import { fillRecording, invoke, leftText, lendDurations, listen, ms, roleKbm, roleOf, rolePads, rolePlays, shareQualities, sinceText } from './lib/api'
  import { setLang, t } from './lib/i18n/index.svelte'
  import { relayPhase, type RelayPhase } from './lib/relay.svelte'

  /** L'ordinateur de la session que la barre sert (`guest-N` pour une session d'invité). */
  let id = $state('')
  let stats = $state<Stats | null>(null)
  let label = $state('')
  let profile = $state('')
  /** Les réglages s'écartent du profil : « Personnalisé ». */
  let custom = $state(false)
  let menu = $state<Menu | null>(null)
  type Menu = 'profile' | 'mouse' | 'keys' | 'computers' | 'share' | 'quality' | 'lend' | 'giveback' | 'stats' | 'screen' | 'camera' | 'more' | 'shortcuts'
  /** Les commandes que le menu « Plus » prend, une à une, dans cet ordre (docs/link-ui.md, « Menu « Plus » »). */
  type Overflow = 'computers' | 'keys' | 'mouse' | 'keep_sound' | 'mic' | 'camera' | 'clipboard' | 'shortcuts' | 'fullscreen'
  /**
   * Ce que montre la fenêtre de la barre : la barre (ouverte au pointeur, par « Statistiques », par une capsule
   * choisie), ou la capsule d'un avis bref seule, en haut de l'image (docs/link-ui.md « Barre de session »).
   */
  let view = $state<'bar' | 'capsule'>('bar')
  /** Le nom de l'ordinateur à côté du symbole (« Invité sur {nom} » pour un invité). */
  let title = $state('')
  /** Le réglage « Souris » de l'ordinateur : le menu Souris le coche. */
  let mouseSetting = $state<'auto' | 'bureau' | 'jeu'>('auto')
  /** Presse-papiers partagé : la pastille, estompée sinon. */
  let clipboard = $state(false)
  /** L'ordinateur est une Station Mac : le menu Touches propose ses touches (« ⌘ ⇥ »…). */
  let mac = $state(false)
  /** Le système de la Station (`windows`, `mac`, `other`) : l'avertissement du prêt le dit. */
  let lendWarning = $state('')
  /** La place de la barre (points) : la largeur de la session, bornée par sa fenêtre. */
  let room = $state(1240)
  /**
   * Ouverte par le « Bouton flottant » (docs/link-ui.md, « Bouton flottant », « Clic ») : la barre en colonne, à droite
   * du bouton (`right`) ou à gauche ; mêmes éléments, même ordre, empilés, l'ordinateur et les mesures en tête ; ses
   * menus s'ouvrent à côté de leur ligne, du même côté (de l'autre s'ils sortiraient de l'image).
   */
  let column = $state<{ right: boolean } | null>(null)
  /** Où est la colonne dans la fenêtre de la barre et sa hauteur visible, en points (`bar-column-at`). */
  let columnAt = $state({ x: 6, y: 6, height: 0 })
  /** La taille de la colonne déjà dite à l'app (`bar_column`). */
  let sentColumn = ''
  /** Barre étroite : les puces perdent leur texte (sauf le profil), les pastilles se réduisent au nombre. */
  let compact = $state(false)
  /** Commandes passées dans le menu « Plus » (les premières d'`overflowItems`) : la barre étroite ne tenait toujours pas. */
  let overflow = $state(0)
  /**
   * La barre étroite ne tient toujours pas, « Plus » plein : elle se serre par crans, rien ne disparaît. 1 : la courbe
   * des mesures ; 2 : le texte de la puce ambre de PyroWave et de « Enregistrement » (invité) ; 3 : celui de « Se
   * déconnecter », « Quitter le partage », « Rendre l'ordinateur » ; 4 : le nom de l'ordinateur, raccourci ; 5 : le
   * texte du profil et de « HDR » ; 6 : le temps de l'enregistrement, les traits et les écarts. Les infobulles et les
   * libellés accessibles restent.
   */
  let tight = $state(0)
  /** Session d'emprunt (prêt de l'ordinateur) : l'hôte, la fin, le préavis ; la barre est réduite. */
  let borrow = $state<BorrowBar | null>(null)
  /** Session d'hôte : « Prêter l'ordinateur… » et le prêt, tels que l'app les dit. */
  let lend = $state<LendPanel | null>(null)
  /** Le prêt de chaque session d'hôte, gardé même barre cachée (signe de vie de la session). */
  const lends = new Map<string, LendPanel>()
  /** Une action du prêt attend la réponse d'Admin. */
  let lendActing = $state(false)
  let lendError = $state<string | null>(null)
  /** « Durée » (en secondes, `none` : « Jusqu'à ce que je reprenne ») et « Compte Steam » du code à créer. */
  let lendDuration = $state('7200')
  let lendSteam = $state<'friend' | 'host'>('friend')
  /** « Copier le lien » du code de prêt. */
  let lendCopied = $state<'ok' | 'fail' | null>(null)
  /** L'avertissement de confiance, montré la première fois que le panneau s'ouvre (et toujours dans Admin). */
  let trustOnce = $state(false)
  /** Session d'invité (KyberNow Share) : rôle, hôte et image ; la barre est réduite. */
  let guest = $state<GuestBar | null>(null)
  /** Enregistrement de la session servie : l'état et les textes du cœur ; nul : la Station n'enregistre pas. */
  let recording = $state<RecordingView | null>(null)
  /** Quand `recording` est arrivé (ms) : le temps compte à partir de son `elapsed`. */
  let recordingAt = $state(Date.now())
  /** L'heure, revue chaque seconde pendant un enregistrement. */
  let recordingTick = $state(Date.now())
  /** « Enregistrer » ou l'arrêt attend la réponse d'Admin. */
  let recordActing = $state(false)
  /** « Enregistrer » touché du doigt ou du stylet (coupé dans Admin : la raison en avis). */
  let recordTouch = false
  /**
   * La qualité que l'invité vient de choisir, tant que la Station n'a pas répondu : un signe de vie
   * parti avant le changement porte encore l'ancienne et ne la remet pas dans le menu.
   */
  let asked: { id: string; quality: ShareQuality; until: number } | null = null
  /** Par où passe la session servie : la puce « Par le relais » (nul tant que le cœur ne l'a pas dit). */
  let route = $state<RouteView | null>(null)
  /** Le chemin de chaque session, gardé même barre cachée. */
  const routes = new Map<string, RouteView>()
  /** Session d'hôte : « Partager » et le partage ouvert, tels que l'app les dit. */
  let share = $state<Share | null>(null)
  /** Le partage de chaque session d'hôte, gardé même barre cachée (signe de vie de la session). */
  const shares = new Map<string, Share>()
  /** « Partager » ouvre le partage (appel à Admin en cours). */
  let opening = $state(false)
  /** Une action sur le partage (rôle d'un invité, retrait, nouveau code, arrêt) attend la réponse d'Admin. */
  let acting = $state(false)
  /** Le refus d'une action du partage (Admin injoignable…), montré dans le panneau. */
  let shareError = $state<string | null>(null)
  /** « Copier le lien » : `ok` (« Lien copié. ») ou `fail` (« Copie impossible… »). */
  let copied = $state<'ok' | 'fail' | null>(null)
  /** Avis bref d'un changement de rôle, montré à la place des statistiques. */
  let notice = $state<string | null>(null)
  /** L'avis est celui d'une demande (à rejoindre, à emprunter) : le choisir ouvre ce panneau. */
  /** L'avis se choisit : il ouvre un panneau (`share`, `lend`) ou les paramètres de la caméra de Windows (`camera_settings`). */
  let noticePanel = $state<'share' | 'lend' | 'camera_settings' | null>(null)
  /** L'icône de la capsule d'un avis (`gamepad` : « Manettes indisponibles sur cet ordinateur. ») ; sinon celle d'un écran. */
  let noticeIcon = $state<string | null>(null)
  let noticeTimer: ReturnType<typeof setTimeout> | null = null
  /**
   * PyroWave (docs/link-ui.md « PyroWave ») : l'avis est le bandeau du début de session (`pyrowave_wifi`,
   * `pyrowave_relay`) ou celui du réseau qui sature (`pyrowave_strained`), avec « Passer en HEVC » et une
   * croix ; il repart après 8 s.
   */
  let noticeKind = $state<PyroWaveBanner | null>(null)
  /** Ce PC rejoint l'ordinateur par câble (session d'hôte) ; nul : on ne sait pas. */
  let wired = $state<boolean | null>(null)
  /** La puce ambre « PyroWave en Wi-Fi » / « PyroWave hors de chez vous » : l'image est en PyroWave (format des mesures) sans câble ou par le relais. */
  const pyroLink = $derived(
    stats?.decoder?.startsWith('PyroWave') ? (route?.via_relay ? ('relay' as const) : wired === false ? ('wifi' as const) : null) : null,
  )
  /** L'heure, pour « depuis 3 min » dans la liste des invités (revue toutes les 30 s). */
  let now = $state(Date.now())
  /** Plusieurs écrans : « Plein écran » n'est pas proposé, les fenêtres y restent. */
  let multi = $state(false)
  /** « Garder le son » de cette session. */
  let keepSound = $state(false)
  /** La caméra de ce PC (docs/link-ui.md, « Caméra de l'appareil ») : proposée par l'ordinateur, son état
   *  (0 éteinte, 1 allumage, 2 envoyée, 3 en pause), les webcams, celle choisie. */
  type BarCamera = { id: string; offered: boolean; state: number; cameras: { id: string; name: string }[]; current: string | null; line: string | null }
  let camera = $state<BarCamera | null>(null)
  /** « HDR », cochable, près du profil (docs/link-ui.md, « HDR ») : absent sans écran HDR, et pour un invité. */
  let hdr = $state<BarHdr | null>(null)
  /** « Micro » (docs/link-ui.md « Micro ») : absent sans micro sur ce PC, et pour un invité que l'hôte ne laisse pas parler. */
  let mic = $state<BarMic | null>(null)
  /**
   * La ligne « Stylet » du menu « Souris » (docs/link-ui.md « Stylet ») : « Pression » / « Souris », textes du cœur ;
   * absente tant qu'aucun stylet n'a servi (ou que ce PC n'en a pas) ou que l'ordinateur ne le reçoit pas.
   */
  let pen = $state<BarPen | null>(null)
  /** Sessions ouvertes : le bouton « Garder le son » à partir de deux. */
  let sessionCount = $state(1)
  /** Le menu « Ordinateurs » : tous les ordinateurs (celui de la session est écarté à l'affichage). */
  let computers = $state<BarComputer[]>([])
  /** Un refus d'ouvrir une session (menu « Ordinateurs »), montré dans le menu. */
  let refusal = $state<string | null>(null)

  /**
   * `id` : la session servie. `pinned` : demandée par « Statistiques » (menu de l'icône), elle
   * reste jusqu'au passage du pointeur ; sinon, ouverte par le pointeur, qui est sur elle.
   * `multi` : plusieurs écrans. `keep_sound` : « Garder le son ». `sessions` : sessions ouvertes.
   * `guest` : session d'invité (barre réduite). `share` : session d'hôte, « Partager » et son partage.
   * `notice` : un avis bref à montrer (changement de rôle), la barre repart ensuite d'elle-même ;
   * `notice_opens_share` : c'est celui d'une demande à rejoindre, que l'on choisit pour ouvrir le panneau.
   */
  type Shown = {
    id: string
    /** Ouverte par le « Bouton flottant » : en colonne, de ce côté du bouton. */
    column?: { right: boolean } | null
    label: string
    profile: string
    custom?: boolean
    title?: string
    mouse?: string
    clipboard?: boolean
    mac?: boolean
    lend_warning?: string
    room?: number
    stats?: boolean
    /** Ouverte par Ctrl+Alt+Maj+/ ou « Raccourcis » du menu de l'icône : la liste est ouverte. */
    shortcuts?: boolean
    pinned?: boolean
    multi?: boolean
    keep_sound?: boolean
    sessions?: number
    guest?: GuestBar | null
    share?: Share | null
    notice?: string | null
    notice_opens_share?: boolean
    notice_opens_lend?: boolean
    notice_opens_settings?: boolean
    notice_icon?: string | null
    /** Le bandeau de PyroWave (`pyrowave_wifi`, `pyrowave_relay`, `pyrowave_strained`). */
    notice_kind?: PyroWaveBanner | null
    /** Ce PC rejoint l'ordinateur par câble (puce de PyroWave). */
    wired?: boolean | null
    route?: RouteView | null
    /** La puce « HDR » (écran HDR seulement). */
    hdr?: BarHdr | null
    /** La puce « Micro ». */
    mic?: BarMic | null
    /** La ligne « Stylet » du menu « Souris ». */
    pen?: BarPen | null
    lend?: LendPanel | null
    borrow?: BorrowBar | null
    /** L'enregistrement de la session (absent : la Station n'enregistre pas). */
    recording?: RecordingView | null
    /** Partie sur une console PlayStation : la barre de la console. */
    console?: PsBar | null
  }

  /** Partie sur une console : la barre de la console (nulle pour un ordinateur). */
  let psBar = $state<PsBar | null>(null)
  /** Les mesures de la partie servie ; celles de chaque partie, gardées même barre cachée. */
  let psStats = $state<PsStats | null>(null)
  const psSeen = new Map<string, PsStats>()
  /** Barre pilotée par la manette : l'élément sous l'anneau. */
  let padFocus = $state(0)
  /** Les éléments de la barre d'une console, dans l'ordre (la souris est absente avec une manette branchée). */
  const psItems = $derived<PsItem[]>(psBar ? ['stats', 'sound', ...(psBar.pad ? [] : ['mouse' as const]), 'settings', 'shortcuts', 'fullscreen', 'rest', 'disconnect'] : [])
  const ringed = (item: PsItem) => !!psBar?.pad_mode && psItems[padFocus] === item

  /** Un élément de la barre d'une console : au clic, ou choisi à la manette. */
  async function psAct(item: PsItem) {
    if (item === 'stats') return toggle('stats')
    if (item === 'shortcuts') return toggle('shortcuts')
    if (item === 'settings') {
      // L'accueil passe devant, sur les réglages de la console.
      await closeMenu()
      await command('settings')
      invoke('bar_hide', { id, focus: false })
      return
    }
    const commands = { sound: 'mute', mouse: 'mouse', fullscreen: 'fullscreen', rest: 'rest', disconnect: 'disconnect' } as const
    await command(commands[item])
  }

  /** Les trois lignes des mesures, et le chemin. */
  const psLines = $derived(psStats && psStats.width > 0 ? [...psStatsLines(psStats), ...(route ? [t('ps.path_line', { path: route.label })] : [])] : [])
  const profiles = $derived(
    ['jeu', 'bureau', 'max', 'auto'].map((id) => ({ id, name: t(`profiles.${id}`), hint: t(`profiles.${id}_sub`) })),
  )
  /**
   * Le menu Touches : les dix d'un PC, dans l'ordre de link-ui, chacune avec son indication ; face à une Station Mac,
   * leurs équivalents (docs/link-ui.md « Face à une Station Mac »).
   */
  const keys = $derived(
    (mac
      ? [
          ['mac-switch', 'mac_switch'],
          ['mac-spotlight', 'mac_spotlight'],
          ['mac-lock', 'mac_lock'],
          ['mac-screenshot', 'mac_screenshot'],
          ['mac-force-quit', 'mac_force_quit'],
        ]
      : [
          ['ctrl-alt-del', 'ctrl_alt_del'],
          ['win', 'win'],
          ['alt-tab', 'alt_tab'],
          ['print', 'print'],
          ['win-d', 'win_d'],
          ['win-l', 'win_l'],
          ['alt-f4', 'alt_f4'],
          ['esc', 'esc'],
          ['task-manager', 'task_manager'],
          ['f11', 'f11'],
        ]
    ).map(([id, k]) => ({ id, name: t(`bar.${k}`), hint: k === 'esc' ? '' : t(`bar.${k}_hint`) })),
  )
  /**
   * Les commandes de cette barre que « Plus » peut prendre, dans l'ordre de link-ui ; jamais l'ordinateur, la latence,
   * le profil, « HDR », « Partager », « Prêter l'ordinateur… », l'enregistrement, « Par le relais », « Se déconnecter ».
   */
  const overflowItems = $derived.by((): Overflow[] => {
    if (psBar) return []
    const kbm = !guest || roleKbm(guest.role)
    const present: [Overflow, boolean][] = [
      ['computers', !guest && !borrow && others.length > 0],
      ['keys', kbm],
      ['mouse', kbm],
      ['keep_sound', !soundOff && sessionCount >= 2],
      ['mic', !!mic],
      ['camera', !guest && !!camera?.offered],
      ['clipboard', !guest && !borrow],
      ['shortcuts', true],
      ['fullscreen', !multi],
    ]
    return present.filter(([, on]) => on).map(([k]) => k)
  })
  /** Cette commande est dans « Plus ». */
  const moved = (k: Overflow) => {
    const i = overflowItems.indexOf(k)
    return i >= 0 && i < overflow
  }
  /** « Plus » prend la place de la première commande retirée. */
  const firstMoved = $derived(overflow > 0 ? overflowItems[0] : null)
  let history = $state<number[]>([])
  /**
   * Les dernières mesures et la courbe de latence de chaque session, gardées même barre cachée :
   * la barre les montre dès son ouverture, sur la session qu'elle sert.
   */
  const seen = new Map<string, { stats: Stats; history: number[]; seconds: Stats[]; losses: { frames: number; packets: number } }>()
  /** Les 30 dernières secondes et les pertes de la session servie (panneau « Statistiques »). */
  let seconds = $state<Stats[]>([])
  let losses = $state({ frames: 0, packets: 0 })
  let hideTimer: ReturnType<typeof setTimeout> | null = null
  let bar = $state<HTMLElement | null>(null)
  /** Le pointeur est sur la barre, ou dans la bande au-dessus d'elle, contre le bord haut (là où il l'a ouverte). */
  let inside = false
  /** Demandée par « Statistiques » : rien ne la cache avant que le pointeur y soit passé. */
  let held = false
  /** Dernière largeur dite à l'app. */
  let sentWidth = 0
  /** Les textes du cœur autour de la liste des raccourcis (infobulle du bouton, entrée de « Plus »). */
  let shortcutTexts = $state<ShortcutTexts | null>(null)
  /** La liste des raccourcis de la session servie, lue à son ouverture. */
  let sheet = $state<ShortcutSheet | null>(null)
  const loadShortcutTexts = () =>
    invoke<ShortcutTexts>('shortcuts_texts')
      .then((x) => (shortcutTexts = x))
      .catch(() => {})

  onMount(() => {
    const off = [
      listen<SessionStats>('stats', (s) => {
        // Chaque session envoie les siennes : gardées par session, montrées pour celle servie.
        const prev = seen.get(s.id)
        const before = prev?.history ?? []
        const entry = {
          stats: s as Stats,
          history: s.latency_ms != null ? [...before, s.latency_ms].slice(-40) : before,
          seconds: [...(prev?.seconds ?? []), s as Stats].slice(-30),
          losses: {
            frames: (prev?.losses.frames ?? 0) + (s.lost_frames ?? 0),
            packets: (prev?.losses.packets ?? 0) + (s.lost_packets ?? 0),
          },
        }
        seen.set(s.id, entry)
        // Barre cachée : seulement noté (repris de `seen` quand elle se montre).
        if (s.id !== id || document.hidden) return
        stats = entry.stats
        history = entry.history
        seconds = entry.seconds
        losses = entry.losses
        multi = s.screens > 1
        // La largeur est redite par l'observateur de taille si le texte l'a changée.
      }),
      listen<BarCamera>('bar-camera', (c) => {
        if (c.id === id) camera = c
      }),
      listen<{ id: string; hdr: BarHdr | null }>('bar-hdr', (e) => {
        if (e.id !== id) return
        hdr = e.hdr
        reportWidth()
      }),
      listen<{ id: string; mic: BarMic | null }>('bar-mic', (e) => {
        if (e.id !== id) return
        mic = e.mic
        reportWidth()
      }),
      // « Stylet » changé (barre, Ctrl+Alt+Maj+P, réglages) : la ligne suit.
      listen<{ id: string; pen: BarPen | null }>('bar-pen', (e) => {
        if (e.id === id) pen = e.pen?.shown ? e.pen : null
      }),
      listen<Shown>('bar-label', (s) => {
        if (s.id !== id) return
        label = s.label
        profile = s.profile
        custom = !!s.custom
        reportWidth()
      }),
      listen<KeepSound>('session-keep-sound', (k) => {
        if (k.id === id) keepSound = k.on
      }),
      listen<BarComputer[]>('bar-computers', (c) => {
        computers = c
        reportWidth()
      }),
      // Partie sur une console : sa barre change (souris prise, son coupé, manette branchée, barre pilotée par la manette).
      listen<PsBar>('ps-bar', (b) => {
        if (b.id !== id) return
        if (b.pad_mode && !psBar?.pad_mode) padFocus = 0
        psBar = b
        if (padFocus >= psItems.length) padFocus = Math.max(0, psItems.length - 1)
        reportWidth()
        fitWindow()
      }),
      listen<PsStats>('ps-stats', (st) => {
        psSeen.set(st.id, st)
        if (st.id === id) psStats = st
      }),
      listen<PsBarNav>('ps-bar-nav', (n) => {
        if (n.id !== id || !psBar?.pad_mode) return
        if (n.key === 'left') padFocus = Math.max(0, padFocus - 1)
        else if (n.key === 'right') padFocus = Math.min(psItems.length - 1, padFocus + 1)
        else if (menu === 'shortcuts' && (n.key === 'up' || n.key === 'down'))
          document.querySelector('.shortcutpanel .scroll')?.scrollBy({ top: n.key === 'up' ? -96 : 96, behavior: 'smooth' })
        else if (n.key === 'accept') psAct(psItems[padFocus])
        else if (n.key === 'back') {
          if (menu) closeMenu()
          else invoke('bar_hide', { id })
        }
      }),
      listen<string[]>('sessions', (s) => {
        sessionCount = s.length
        for (const k of [...psSeen.keys()]) if (!s.includes(k)) psSeen.delete(k)
        // Les mesures des sessions finies s'oublient.
        for (const k of [...seen.keys()]) if (!s.includes(k)) seen.delete(k)
        for (const k of [...shares.keys()]) if (!s.includes(k)) shares.delete(k)
        for (const k of [...routes.keys()]) if (!s.includes(k)) routes.delete(k)
        for (const k of [...lends.keys()]) if (!s.includes(k)) lends.delete(k)
        reportWidth()
      }),
      // Par où passe la session change (au départ, repli TCP) : la puce « Par le relais » suit.
      listen<RouteEvent>('session-route', (e) => {
        routes.set(e.id, e.route)
        if (e.id !== id) return
        route = e.route
        reportWidth()
      }),
      // Le partage de l'hôte change (arrivée, départ, rôle d'un invité, nouveau code, fin) : le panneau suit.
      listen<ShareStateEvent>('share-state', (e) => {
        shares.set(e.id, e.share)
        if (e.id !== id || guest) return
        share = e.share
        reportWidth()
        if (menu === 'share') growForMenu()
      }),
      // Une demande à rejoindre arrive pendant que la barre est ouverte : l'avis « {prénom} demande à rejoindre. », sauf
      // panneau de « Partager » ouvert (il montre la demande, l'avis ne le ferme pas).
      listen<ShareRequestEvent>('share-request', (e) => {
        // Le bandeau de PyroWave : seulement en capsule (barre ouverte, la puce ambre le dit déjà).
        // Celui du profil Auto (« Autre réseau que celui du test ») aussi.
        if (e.panel === 'pyrowave_wifi' || e.panel === 'pyrowave_relay' || e.panel === 'pyrowave_strained' || e.panel === 'auto_network') {
          if (e.id === id && view === 'capsule') {
            showNotice(e.text, null, 8000)
            noticeKind = e.panel
          }
          return
        }
        // La caméra refusée par Windows : l'avis qui ouvre ses paramètres, sur cette session.
        if (e.panel === 'camera_settings') {
          if (e.id === id) showNotice(e.text, 'camera_settings', 8000)
          return
        }
        const panel = e.panel ?? 'share'
        // Barre ouverte : pas de capsule (la pastille « 1 demande » le dit) ; capsule déjà là : elle passe à la nouvelle demande.
        if (e.id !== id || guest || borrow || view !== 'capsule') return
        showNotice(e.text, panel)
      }),
      // Le prêt de l'hôte change (code, demande, prêt en cours) : le panneau suit.
      listen<LendStateEvent>('lend-state', (e) => {
        lends.set(e.id, e.lend)
        if (e.id !== id || guest || borrow) return
        lend = e.lend
        reportWidth()
        if (menu === 'lend') growForMenu()
      }),
      // L'enregistrement de la session change (lancé, arrêté, coupé dans Admin) : le bouton et la pastille suivent.
      listen<RecordingEvent>('recording-state', (e) => {
        if (e.id !== id) return
        setRecording(e.recording)
      }),
      // L'ami qui emprunte : le préavis arrive (le temps restant suit).
      listen<BorrowEvent>('lend-borrow', (e) => {
        if (e.id !== id) return
        borrow = e.borrow
        reportWidth()
      }),
      // Le choix d'une notification de demande d'emprunt : le panneau « Prêter l'ordinateur… » s'ouvre.
      listen<string>('lend-open-panel', async (session) => {
        if (session !== id || guest || borrow) return
        clearNotice()
        if (menu !== 'lend') await toggleLend()
      }),
      // Le choix d'une notification de demande : la barre est montrée sur cette session, le panneau de « Partager » s'ouvre.
      listen<string>('share-open-panel', async (session) => {
        if (session !== id || guest || borrow) return
        clearNotice()
        if (menu !== 'share') await toggleShare()
      }),
      // Le rôle de l'invité change (par l'hôte) : l'étiquette, et le clavier et la souris.
      listen<ShareRoleEvent>('share-role', (e) => {
        if (e.id !== id || !guest) return
        guest = { ...guest, role: e.role }
        if (menu === 'keys' && !roleKbm(e.role)) closeMenu()
        reportWidth()
      }),
      // L'image que reçoit l'invité change (qualité changée, image allégée, Station qui l'apprend).
      listen<ShareImageEvent>('share-image', (e) => {
        if (e.id !== id || !guest) return
        // Un signe de vie parti avant le changement porte encore l'ancienne qualité : tant que la Station
        // n'a pas pris le choix de l'invité (3 s au plus), le menu garde ce choix.
        let quality = e.quality
        if (asked && asked.id === e.id) {
          if (e.quality === asked.quality || Date.now() >= asked.until) asked = null
          else quality = asked.quality
        }
        guest = { ...guest, quality, image: e.label }
        reportWidth()
      }),
      listen<{ x: number; y: number; height: number }>('bar-column-at', (a) => {
        columnAt = a
        // La fenêtre a changé (un menu s'ouvre ou se ferme) : le menu ouvert se replace à côté de sa ligne.
        if (menu) void growForMenu()
      }),
      listen<Shown>('bar-shown', async (s) => {
        // Barre déjà ouverte sur cette session et tenue (pointeur dessus, menu ouvert) : l'avis ne la remplace pas,
        // ses pastilles et ses puces le montrent déjà.
        if (s.notice && view === 'bar' && s.id === id && (inside || held || !!menu)) return
        // Les mesures et la courbe de cette session, déjà reçues barre cachée.
        if (s.id !== id || seen.has(s.id)) {
          const kept = seen.get(s.id)
          stats = kept?.stats ?? null
          history = kept?.history ?? []
          seconds = kept?.seconds ?? []
          losses = kept?.losses ?? { frames: 0, packets: 0 }
        }
        id = s.id
        label = s.label
        profile = s.profile
        custom = !!s.custom
        title = s.title ?? ''
        mouseSetting = s.mouse === 'jeu' || s.mouse === 'bureau' ? s.mouse : 'auto'
        clipboard = !!s.clipboard
        mac = !!s.mac
        lendWarning = s.lend_warning ?? ''
        room = s.room ?? 1240
        // En colonne : jamais étroite ni serrée, rien dans « Plus » (chaque élément a sa ligne).
        column = s.column && !s.console && !s.notice ? s.column : null
        sentColumn = ''
        compact = false
        overflow = 0
        tight = 0
        // La fenêtre repart de toute la place de la session : la largeur de la barre lui est redite.
        sentWidth = 0
        multi = !!s.multi
        keepSound = !!s.keep_sound
        invoke<BarCamera>('session_camera_state', { id: s.id }).then((c) => { if (c.id === id) camera = c }).catch(() => {})
        hdr = s.hdr ?? null
        mic = s.mic ?? null
        pen = s.pen?.shown ? s.pen : null
        wired = s.wired ?? null
        sessionCount = s.sessions ?? 1
        refusal = null
        // Par où passe cette session (puce « Par le relais »).
        route = s.route ?? routes.get(s.id) ?? null
        if (s.route) routes.set(s.id, s.route)
        // KyberNow Share : l'invité (barre réduite) ou, pour un hôte, son partage.
        guest = s.guest ?? null
        asked = null
        share = s.share ?? shares.get(s.id) ?? null
        if (s.share) shares.set(s.id, s.share)
        shareError = null
        copied = null
        // Prêt de l'ordinateur : l'ami qui emprunte (barre réduite) ou, pour un hôte, « Prêter l'ordinateur… ».
        borrow = s.borrow ?? null
        lend = s.lend ?? lends.get(s.id) ?? null
        if (s.lend) lends.set(s.id, s.lend)
        lendError = null
        lendCopied = null
        // Enregistrement : l'état du moment (le temps écoulé compris) ; rien pour l'ami qui emprunte.
        setRecording(s.borrow ? null : (s.recording ?? null))
        // Partie sur une console : sa barre et ses mesures.
        psBar = s.console ?? null
        psStats = psSeen.get(s.id) ?? null
        padFocus = 0
        // Montrée de nouveau : aucun menu d'une fois précédente.
        menu = null
        if (s.notice) {
          // Un avis bref : sa capsule seule, sans prendre le clavier ; elle repart d'elle-même.
          view = 'capsule'
          held = false
          inside = false
          showNotice(s.notice, s.notice_opens_share ? 'share' : s.notice_opens_lend ? 'lend' : s.notice_opens_settings ? 'camera_settings' : null, s.notice_kind ? 8000 : 4000)
          noticeIcon = s.notice_icon ?? null
          noticeKind = s.notice_kind ?? null
        } else {
          view = 'bar'
          clearNotice()
          // Ouverte par le pointeur, immobile contre le bord haut : il est sur
          // elle. Demandée par « Statistiques » : elle reste, le menu de
          // l'icône la cache, ou le pointeur quand il y est passé puis l'a quittée.
          held = !!s.pinned
          inside = !s.pinned
        }
        cancelHide()
        await reportWidth()
        // « Statistiques » (menu de l'icône, Ctrl+Alt+Maj+S) : la barre et son panneau.
        if (s.stats && !s.notice && !psBar) await toggle('stats')
        // Ctrl+Alt+Maj+/ ou « Raccourcis » du menu de l'icône : la liste, centrée sur l'image.
        else if (s.shortcuts && !s.notice) await toggle('shortcuts')
        else fitWindow()
      }),
      listen<string>('lang', (l) => {
        setLang(l)
        loadShortcutTexts()
        reportWidth()
      }),
    ]
    // Langue de l'app si la fenêtre a été rechargée depuis son ouverture.
    invoke<AppInfo>('app_info').then((i) => {
      setLang(i.lang)
      reportWidth()
    })
    loadShortcutTexts()
    // Largeur avec les vraies polices, avant même la première fois montrée.
    document.fonts?.ready.then(reportWidth)
    reportWidth()
    const clock = setInterval(() => (now = Date.now()), 30_000)
    return () => {
      clearInterval(clock)
      off.forEach((p) => p.then((f) => f()))
    }
  })

  /** Dit à l'app la largeur de la barre (en points) : le pointeur l'ouvre dans une zone du bord haut de cette largeur. */
  const reportWidth = oneAtATime(fitBar)

  async function fitBar() {
    await tick()
    // En colonne : sa taille (sa plus longue ligne, de 220 à 320 points de large, et toute sa hauteur, même quand
    // l'image la borne et qu'elle défile) ; l'app pose la fenêtre à côté du bouton.
    if (column && bar && view === 'bar') {
      const width = Math.ceil(bar.getBoundingClientRect().width)
      const height = Math.ceil(bar.scrollHeight + 2)
      const size = `${width}x${height}`
      if (width > 0 && height > 0 && size !== sentColumn) {
        sentColumn = size
        invoke('bar_column', { width, height })
      }
      return
    }
    // Elle ne tient pas dans la session (une session de plus, une petite fenêtre) : étroite, puis ses commandes une à
    // une dans « Plus », puis serrée cran par cran, pour que rien ne sorte de la session (« Se déconnecter » compris).
    for (let shape; bar && view === 'bar' && (shape = nextShape({ compact, overflow, tight }, overflowItems.length, bar.getBoundingClientRect().width, room)); ) {
      ;({ compact, overflow, tight } = shape)
      await tick()
    }
    // Le bandeau de la manette (barre d'une console) est plus large que sa barre : la fenêtre le prend en entier.
    const banner = bar?.querySelector<HTMLElement>('.padbanner')
    if (bar && banner) bar.style.setProperty('--banner', `${banner.offsetHeight}px`)
    const width = Math.round(Math.max(bar?.getBoundingClientRect().width ?? 0, banner?.offsetWidth ?? 0))
    if (width > 0 && width !== sentWidth) {
      sentWidth = width
      invoke('bar_width', { width })
    }
  }

  /**
   * « 2560 × 1440 · 120 Hz · HEVC » : l'écran principal de la session et le format ; avec plusieurs écrans, leur
   * nombre d'abord ; « HDR » après le format quand un écran l'est.
   */
  const infoLine = (s: Stats) => {
    const mode = s.refresh ? t('bar.mode', { width: s.width, height: s.height, refresh: s.refresh }) : `${s.width} × ${s.height}`
    const codec = s.decoder.split(' · ')[0]
    const line = [mode, codec, s.hdr ? 'HDR' : ''].filter(Boolean).join(' · ')
    return s.screens > 1 ? `${t('stats.screens', { count: s.screens })} · ${line}` : line
  }

  /** Le son de la session : « Stéréo », « 5.1 », « 7.1 », ou « Son coupé ». */
  const audioLabel = $derived.by(() => {
    const n = stats?.audio_channels
    if (n === 0) return t('bar.sound_off')
    return n === 6 ? '5.1' : n === 8 ? '7.1' : t('bar.stereo')
  })
  const soundOff = $derived(stats?.audio_channels === 0)
  /** Le nom du profil (« Jeu », « Bureau », « Max », « Personnalisé ») : le format est dans les mesures. */
  const profileName = $derived(custom ? t('profiles.custom') : ['jeu', 'bureau', 'max', 'auto'].includes(profile) ? t(`profiles.${profile}`) : t('bar.profile'))
  /** L'icône du profil : manette (Jeu), texte (Bureau), éclair (Max), curseurs (Personnalisé). */
  const profileIcon = $derived(custom ? 'sliders' : (({ jeu: 'gamepad', bureau: 'article', max: 'lightning', auto: 'wand' } as Record<string, string>)[profile] ?? 'sliders'))
  /** La souris du moment (en Auto aussi) : celle des jeux quand le pointeur est capturé. */
  const mouseLabel = $derived(stats?.relative ? t('bar.mouse_game') : t('bar.mouse_desktop'))
  const mouseChoices = $derived([
    { id: 'auto' as const, name: t('bar.mouse_auto') },
    { id: 'bureau' as const, name: t('bar.mouse_desktop') },
    { id: 'jeu' as const, name: t('bar.mouse_game') },
  ])
  /** Le rôle de l'invité, en puce : manette (joueur), clavier (clavier et souris seuls), œil (spectateur). */
  const roleIcon = (r: ShareRole) => (rolePads(r) ? 'gamepad' : roleKbm(r) ? 'keyboard' : 'eye')

  const spark = $derived.by(() => {
    if (history.length < 2) return ''
    const max = Math.max(20, ...history)
    return history.map((v, i) => `${(i / (history.length - 1)) * 70},${18 - (v / max) * 16}`).join(' ')
  })

  function cancelHide() {
    if (hideTimer) clearTimeout(hideTimer)
    hideTimer = null
  }

  /** Se cache dans 0,4 s, sauf menu ouvert ou barre de « Statistiques » pas encore visitée. */
  function scheduleHide(delay = 400) {
    cancelHide()
    // Pilotée par la manette : le pointeur n'y est pour rien.
    if (menu || held || psBar?.pad_mode) return
    hideTimer = setTimeout(() => {
      hideTimer = null
      invoke('bar_hide', { id })
    }, delay)
  }

  /** Le pointeur bouge : sur la barre (et la bande au-dessus), elle reste ; ailleurs, le compte à rebours part (une fois : bouger dehors ne le prolonge pas). */
  // Le rectangle de la barre, relu seulement quand sa taille change (pas à
  // chaque mouvement du pointeur), et la largeur redite à l'app à ce moment-là
  // (pas à chaque mesure, une fois par seconde).
  let barRect: DOMRect | null = null
  $effect(() => {
    const el = bar
    if (!el) return
    const ro = new ResizeObserver(() => {
      barRect = el.getBoundingClientRect()
      reportWidth()
    })
    ro.observe(el)
    return () => {
      ro.disconnect()
      barRect = null
    }
  })

  function track(e: MouseEvent) {
    // La capsule d'un avis repart d'elle-même.
    if (view !== 'bar') return
    const r = barRect ?? bar?.getBoundingClientRect()
    // La barre en haut : la bande au-dessus d'elle compte ; la colonne : elle seule.
    inside = !!r && e.clientX >= r.left && e.clientX <= r.right && e.clientY <= r.bottom && (!column || e.clientY >= r.top)
    if (inside) {
      held = false
      cancelHide()
    } else if (!hideTimer) {
      scheduleHide()
    }
  }

  /** Le pointeur quitte la fenêtre de la barre. */
  function leave(e: MouseEvent) {
    if (e.relatedTarget || view !== 'bar') return
    inside = false
    scheduleHide()
  }

  /** Menu refermé par un choix ou un clic ailleurs : si le pointeur n'est plus sur la barre, elle repart. */
  function afterMenu() {
    if (!inside) scheduleHide()
  }

  async function toggle(which: Menu) {
    const next = menu === which ? null : which
    refusal = null
    // La liste des raccourcis laisse la place à un menu : la fenêtre ne couvre plus l'image.
    const leaving = menu === 'shortcuts' && next !== 'shortcuts'
    if (leaving) await invoke('bar_cover', { open: false })
    // La liste de la session servie (le cœur : « Mode immersif » de l'ordinateur, partie PlayStation).
    if (next === 'shortcuts') {
      sheet = await invoke<ShortcutSheet | null>('shortcuts_sheet', { id }).catch(() => null)
      if (!sheet) return
    }
    if (next === 'computers') computers = await invoke<BarComputer[]>('bar_computers')
    // Regarder : l'écran regardé maintenant (il suit aussi le choix d'un autre spectateur).
    if (next === 'screen') watched = await invoke<number | null>('share_watch_display', { id }).catch(() => null)
    // Souris : la ligne « Stylet » relue (un stylet a pu servir depuis que la barre s'est montrée).
    if (next === 'mouse') {
      const now = await invoke<BarPen | null>('session_pen_state', { id }).catch(() => pen)
      pen = now?.shown ? now : null
    }
    if (next && next !== 'shortcuts' && (!menu || leaving)) await invoke('bar_menu', { open: true })
    menu = next
    if (next) await growForMenu()
    else await fitWindow()
  }

  /** La fenêtre grandit jusqu'au bas du menu ouvert (« Ordinateurs » : selon leur nombre), ou du bandeau de la manette. */
  async function growForMenu() {
    await tick()
    // La liste des raccourcis : la fenêtre couvre toute l'image, la liste s'y centre.
    if (menu === 'shortcuts') return void (await invoke('bar_cover', { open: true }))
    if (!menu && !psBar?.pad_mode) return
    // En colonne, la fenêtre couvre l'image le temps du menu (`bar_menu`) : il se pose à côté de sa ligne.
    if (column) {
      for (const m of bar?.querySelectorAll<HTMLElement>('.menu') ?? []) besideRow(m)
      return
    }
    for (const m of bar?.querySelectorAll<HTMLElement>('.menu') ?? []) keepInside(m)
    // La hauteur de tout le contenu, pas celle que la fenêtre d'avant laissait voir : un panneau (partage, prêt,
    // statistiques) est borné par elle et défilerait sans jamais la faire grandir. Sans l'animation d'apparition.
    const low = (e: HTMLElement) => contentBottom((e.offsetParent?.getBoundingClientRect().top ?? 0) + e.offsetTop, e)
    const bottom = Math.max(0, ...[...(bar?.querySelectorAll<HTMLElement>('.menu, .padbanner') ?? [])].map(low))
    if (bottom > 0) await invoke('bar_menu', { open: true, height: Math.ceil(bottom + 24) })
  }

  /** Un menu ouvert près d'un bord de la fenêtre de la barre (nom de webcam long, barre courte) : décalé pour y tenir en entier. */
  function keepInside(m: HTMLElement) {
    // L'apparition anime `transform` : mesuré sans elle (elle repart au premier placement, elle est finie ensuite).
    const first = !m.dataset.kept
    m.dataset.kept = '1'
    if (first) m.style.animation = 'none'
    else for (const a of m.getAnimations()) a.finish()
    m.style.translate = ''
    const r = m.getBoundingClientRect()
    if (first) m.style.animation = ''
    const shift = r.left < 6 ? 6 - r.left : Math.min(0, window.innerWidth - 6 - r.right)
    if (shift) m.style.translate = `${Math.round(shift)}px 0`
  }

  /**
   * En colonne : le menu à 8 points de la colonne, du même côté qu'elle (de l'autre côté s'il sortirait de l'image, qui
   * est la fenêtre le temps du menu), son haut sur celui de sa ligne, remonté pour tenir dans l'image (plus haut
   * qu'elle : il défile). Posé en `fixed` : la colonne qui défile ne le coupe pas.
   */
  function besideRow(m: HTMLElement) {
    if (!bar || !column) return
    for (const a of m.getAnimations()) a.finish()
    const row = (m.parentElement?.closest('.anchor, .slot') as HTMLElement | null) ?? m.parentElement
    const line = (row?.querySelector(':scope > button, :scope > .chip') as HTMLElement | null) ?? row
    if (!line) return
    const edge = 6
    const gap = 8
    const W = window.innerWidth
    const H = window.innerHeight
    m.style.maxHeight = `${H - 2 * edge}px`
    const w = m.offsetWidth
    const h = Math.min(m.offsetHeight, H - 2 * edge)
    const c = bar.getBoundingClientRect()
    const right = c.right + gap
    const left = c.left - gap - w
    const fitsRight = right + w <= W - edge
    const fitsLeft = left >= edge
    const x = column.right ? (fitsRight || !fitsLeft ? right : left) : fitsLeft || !fitsRight ? left : right
    const top = line.getBoundingClientRect().top - 7
    m.style.left = `${Math.round(Math.max(edge, Math.min(x, W - edge - w)))}px`
    m.style.top = `${Math.round(Math.max(edge, Math.min(top, H - edge - h)))}px`
  }

  /** Menu ouvert : la barre ou la fenêtre change de largeur, il se replace ; son contenu change de hauteur, la fenêtre suit. */
  $effect(() => {
    const el = bar
    if (!menu || !el) return
    const ro = new ResizeObserver(() => void growForMenu())
    ro.observe(el)
    void tick().then(() => el.querySelectorAll('.menu').forEach((m) => ro.observe(m)))
    return () => ro.disconnect()
  })

  /** Sans menu : la fenêtre reprend sa taille, sauf pour le bandeau de la manette (barre d'une console). */
  async function fitWindow() {
    if (menu) return
    if (psBar?.pad_mode) await growForMenu()
    else await invoke('bar_menu', { open: false })
  }

  async function closeMenu() {
    const was = menu
    menu = null
    refusal = null
    if (was === 'shortcuts') await invoke('bar_cover', { open: false })
    await fitWindow()
  }

  /**
   * La liste des raccourcis se ferme (Échap, la croix, le même raccourci, un clic à côté) : ouverte par le raccourci ou
   * le menu de l'icône, la barre s'en va et le clavier revient à la session ; ouverte depuis la barre, elle reste.
   */
  async function closeShortcuts() {
    await closeMenu()
    if (held && !psBar?.pad_mode) invoke('bar_hide', { id })
    else afterMenu()
  }

  /** Liste ouverte : Échap la ferme, Ctrl+Alt+Maj+/ aussi (la touche qui écrit « / », demandée à l'app). */
  function shortcutKeys(e: KeyboardEvent) {
    if (menu !== 'shortcuts') return
    if (e.key === 'Escape') {
      e.preventDefault()
      closeShortcuts()
    } else if (e.ctrlKey && e.altKey && e.shiftKey && !e.repeat) {
      e.preventDefault()
      invoke<boolean>('shortcuts_list_key', { vk: e.keyCode })
        .then((list) => {
          if (list && menu === 'shortcuts') closeShortcuts()
        })
        .catch(() => {})
    }
  }

  async function pickProfile(p: string) {
    await closeMenu()
    afterMenu()
    // Même profil : remis tel quel (utile après des réglages personnalisés).
    try {
      const chosen = await invoke<Chosen>('session_profile', { id, profile: p })
      // Auto sans test gardé : le panneau du test attend la fin de la session, l'avis le dit.
      if (chosen === 'later') showNotice(t('autotest.later'))
    } catch (e) {
      showNotice(String(e))
    }
  }

  /** Le menu Souris : appliqué tout de suite et gardé pour l'ordinateur, comme le menu de l'icône. */
  async function pickMouse(m: 'auto' | 'bureau' | 'jeu') {
    await closeMenu()
    afterMenu()
    // Coché tout de suite ; refusé (session pas prête), l'ancien choix revient et l'avis le dit.
    const before = mouseSetting
    mouseSetting = m
    try {
      await invoke('session_mouse', { id, mode: m })
    } catch (e) {
      mouseSetting = before
      showNotice(String(e))
    }
  }

  /** « Stylet » : « Pression » ou « Souris », retenu pour l'ordinateur et appliqué tout de suite ; la ligne revient par `bar-pen`. */
  async function pickPen(m: PenMode) {
    await closeMenu()
    afterMenu()
    if (!pen || pen.mode === m) return
    const before = pen
    pen = { ...pen, mode: m, label: pen.choices.find((c) => c.key === m)?.label ?? pen.label }
    try {
      await invoke('session_pen', { id, mode: m })
    } catch (e) {
      pen = before
      showNotice(String(e))
    }
  }

  async function pickKeys(k: string) {
    await closeMenu()
    await command(`keys:${k}`)
    // Le clavier revient à la session (et la barre s'en va).
    invoke('bar_hide', { id })
  }

  /** Les autres ordinateurs, dans l'ordre de l'accueil. */
  const others = $derived(computers.filter((c) => c.id !== id))
  const stateText = (c: BarComputer) =>
    c.state === 'online' ? t('home.online') : c.state === 'away' ? t('home.away') : c.state === 'offline' ? t('home.offline') : t('common.searching')
  /** Ce que dit la ligne à droite : « Afficher », « Réveiller l'ordinateur »… */
  const hintOf = (c: BarComputer) =>
    (c.watch && (c.pick === 'connect' || c.pick === 'full') ? c.watch : null) ??
    ({ show: t('bar.show'), wake: t('home.wake'), waking: t('home.waking'), retry: t('home.retry') })[c.pick as string] ?? ''
  const full = $derived(others.some((c) => c.pick === 'full'))

  /** Un ordinateur du menu « Ordinateurs » : comme l'accueil et le menu de l'icône. */
  async function pickComputer(c: BarComputer) {
    refusal = null
    try {
      if (c.pick === 'show') {
        await closeMenu()
        await invoke('show_session', { id: c.id })
        invoke('bar_hide', { id: c.id })
      } else if (c.pick === 'connect' && c.watch) {
        // Droit « Regarder » seul : la Station fait entrer ce PC en spectateur, puis la session d'invité
        // s'ouvre dans sa fenêtre, titrée « Regarder {nom} » (refus : le texte du cœur).
        const j = await invoke<{ id: string }>('share_watch', { id: c.id })
        await invoke('share_connect', { id: j.id })
        await closeMenu()
        invoke('bar_hide', { id, focus: false })
      } else if (c.pick === 'connect') {
        // Une session de plus, dans sa fenêtre ; sa connexion s'y montre (elle garde le clavier).
        await invoke('connect', { id: c.id })
        await closeMenu()
        invoke('bar_hide', { id, focus: false })
      } else if (c.pick === 'wake') {
        await invoke('wake', { id: c.id })
        computers = await invoke<BarComputer[]>('bar_computers')
      } else if (c.pick === 'retry') {
        await invoke('poll_now', { id: c.id })
        computers = await invoke<BarComputer[]>('bar_computers')
      }
    } catch (e) {
      refusal = String(e)
      await growForMenu()
    }
  }

  /** « HDR » coché ou non : gardé pour l'ordinateur, l'image se relance (étape « Premières images »). */
  async function toggleHdr() {
    if (!hdr?.available) return
    hdr = { ...hdr, on: !hdr.on }
    await invoke('session_hdr', { id, on: hdr.on }).catch(() => {})
  }

  /** « Micro » allumé ou coupé : retenu pour l'ordinateur, rien ne se relance ; l'état revient aussitôt par `bar-mic`. */
  async function toggleMic() {
    if (!mic || mic.state === 'refused') return
    await invoke('session_microphone', { id, on: !mic.on }).catch(() => {})
  }
  /** Allumé (envoyé, ou en attente de la réponse de l'ordinateur) ; jamais quand l'ordinateur le refuse (le cœur). */
  const micLit = $derived(!!mic?.lit)
  /** « Allumer la caméra » / « Éteindre la caméra ». */
  async function toggleCamera() {
    if (!camera) return
    camera = await invoke<BarCamera>('session_camera', { id, on: camera.state === 0 }).catch(() => camera)
    await closeMenu().then(afterMenu)
  }

  /** Une webcam de la liste : gardée pour ce PC, prise tout de suite si la caméra est allumée. */
  async function pickCamera(c: string) {
    camera = await invoke<BarCamera>('session_camera_pick', { id, camera: c }).catch(() => camera)
    await closeMenu().then(afterMenu)
  }

  async function toggleKeepSound() {
    const before = keepSound
    keepSound = !keepSound
    try {
      await invoke('session_keep_sound', { id, on: keepSound })
    } catch (e) {
      keepSound = before
      showNotice(String(e))
    }
  }

  const command = (c: string) => invoke('session_command', { id, command: c })

  // MARK: - KyberNow Share

  /** Le nom d'un choix de « Qualité de l'image » : « Auto », « Comme l'hôte », « 4K · 60 Hz », « 1080p · 60 Hz », « 720p · 30 Hz ». */
  const qualityName = (q: ShareQuality) => t(`share.quality_${q}`)
  /** Ce que la puce montre : la qualité reçue quand Kyber la connaît, sinon celle qui est demandée. */
  const shownQuality = $derived(guest ? (guest.image ?? qualityName(guest.quality)) : '')
  /** Sur la ligne cochée : la qualité reçue, quand elle dit autre chose que le choix (« Auto » : « 1080p · 60 Hz »). */
  const receivedFor = (q: ShareQuality) => (guest && q === guest.quality && guest.image && guest.image !== qualityName(q) ? guest.image : '')

  /**
   * Une autre « Qualité de l'image » : l'app la dit à la Station et la retient pour la fois suivante ;
   * l'image de l'invité repart seule, celle de l'hôte ne bouge pas. La puce montre la nouvelle qualité
   * reçue dès que la Station l'a dite (événement `share-image`).
   */
  async function pickQuality(q: ShareQuality) {
    await closeMenu()
    afterMenu()
    if (!guest || q === guest.quality) return
    const mine = id
    const before = guest.quality
    asked = { id: mine, quality: q, until: Date.now() + 3000 }
    guest = { ...guest, quality: q }
    try {
      await invoke('share_quality', { id: mine, quality: q })
    } catch (e) {
      // La session n'a pas pris le choix : le menu redit celui qui reste.
      if (id === mine && guest) {
        asked = null
        guest = { ...guest, quality: before }
        showNotice(String(e))
      }
    }
  }

  /** Regarder : l'écran regardé (coché dans « Écran »), lu à l'ouverture du menu. */
  let watched = $state<number | null>(null)

  /**
   * « Écran » de qui regarde : la Station change l'écran du partage pour tous ceux qui le regardent, la session se
   * reconnecte sur lui (étapes « Premières images »). Un refus laisse l'écran tel quel.
   */
  async function pickScreen(display: number) {
    await closeMenu()
    afterMenu()
    if (!guest?.watch || display === watched) return
    watched = display
    try {
      await invoke('share_watch_screen', { id, display })
    } catch (e) {
      showNotice(String(e))
    }
  }

  /** Un avis bref à la place des statistiques ; la barre repart ensuite d'elle-même (sauf pointeur dessus ou menu ouvert). */
  function showNotice(text: string, panel: 'share' | 'lend' | 'camera_settings' | null = null, ms = 4000) {
    clearNotice()
    notice = text
    noticePanel = panel
    noticeTimer = setTimeout(() => {
      noticeTimer = null
      notice = null
      noticePanel = null
      noticeKind = null
      if (view === 'capsule' || (!inside && !menu)) invoke('bar_hide', { id, focus: false })
    }, ms)
  }

  /** La croix du bandeau de PyroWave : il repart tout de suite. */
  function closeBanner() {
    clearNotice()
    if (view === 'capsule') invoke('bar_hide', { id, focus: false })
  }

  /**
   * « Refaire le test » du bandeau du profil Auto : le panneau du test s'ouvre sur l'accueil à la fin de la session ; la
   * capsule du bandeau devient l'avis « Le test se fera à la fin de la session. ».
   */
  function testAgain() {
    invoke('autotest_later', { id }).catch(() => {})
    showNotice(t('autotest.later'))
  }

  /** « Passer en HEVC » : l'image repart en HEVC pour cette session (le choix de l'ordinateur reste). */
  async function switchToHevc() {
    const session = id
    closeBanner()
    try {
      await invoke('session_hevc', { id: session })
    } catch (e) {
      showNotice(String(e))
    }
  }

  function clearNotice() {
    if (noticeTimer) clearTimeout(noticeTimer)
    noticeTimer = null
    notice = null
    noticePanel = null
    noticeIcon = null
    noticeKind = null
  }

  /** Choisir l'avis d'une demande à rejoindre : le panneau de « Partager » s'ouvre, où « Accepter » et « Refuser » attendent. */
  async function openShareFromNotice() {
    const panel = noticePanel
    clearNotice()
    // « Ouvrir les Réglages » de la caméra refusée : les paramètres de Windows, la barre repart.
    if (panel === 'camera_settings') {
      invoke('open_camera_settings').catch(() => {})
      if (view === 'capsule') invoke('bar_hide', { id, focus: false })
      return
    }
    // La capsule laisse place à la barre, qui reste le temps de répondre (le panneau ouvert la tient).
    view = 'bar'
    held = true
    await reportWidth()
    if (panel === 'lend') await toggleLend()
    else await toggleShare()
  }

  /** Le nom de l'ordinateur de la session (titre du panneau). */
  const computerName = $derived(computers.find((c) => c.id === id)?.name ?? '')
  /** Le partage est inactif : Station trop ancienne, ou partage coupé sur l'ordinateur. */
  const blocked = $derived(share?.availability === 'unsupported' || share?.availability === 'disabled')
  /** Le panneau, sans le texte déjà dit par un « Partager » inactif. */
  const shownError = $derived(shareError && shareError !== share?.text ? shareError : null)
  const guestCount = $derived(share?.open ? share.guests.length : 0)
  /** Les demandes venues par le relais qui attendent l'hôte : elles ont leur pastille, et ne comptent pas parmi les invités. */
  const requestCount = $derived(share?.open ? share.requests.length : 0)
  /**
   * Le relais du partage et celui du code de prêt (lib/relay.svelte.ts) : joint, injoignable, pas de relais, ou
   * `waiting` (lien du relais en préparation, 10 s au plus : copie et QR code retenus).
   */
  const shareRelay = relayPhase(() => ({ state: share?.open ? share.relay : null, key: `${id}:${share?.code}` }))
  const relay = $derived(shareRelay.value)
  const lendRelay = relayPhase(() => ({ state: lend?.code?.relay, key: `${id}:${lend?.code?.code}` }))
  /** « Par le relais » : le chemin en toutes lettres (« Par le relais (TCP) » pour le repli), dans l'infobulle de la puce. */
  const routeTitle = $derived(route ? t(`relay.path_${route.transport}`) : '')
  /** « Joueur » dès qu'il a un droit (manettes, ou clavier et souris), « Spectateur » sinon. */
  const roleName = (r: ShareRole) => t(rolePlays(r) ? 'share.role_player' : 'share.role_spectator')

  /** Le dernier appui sur « Partager » est un doigt ou un stylet (pas une souris ni le clavier). */
  let shareTouch = false

  /**
   * « Partager » : ouvre le partage s'il ne l'est pas (code, lien, QR code) puis son panneau ; une
   * pastille d'invités le rouvre. Inactif (Station trop ancienne, partage coupé) : à la souris et au
   * clavier, il ne fait rien (l'infobulle dit pourquoi) ; au toucher, qui n'a pas d'infobulle, il reste
   * sélectionnable et ouvre le panneau réduit à la raison (docs/link-ui.md, « Partage »).
   */
  async function toggleShare() {
    if (menu === 'share') return toggle('share')
    const touched = shareTouch
    shareTouch = false
    if (blocked && !touched) return
    shareError = null
    copied = null
    if (!blocked && !share?.open) {
      if (opening) return
      opening = true
      // La barre a pu passer à une autre session pendant l'appel : le partage ne se range que chez la sienne.
      const mine = id
      try {
        const view = await invoke<Share>('share_open', { id: mine })
        shares.set(mine, view)
        if (id === mine) share = view
      } catch (e) {
        if (id === mine) shareError = String(e)
      } finally {
        opening = false
      }
    }
    await toggle('share')
  }

  /** Une action sur le partage : Admin répond avec le partage à jour (celui de la session qui l'a demandée). */
  async function shareAction(call: () => Promise<Share>) {
    // Une action à la fois : les droits d'un invité se déduisent de ce que le panneau montre, qui
    // n'est à jour qu'à la réponse d'Admin (deux clics d'affilée sur deux droits se défairaient).
    if (acting) return
    acting = true
    shareError = null
    const mine = id
    try {
      const view = await call()
      shares.set(mine, view)
      if (id === mine) share = view
    } catch (e) {
      if (id === mine) shareError = String(e)
    } finally {
      acting = false
    }
    await growForMenu()
  }

  const setRole = (g: ShareGuest, role: ShareRole) => shareAction(() => invoke<Share>('share_guest', { id, guest: g.id, role }))
  const kick = (g: ShareGuest) => shareAction(() => invoke<Share>('share_kick', { id, guest: g.id }))
  /**
   * « Accepter » : la demande devient un invité spectateur (inactif quand les quatre places sont prises) ;
   * « Refuser » : elle disparaît (son appareil ne redemande pas avant 10 minutes).
   */
  const accept = (g: ShareGuest) => (share?.full ? undefined : shareAction(() => invoke<Share>('share_accept', { id, guest: g.id })))
  const refuse = (g: ShareGuest) => shareAction(() => invoke<Share>('share_refuse', { id, guest: g.id }))
  const newCode = () => shareAction(() => invoke<Share>('share_code', { id }))
  /** « Laisser les invités parler » : vaut tout de suite pour les invités déjà là. */
  const guestsSpeak = (on: boolean) => shareAction(() => invoke<Share>('share_speak', { id, on }))

  async function stopSharing() {
    await shareAction(() => invoke<Share>('share_close', { id }))
    // Plus de partage : le panneau se referme (la barre repart si le pointeur n'y est plus).
    if (!share?.open && !shareError) {
      await closeMenu()
      afterMenu()
    }
  }

  /**
   * « Copier le lien » (partage, code de prêt) : l'adresse du client web ; sinon l'adresse sélectionnable, à copier à
   * la main. Rien tant que le lien du relais se prépare.
   */
  async function copyText(text: string, phase: RelayPhase, done: (r: 'ok' | 'fail' | null) => void, current: () => 'ok' | 'fail' | null) {
    if (!text || phase === 'waiting') return
    done(null)
    let ok = true
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      // Le presse-papiers de Windows, par l'app.
      ok = await invoke('copy_text', { text }).then(() => true, () => false)
    }
    done(ok ? 'ok' : 'fail')
    if (ok) setTimeout(() => current() === 'ok' && done(null), 3000)
    await growForMenu()
  }

  const copyLink = () =>
    copyText(share?.web || share?.link || '', relay, (r) => (copied = r), () => copied)

  /** Le lien se sélectionne en entier au premier clic (copie à la main). */
  const selectAll = (e: Event) => (e.currentTarget as HTMLInputElement).select()

  const apps = ['mac', 'windows', 'linux', 'ios', 'tvos', 'android', 'webos', 'web']
  /**
   * « iPhone ou iPad · hors de chez vous · 720p · 30 Hz · depuis 3 min » : l'app de l'invité, « hors de chez vous » s'il
   * est venu par le relais, sa qualité d'image si ce n'est pas celle de l'hôte, et son arrivée.
   */
  const guestMeta = (g: ShareGuest) =>
    [
      apps.includes(g.app) ? t(`share.app_${g.app}`) : '',
      g.away ? t('share.away') : '',
      g.image ?? '',
      g.since != null ? t('share.since', { duration: sinceText(g.since, now / 1000) }) : '',
    ]
      .filter(Boolean)
      .join(' · ')
  /** « iPhone ou iPad · hors de chez vous » : sous « {prénom} demande à rejoindre ». */
  const requestMeta = (g: ShareGuest) => [apps.includes(g.app) ? t(`share.app_${g.app}`) : '', t('share.away')].filter(Boolean).join(' · ')

  // MARK: - Prêt de l'ordinateur

  /** « Prêter l'ordinateur… » inactif : Station trop ancienne, prêt impossible sur cet ordinateur, ou coupé dans Admin (avec la raison). */
  /** L'état de l'enregistrement de la session servie ; le temps repart de son `elapsed`. */
  function setRecording(view: RecordingView | null) {
    recording = view?.available ? view : null
    recordingAt = Date.now()
    recordingTick = recordingAt
    reportWidth()
  }

  /**
   * Le temps écoulé, chaque seconde (le même que sur les autres appareils : il part de la Station), mis en forme par
   * le cœur (`recording_clock`). « 59:59 » devient « 1:00:00 » : la barre s'élargit, l'app le sait.
   */
  let recordingTime = $state('')
  const recordingSeconds = $derived(recording?.active ? recording.elapsed + Math.max(0, Math.floor((recordingTick - recordingAt) / 1000)) : null)
  $effect(() => {
    const seconds = recordingSeconds
    if (seconds === null) {
      recordingTime = ''
      return
    }
    invoke<string>('recording_clock', { seconds })
      .then((time) => {
        const wider = time.length !== untrack(() => recordingTime.length)
        recordingTime = time
        if (wider) reportWidth()
      })
      .catch(() => {})
  })
  const recordShortcut = $derived(t('bar.record_shortcut'))
  const recordText = (text: string) => fillRecording(text, recordingTime, recordShortcut)
  /** Coupé dans Admin (et rien en cours) : estompé, avec la raison. */
  const recordBlocked = $derived(!!recording && !recording.allowed && !recording.active)

  $effect(() => {
    if (!recording?.active) return
    const timer = setInterval(() => (recordingTick = Date.now()), 1000)
    return () => clearInterval(timer)
  })

  /** « Enregistrer » ou la pastille : lance ou arrête ; le refus s'affiche à la place des mesures. */
  async function record() {
    const touched = recordTouch
    recordTouch = false
    if (!recording || recordActing) return
    if (recordBlocked) {
      // À la souris, l'infobulle dit la raison ; au toucher, un avis.
      if (touched) showNotice(recording.texts.disabled)
      return
    }
    const mine = id
    recordActing = true
    try {
      const view = await invoke<RecordingView | null>('session_record', { id: mine, record: !recording.active })
      if (id === mine) setRecording(view)
    } catch (e) {
      if (id === mine) showNotice(String(e))
    } finally {
      recordActing = false
    }
  }

  const lendBlocked = $derived(lend?.availability === 'unsupported' || lend?.availability === 'unavailable' || lend?.availability === 'disabled')
  const lendText = $derived(
    lend?.availability === 'unsupported'
      ? t('lend.unsupported')
      : lend?.availability === 'unavailable'
        ? t('lend.unavailable')
        : lend?.availability === 'disabled'
          ? t('lend.disabled')
          : null,
  )
  /** Une demande pendant un créneau : son texte dit déjà le préavis du créneau. */
  const slotAsked = $derived(lend?.requests.some((r) => r.kind === 'slot') ?? false)
  const lendRequests = $derived(lend?.requests.length ?? 0)
  /** Le dernier appui sur « Prêter l'ordinateur… » est un doigt ou un stylet (comme « Partager »). */
  let lendTouch = false

  function trustSeen() {
    try {
      const seen = localStorage.getItem('kybernow.lend.trust') === '1'
      localStorage.setItem('kybernow.lend.trust', '1')
      return seen
    } catch {
      return false
    }
  }

  /**
   * « Prêter l'ordinateur… » : le panneau, avec le prêt tel qu'Admin le dit maintenant. Inactif : à la souris, rien
   * (l'infobulle dit pourquoi) ; au toucher, le panneau réduit à la raison.
   */
  async function toggleLend() {
    if (menu === 'lend') return toggle('lend')
    const touched = lendTouch
    lendTouch = false
    if (lendBlocked && !touched) return
    lendError = null
    lendCopied = null
    trustOnce = !trustSeen()
    const mine = id
    invoke<LendPanel>('lend_state', { id: mine })
      .then((view) => {
        lends.set(mine, view)
        if (id === mine) {
          lend = view
          if (menu === 'lend') growForMenu()
        }
      })
      .catch((e) => {
        if (id === mine) {
          lendError = String(e)
          if (menu === 'lend') growForMenu()
        }
      })
    await toggle('lend')
  }

  /** Une action du prêt : Admin répond avec le prêt à jour (celui de la session qui l'a demandée). */
  async function lendAction(call: () => Promise<LendPanel>) {
    if (lendActing) return
    lendActing = true
    lendError = null
    const mine = id
    try {
      const view = await call()
      lends.set(mine, view)
      if (id === mine) lend = view
    } catch (e) {
      if (id === mine) lendError = String(e)
    } finally {
      lendActing = false
    }
    await growForMenu()
  }

  const createCode = () =>
    lendAction(() => invoke<LendPanel>('lend_code', { id, duration: lendDuration === 'none' ? null : Number(lendDuration), steam: lendSteam }))
  const cancelCode = () => lendAction(() => invoke<LendPanel>('lend_cancel_code', { id }))
  /** « Accepter » (avec le compte Steam choisi) ou « Refuser » une demande d'emprunt. */
  const answer = (r: LendRequest, accept: boolean) => lendAction(() => invoke<LendPanel>('lend_answer', { id, request: r.id, accept, steam: lendSteam }))
  /** « iPhone ou iPad · hors de chez vous » : sous « {prénom} veut emprunter l'ordinateur. » */
  const lendRequestMeta = (r: LendRequest) => [apps.includes(r.app) ? t(`share.app_${r.app}`) : '', r.away ? t('share.away') : ''].filter(Boolean).join(' · ')

  /** « Copier le lien » du code de prêt : l'adresse du client web, comme le partage (et comme lui, après le lien du relais). */
  const copyLendLink = () =>
    copyText(lend?.code?.web || lend?.code?.link || '', lendRelay.value, (r) => (lendCopied = r), () => lendCopied)

  /** L'ami qui emprunte : « Encore 1 h 20 » (jusqu'à la fin du préavis s'il y en a un), ou « Jusqu'à ce que {hôte} reprenne ». */
  const borrowLeft = $derived.by(() => {
    if (!borrow) return ''
    const end = borrow.notice?.at ?? borrow.until
    return end ? leftText(end, now / 1000) : t('lend.until_taken', { host: borrow.host })
  })

  /** « Rendre l'ordinateur », confirmé : le prêt finit pour de bon, puis la session. */
  async function giveBack() {
    await closeMenu()
    try {
      await invoke('lend_give_back', { id })
    } catch (e) {
      showNotice(String(e))
    }
  }
</script>



<!--
  Une puce de la barre : icône, libellé (rien en barre étroite, le libellé accessible reste), ▾ quand elle ouvre un
  menu. Le même dessin que les puces de l'app Mac (SessionChrome.swift, `chip`).
-->
<!-- Une commande de la barre, ou, passée dans « Plus » (barre étroite qui ne tient pas), rien : « Plus » prend la
     place de la première retirée (docs/link-ui.md, « Menu « Plus » »). -->
{#snippet slot(k: Overflow, chip: Snippet)}
  {#if !moved(k)}
    {@render chip()}
  {:else if firstMoved === k}
    {@render moreMenu()}
  {/if}
{/snippet}

<!-- « Plus » : les commandes retirées, avec leur nom et leur état ; chacune ouvre le même menu, ou fait la même
     bascule, que sa puce (« Presse-papiers » sans action). -->
{#snippet moreMenu()}
  <div class="anchor">
    <button
      class="chip"
      class:open={menu === 'more' || (!!menu && moved(menu as Overflow))}
      aria-haspopup="menu"
      aria-expanded={menu === 'more'}
      aria-label={t('bar.more')}
      title={t('bar.more_help')}
      onclick={() => toggle('more')}
    >
      {@render chipBody('more', t('bar.more'))}
    </button>
    {#if menu === 'more'}
      <div class="menu more" role="menu" use:menuKeys={closeMenu} aria-label={t('bar.more')}>
        {#each overflowItems.filter(moved) as k (k)}
          {#if k === 'computers'}
            <button role="menuitem" onclick={() => toggle('computers')}><span class="tick"></span><span class="name">{t('bar.computers')}</span><span class="hint">›</span></button>
          {:else if k === 'keys'}
            <button role="menuitem" onclick={() => toggle('keys')}><span class="tick"></span><span class="name">{t('bar.keys')}</span><span class="hint">›</span></button>
          {:else if k === 'mouse'}
            <button role="menuitem" onclick={() => toggle('mouse')}><span class="tick"></span><span class="name">{t('bar.mouse')}</span><span class="hint">{mouseLabel} ›</span></button>
          {:else if k === 'keep_sound'}
            <button role="menuitemcheckbox" aria-checked={keepSound} onclick={() => closeMenu().then(afterMenu).then(toggleKeepSound)}>
              <span class="tick">{#if keepSound}<Icon name="check" size={14} stroke={2.2} />{/if}</span><span class="name">{t('bar.keep_sound')}</span><span class="hint"></span>
            </button>
          {:else if k === 'mic' && mic}
            <button role="menuitemcheckbox" aria-checked={micLit} aria-disabled={mic.state === 'refused'} class:inert={mic.state === 'refused'} title={mic.tooltip} onclick={() => mic?.state !== 'refused' && closeMenu().then(afterMenu).then(toggleMic)}>
              <span class="tick">{#if micLit}<Icon name="check" size={14} stroke={2.2} />{/if}</span><span class="name">{t('micro.app_setting')}</span><span class="hint">{mic.state === 'refused' ? (mic.reason ?? '') : ''}</span>
            </button>
          {:else if k === 'camera' && camera}
            <button role="menuitem" onclick={() => toggle('camera')}>
              <span class="tick">{#if camera.state === 2 || camera.state === 3}<Icon name="check" size={14} stroke={2.2} />{/if}</span><span class="name">{t('camera.camera')}</span><span class="hint">›</span>
            </button>
          {:else if k === 'clipboard'}
            <button role="menuitemcheckbox" aria-checked={clipboard} aria-disabled="true" class="inert" title={clipboard ? t('bar.clipboard_on') : t('bar.clipboard_off')}>
              <span class="tick">{#if clipboard}<Icon name="check" size={14} stroke={2.2} />{/if}</span><span class="name">{t('bar.clipboard')}</span><span class="hint"></span>
            </button>
          {:else if k === 'shortcuts'}
            <button role="menuitem" onclick={() => toggle('shortcuts')}><span class="tick"></span><span class="name">{shortcutTexts?.entry}</span><span class="hint">{shortcutTexts?.shortcut ? `(${shortcutTexts.shortcut})` : ''}</span></button>
          {:else if k === 'fullscreen'}
            <button role="menuitem" onclick={() => closeMenu().then(afterMenu).then(() => command('fullscreen'))}><span class="tick"></span><span class="name">{t('bar.fullscreen')}</span><span class="hint">{t('bar.fullscreen_shortcut').trim()}</span></button>
          {/if}
        {/each}
      </div>
    {:else if menu === 'computers' && moved('computers')}
      {@render computersMenu()}
    {:else if menu === 'keys' && moved('keys')}
      {@render keysMenu()}
    {:else if menu === 'mouse' && moved('mouse')}
      {@render mouseMenu()}
    {:else if menu === 'camera' && moved('camera')}
      {@render cameraMenu()}
    {/if}
  </div>
{/snippet}

{#snippet keysMenu()}
  <div class="menu keys" role="menu" use:menuKeys={closeMenu} aria-label={t('bar.keys')}>
    {#each keys as k (k.id)}
      <button role="menuitem" onclick={() => pickKeys(k.id)}>
        <span class="name">{k.name}</span><span class="hint">{k.hint}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#snippet mouseMenu()}
  <div class="menu" role="menu" use:menuKeys={closeMenu} aria-label={t('bar.mouse')}>
    {#each mouseChoices as m (m.id)}
      <button role="menuitemradio" aria-checked={m.id === mouseSetting} onclick={() => pickMouse(m.id)}>
        <span class="tick">{#if m.id === mouseSetting}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
        <span class="name">{m.name}</span><span class="hint"></span>
      </button>
    {/each}
    {#if pen}
      <!-- « Stylet » (docs/link-ui.md) : sous les choix de la souris, séparé par un trait ; le raccourci à droite du titre. -->
      <div class="menu-sep" role="separator"></div>
      <div class="menu-title pen-title" aria-hidden="true"><span>{pen.title}</span><span class="hint">{t('bar.pen_shortcut')}</span></div>
      <div class="pen-choices" role="group" aria-label={pen.title}>
        {#each pen.choices as c (c.key)}
          <button role="menuitemradio" aria-checked={c.key === pen.mode} title={pen.help} onclick={() => pickPen(c.key)}>
            <span class="tick">{#if c.key === pen.mode}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
            <span class="name">{c.label}</span><span class="hint"></span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet cameraMenu()}
  {#if camera}
    <div class="menu" role="menu" use:menuKeys={closeMenu} aria-label={t('camera.camera')}>
      <button role="menuitem" onclick={toggleCamera}>
        <span class="tick"></span><span class="name">{camera.state === 0 ? t('camera.turn_on') : t('camera.turn_off')}</span><span class="hint"></span>
      </button>
      {#each camera.cameras as c (c.id)}
        <button role="menuitemradio" aria-checked={c.id === camera.current} onclick={() => pickCamera(c.id)}>
          <span class="tick">{#if c.id === camera.current}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
          <span class="name">{c.name}</span><span class="hint"></span>
        </button>
      {/each}
    </div>
  {/if}
{/snippet}

{#snippet computersMenu()}
    <div class="menu computers" role="menu" use:menuKeys={closeMenu} aria-label={t('bar.computers')}>
      {#each others as c (c.id)}
        {@const inert = c.pick === 'full' || c.pick === 'waking' || c.pick === 'busy'}
        <button
          role="menuitemcheckbox"
          aria-checked={c.pick === 'show'}
          aria-disabled={inert}
          class:inert
          onclick={() => !inert && pickComputer(c)}
        >
          <span class="tick">{#if c.pick === 'show'}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
          <span class="name"><span class="dot {c.dot}" aria-hidden="true"></span>{t('bar.computer', { name: c.name, state: stateText(c) })}</span>
          <span class="hint">{hintOf(c)}</span>
        </button>
      {/each}
      {#if full}<p class="note" role="note">{t('common.four_at_most')}</p>{/if}
      {#if refusal}<p class="note refusal" role="alert">{refusal}</p>{/if}
    </div>
{/snippet}

{#snippet computersChip()}
  <!-- Plusieurs ordinateurs : présenté comme les autres menus ; absent sans autre ordinateur. -->
  <div class="anchor">
    <button class="chip" class:open={menu === 'computers'} aria-haspopup="menu" aria-expanded={menu === 'computers'} aria-label={t('bar.computers')} title={t('bar.computers')} onclick={() => toggle('computers')}>
      {@render chipBody('tower', t('bar.computers'), true)}
    </button>
    {#if menu === 'computers'}{@render computersMenu()}{/if}
  </div>
{/snippet}

{#snippet clipboardChip()}
  <span class="chip still" class:dim={!clipboard} role="img" aria-label={t('bar.clipboard')} title={clipboard ? t('bar.clipboard_on') : t('bar.clipboard_off')}>
    {@render chipBody('clipboard', t('bar.clipboard'))}
  </span>
{/snippet}

{#snippet chipBody(icon: string, text: string, caret = false, keepText = false)}
  <Icon name={icon} size={18} stroke={1.7} />
  {#if !compact || keepText}<span class="ctext">{text}</span>{/if}
  {#if caret}<span class="caret" aria-hidden="true">▾</span>{/if}
{/snippet}

<!-- « HDR », cochable (écran HDR seulement) ; son texte reste même en barre étroite ; inactif avec la raison. -->
{#snippet hdrChip()}
  {#if hdr}
    <button
      class="chip"
      class:on={hdr.on}
      class:dim={!hdr.available}
      disabled={!hdr.available}
      aria-pressed={hdr.on}
      aria-label={hdr.on ? t('hdr.on') : t('hdr.off')}
      title={hdr.reason ?? t('hdr.help')}
      onclick={toggleHdr}
    >
      {@render chipBody('sparkle', 'HDR', false, true)}
    </button>
  {/if}
{/snippet}

<!-- Le haut-parleur : « Stéréo », « 5.1 », « Son coupé » ; à partir de deux sessions, le bouton « Garder le son ». -->
{#snippet soundChip()}
  {#if soundOff || sessionCount < 2}
    <span class="chip still" role="img" aria-label={audioLabel} title={audioLabel}>{@render chipBody(soundOff ? 'speaker-off' : 'speaker', audioLabel)}</span>
  {:else}
    <button class="chip" class:on={keepSound} aria-pressed={keepSound} aria-label={t('bar.keep_sound')} title={t('bar.keep_sound')} onclick={toggleKeepSound}>
      {@render chipBody('speaker', audioLabel)}
    </button>
  {/if}
{/snippet}

<!-- « Micro » : allumé quand il est envoyé, « Micro coupé » sinon (micro barré) ; estompé et inactif avec la raison
     quand l'ordinateur ne le prend pas. -->
{#snippet micChip()}
  {#if mic}
    <button
      class="chip"
      class:on={micLit}
      class:dim={mic.state === 'refused'}
      disabled={mic.state === 'refused'}
      aria-pressed={micLit}
      aria-label={mic.label}
      title={mic.tooltip}
      onclick={toggleMic}
    >
      {@render chipBody(micLit ? 'mic' : 'mic-off', mic.label)}
    </button>
  {/if}
{/snippet}

<!-- Caméra (seulement si l'ordinateur la propose) : estompée éteinte, rouge avec un point quand elle part ;
     menu « Allumer la caméra » / « Éteindre la caméra », puis les webcams de ce PC, celle choisie cochée. -->
{#snippet cameraChip()}
  {#if camera?.offered}
    <div class="anchor">
      <button
        class="chip"
        class:open={menu === 'camera'}
        class:dim={camera.state === 0}
        class:live={camera.state === 2 || camera.state === 3}
        aria-haspopup="menu"
        aria-expanded={menu === 'camera'}
        aria-label={camera.state === 0 ? t('camera.turn_on') : t('camera.turn_off')}
        title={(camera.state === 0 ? t('camera.turn_on') : t('camera.turn_off')) + t('camera.shortcut')}
        onclick={() => toggle('camera')}
      >
        {#if camera.state === 2}<span class="dot" aria-hidden="true"></span>{/if}
        {@render chipBody(camera.state === 0 ? 'camera-off' : 'camera', camera.state === 1 ? t('camera.starting') : t('camera.camera'), true)}
      </button>
      {#if menu === 'camera'}{@render cameraMenu()}{/if}
    </div>
  {/if}
{/snippet}

<!-- Souris : le mode du moment ; menu « Auto », « Souris du bureau », « Souris des jeux », le réglage coché. -->
{#snippet mouseChip()}
  <div class="anchor">
    <button
      class="chip"
      class:open={menu === 'mouse'}
      aria-haspopup="menu"
      aria-expanded={menu === 'mouse'}
      aria-label={t('bar.labelled', { name: t('bar.mouse'), value: mouseLabel })}
      title={t('bar.mouse_help')}
      onclick={() => toggle('mouse')}
    >
      {@render chipBody(stats?.relative ? 'crosshair' : 'cursor', mouseLabel, true)}
    </button>
    {#if menu === 'mouse'}{@render mouseMenu()}{/if}
  </div>
{/snippet}

<!-- Touches (Windows et Linux) : Ctrl + Alt + Suppr, ⊞, Alt + Tab, Impr. écran. -->
{#snippet keysChip()}
  <div class="anchor">
    <button class="chip" class:open={menu === 'keys'} aria-haspopup="menu" aria-expanded={menu === 'keys'} aria-label={t('bar.keys')} title={t('bar.keys')} onclick={() => toggle('keys')}>
      {@render chipBody('keyboard', t('bar.keys'), true)}
    </button>
    {#if menu === 'keys'}{@render keysMenu()}{/if}
  </div>
{/snippet}

<!-- Raccourcis : icône seule (un point d'interrogation dans un rond), juste avant le plein écran ; elle ouvre la liste. -->
{#snippet shortcutsButton()}
  <button
    class="icon"
    class:open={menu === 'shortcuts'}
    aria-haspopup="dialog"
    aria-expanded={menu === 'shortcuts'}
    aria-label={shortcutTexts?.entry}
    title={shortcutTexts?.tooltip}
    onclick={() => toggle('shortcuts')}
  >
    <Icon name="question" size={18} stroke={1.7} />
    <!-- En colonne, son libellé à côté de l'icône. -->
    <span class="ctext clabel">{shortcutTexts?.entry ?? ''}</span>
  </button>
{/snippet}

<!-- Plein écran : absent avec plusieurs écrans (les fenêtres y restent). -->
{#snippet fullscreenButton()}
  {#if !multi}
    <button class="icon" aria-label={t('bar.fullscreen') + t('bar.fullscreen_shortcut')} title={t('bar.fullscreen') + t('bar.fullscreen_shortcut')} onclick={() => command('fullscreen')}>
      <Icon name="fullscreen" size={18} stroke={1.7} />
      <span class="ctext clabel">{t('bar.fullscreen')}</span>
    </button>
  {/if}
{/snippet}

<!-- Les mesures en direct : un bouton qui ouvre « Statistiques ». -->
{#snippet statsButton()}
  <div class="slot">
    <button
      class="stats"
      class:hidden={!!notice}
      class:open={menu === 'stats'}
      aria-haspopup="dialog"
      aria-expanded={menu === 'stats'}
      aria-label={t('bar.statistics')}
      title={(menu === 'stats' ? t('bar.close_statistics') : t('bar.statistics')) + t('bar.statistics_shortcut')}
      onclick={() => toggle('stats')}
    >
      {#if stats?.latency_ms != null}
        <span class="lat" title={stats.audio_ms != null ? t('bar.audio', { ms: ms(stats.audio_ms, 0), gaps: stats.audio_gaps ?? 0 }) : undefined}>
          <span class="mono lit">{ms(stats.latency_ms)} ms</span>
          <svg class="spark" width="64" height="22" viewBox="0 0 70 20" preserveAspectRatio="none" aria-hidden="true"><polyline points={spark} fill="none" stroke="#9A8CFF" stroke-width="1.5" /></svg>
        </span>
      {:else}
        <span class="mono fps">{stats ? t('bar.fps', { fps: stats.fps }) : '—'}</span>
      {/if}
      {#if !compact && stats}<span class="mono info">{infoLine(stats)}</span>{/if}
    </button>
    {#if menu === 'stats'}
      <div class="menu statspanel" role="dialog" aria-label={t('stats.title')}>
        <StatsPanel {stats} {seconds} {losses} route={route ? t(`relay.path_${route.transport}`) : t('relay.path_direct')} camera={camera?.line ?? null} onclose={() => toggle('stats')} />
      </div>
    {/if}
    {#if notice}
      <!-- Une erreur d'une action de la barre (qualité refusée, rendu impossible), à la place des mesures. -->
      <div class="notice" role="status">{notice}</div>
    {/if}
  </div>
{/snippet}

<!-- Enregistrement de la session, hôte : « Enregistrer », ou pendant la pastille rouge qui l'arrête (« 02:14 » seul en barre étroite). -->
{#snippet recordButton()}
  {#if recording?.active}
    <button
      class="chip rec"
      aria-label={recording.texts.stop}
      title={recordText(recording.texts.stop_tooltip)}
      aria-disabled={recordActing}
      onclick={record}
    >
      <span class="recdot beat" aria-hidden="true"></span>
      <span class="ctext time" role="timer">{compact ? recordingTime : recordText(recording.texts.pill)}</span>
    </button>
  {:else if recording}
    <button
      class="chip"
      class:inert={recordBlocked}
      aria-disabled={recordBlocked || recordActing}
      aria-label={recordBlocked ? recording.texts.disabled : recording.texts.record}
      title={recordBlocked ? recording.texts.disabled : recordText(recording.texts.record_tooltip)}
      onpointerdown={(e) => (recordTouch = e.pointerType === 'touch' || e.pointerType === 'pen')}
      onclick={record}
    >
      <span class="recdot" aria-hidden="true"></span>
      {#if !compact}<span class="ctext">{recording.texts.record}</span>{/if}
    </button>
  {/if}
{/snippet}

<!-- Enregistrement de la session, invité : la pastille seule, sans action. -->
{#snippet guestRecordPill()}
  {#if recording?.active}
    <span class="chip still rec" role="img" aria-label={recording.texts.guest_pill} title={recording.texts.guest_tooltip}>
      <span class="recdot beat" aria-hidden="true"></span><span class="ctext">{recording.texts.guest_pill}</span>
    </span>
  {/if}
{/snippet}

<!-- Par le relais (hors de chez vous) : toujours visible, dans la barre. -->
{#snippet relayChip()}
  {#if route?.via_relay}
    <span class="chip still relay" class:tcp={route.transport === 'relay_tcp'} role="img" aria-label={t('relay.via')} title={routeTitle}>{@render chipBody('globe', t('relay.via'))}</span>
  {/if}
  {#if pyroLink}
    <!-- PyroWave en Wi-Fi ou par le relais : la puce ambre (docs/link-ui.md « PyroWave ») ; son texte reste en barre étroite. -->
    {@const text = t(pyroLink === 'relay' ? 'pyrowave.banner_relay' : 'pyrowave.banner_wifi')}
    <span class="chip still pyro" role="img" aria-label={text} title={text}>{@render chipBody(pyroLink === 'relay' ? 'globe' : 'wifi', text, false, true)}</span>
  {/if}
{/snippet}

<!-- Clic ailleurs (la session) : le menu se referme. -->
<svelte:window
  onresize={() => menu && growForMenu()}
  onblur={() => menu && closeMenu().then(afterMenu)}
  onmousemove={track}
  onmouseout={leave}
  onpointerdown={(e) => {
    // Clic dans la partie transparente sous la barre (sur l'image, à côté de la liste des raccourcis) : le menu se referme.
    // `div.bar` : la page elle-même porte la classe `bar` (`html.bar`), qui ne compte pas.
    if (!menu || (e.target as Element).closest('div.bar, .shortcutpanel')) return
    if (menu === 'shortcuts') closeShortcuts()
    else closeMenu().then(afterMenu)
  }}
  onkeydown={(e) => {
    // La liste des raccourcis ouverte : Échap ou Ctrl+Alt+Maj+/ la ferment (elle passe avant le reste).
    shortcutKeys(e)
    // Échap (docs/link-ui.md, « Bouton flottant ») : un menu ouvert se referme, sinon la
    // barre, et le clavier revient à la session. Un menu qui a le clavier le fait déjà (menukeys).
    if (e.key !== 'Escape' || e.defaultPrevented || view !== 'bar') return
    e.preventDefault()
    if (menu) closeMenu().then(afterMenu)
    else invoke('bar_hide', { id })
  }}
/>

{#if view === 'capsule'}
  <!-- Un avis bref seul, en haut de l'image ; celui d'une demande se choisit et ouvre son panneau. -->
  {#if notice && noticeKind === 'auto_network'}
    <!-- Profil Auto, autre réseau que celui du test : titre, « Le débit adaptatif s'en charge. », « Refaire le test » (le panneau à la fin de la session), croix. -->
    <div class="capsule banner" role="status" style:--room="{room}px" bind:this={bar}>
      <Icon name="wand" size={15} stroke={1.8} />
      <strong>{t('autotest.other_network')}</strong>
      <span>{t('autotest.other_network_text')}</span>
      <button class="switch" onclick={testAgain}>{t('autotest.again')}</button>
      <button class="x" aria-label={t('common.close')} title={t('common.close')} onclick={closeBanner}>✕</button>
    </div>
  {:else if notice && noticeKind}
    <!-- Le bandeau de PyroWave (Wi-Fi, relais, réseau qui sature) : titre, texte, « Passer en HEVC », croix. -->
    <div class="capsule banner" role="status" style:--room="{room}px" bind:this={bar}>
      <Icon name={noticeKind === 'pyrowave_relay' ? 'globe' : noticeKind === 'pyrowave_strained' ? 'warning' : 'wifi'} size={15} stroke={1.8} />
      <strong>{t(noticeKind === 'pyrowave_relay' ? 'pyrowave.banner_relay' : noticeKind === 'pyrowave_strained' ? 'pyrowave.banner_strained' : 'pyrowave.banner_wifi')}</strong>
      <span>{notice}</span>
      <button class="switch" onclick={switchToHevc}>{t('pyrowave.switch_hevc')}</button>
      <button class="x" aria-label={t('common.close')} title={t('common.close')} onclick={closeBanner}>✕</button>
    </div>
  {:else if notice && noticePanel}
    <button class="capsule choice" aria-live="polite" onclick={openShareFromNotice} style:--room="{room}px" bind:this={bar}>
      <Icon name={noticePanel === 'lend' ? 'key' : noticePanel === 'camera_settings' ? 'camera' : 'share'} size={15} stroke={1.8} />{notice}
      {#if noticePanel === 'camera_settings'}<strong class="open">{t('camera.open_settings')}</strong>{/if}
    </button>
  {:else if notice}
    <div class="capsule" role="status" style:--room="{room}px" bind:this={bar}><Icon name={noticeIcon ?? 'monitor'} size={15} stroke={1.8} />{notice}</div>
  {/if}
{:else}
<div
  class="bar"
  class:compact
  class:t1={tight >= 1}
  class:t2={tight >= 2}
  class:t3={tight >= 3}
  class:t4={tight >= 4}
  class:t5={tight >= 5}
  class:t6={tight >= 6}
  class:padmode={psBar?.pad_mode}
  class:column={!!column}
  class:left={!!column && !column.right}
  style:--room="{room}px"
  style:--colx="{columnAt.x}px"
  style:--coly="{columnAt.y}px"
  style:--colh={columnAt.height > 0 ? `${columnAt.height}px` : 'none'}
  role="toolbar"
  aria-label={t('bar.toolbar')}
  tabindex="-1"
  bind:this={bar}
>
  <Mark size={22} state="now" lit />
  {#if psBar}
  <PsBarView b={psBar} stats={psStats} lines={psLines} {menu} {route} {routeTitle} {ringed} act={psAct} shortcuts={shortcutTexts} />
  {:else if borrow}
    <!-- L'ami qui emprunte : « Prêté par {hôte} » et le temps restant (rien n'est changé sur l'ordinateur). -->
    <span class="title" title={t('lend.lent_by', { host: borrow.host })}>{t('lend.lent_by', { host: borrow.host })}</span>
    <span class="left" class:soon={!!borrow.notice} role="timer" title={borrowLeft}>{borrowLeft}</span>
    <!-- En colonne : les mesures juste sous l'ordinateur. -->
    {#if column}{@render statsButton()}{/if}
    <span class="sep"></span>
    {@render relayChip()}
    {#if !column}{@render statsButton()}{/if}
    <span class="sep"></span>
    {@render hdrChip()}
    {@render slot('keep_sound', soundChip)}
    {@render slot('mic', micChip)}
    {@render slot('camera', cameraChip)}
    {@render slot('mouse', mouseChip)}
    {@render slot('keys', keysChip)}
    <span class="sep"></span>
    {@render slot('shortcuts', shortcutsButton)}
    {@render slot('fullscreen', fullscreenButton)}
    <!-- « Se déconnecter » ferme la session sans rendre l'ordinateur (l'ami peut revenir pendant 15 min) ;
         « Rendre l'ordinateur », confirmé, le rend. -->
    <button class="quit soft" aria-label={t('bar.disconnect')} title={t('bar.disconnect') + t('bar.disconnect_shortcut')} onclick={() => command('disconnect')}>
      <Icon name="power" size={16} stroke={1.9} /><span class="qtext">{t('bar.disconnect')}</span>
    </button>
    <div class="anchor">
      <button class="quit" aria-label={t('lend.give_back')} title={t('lend.give_back')} aria-haspopup="dialog" aria-expanded={menu === 'giveback'} onclick={() => toggle('giveback')}>
        <Icon name="key" size={16} stroke={1.9} /><span class="qtext">{t('lend.give_back')}</span>
      </button>
      {#if menu === 'giveback'}
        <div class="menu giveback" role="alertdialog" aria-label={t('lend.give_back_confirm', { host: borrow.host })}>
          <p class="confirm">{t('lend.give_back_confirm', { host: borrow.host })}</p>
          <div class="foot">
            <button class="danger-solid" onclick={giveBack}>{t('lend.give_back')}</button>
            <button class="ghost" onclick={() => closeMenu().then(afterMenu)}>{t('common.cancel')}</button>
          </div>
        </div>
      {/if}
    </div>
  {:else if guest}
    <!-- Invité d'un partage : « Invité sur {nom} », son rôle ; ni profil, ni réglages, ni presse-papiers. -->
    <span class="title" {title}>{title}</span>
    {#if column}{@render statsButton()}{/if}
    <span class="sep"></span>
    <span class="chip still" class:play={rolePlays(guest.role)} role="img" aria-label={roleName(guest.role)}>{@render chipBody(roleIcon(guest.role), roleName(guest.role))}</span>
    {@render guestRecordPill()}
    {@render relayChip()}
    {#if !column}{@render statsButton()}{/if}
    <span class="sep"></span>
    {@render slot('keep_sound', soundChip)}
    {@render slot('mic', micChip)}
    <!-- « Qualité de l'image » : la qualité reçue, et les cinq choix. -->
    <div class="anchor">
      <button
        class="chip"
        class:open={menu === 'quality'}
        aria-haspopup="menu"
        aria-expanded={menu === 'quality'}
        aria-label={t('bar.labelled', { name: t('share.quality'), value: shownQuality })}
        title={t('share.quality')}
        onclick={() => toggle('quality')}
      >
        {@render chipBody('monitor', shownQuality, true)}
      </button>
      {#if menu === 'quality'}
        <div class="menu quality" role="menu" use:menuKeys={closeMenu} aria-label={t('share.quality')}>
          <div class="menu-title" aria-hidden="true">{t('share.quality')}</div>
          {#each shareQualities as q (q)}
            <button role="menuitemradio" aria-checked={q === guest.quality} onclick={() => pickQuality(q)}>
              <span class="tick">{#if q === guest.quality}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
              <span class="name">{qualityName(q)}</span><span class="hint">{receivedFor(q)}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <!-- Regarder, plusieurs écrans dont on peut changer : « Écran » et la liste (mots du cœur). -->
    {#if guest.watch && guest.watch.screens.length > 1}
      <div class="anchor">
        <button class="chip" class:open={menu === 'screen'} aria-haspopup="menu" aria-expanded={menu === 'screen'} aria-label={guest.watch.screen} title={guest.watch.screen} onclick={() => toggle('screen')}>
          {@render chipBody('monitor', guest.watch.screen, true)}
        </button>
        {#if menu === 'screen'}
          <div class="menu quality" role="menu" use:menuKeys={closeMenu} aria-label={guest.watch.screen}>
            <div class="menu-title" aria-hidden="true">{guest.watch.screen}</div>
            {#each guest.watch.screens as sc (sc.id)}
              <button role="menuitemradio" aria-checked={sc.id === watched} onclick={() => pickScreen(sc.id)}>
                <span class="tick">{#if sc.id === watched}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
                <span class="name">{sc.label}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
    <!-- Un invité n'a la souris et les touches que si l'hôte lui a donné le clavier et la souris. -->
    {#if roleKbm(guest.role)}
      {@render slot('mouse', mouseChip)}
      {@render slot('keys', keysChip)}
    {/if}
    <span class="sep"></span>
    {@render slot('shortcuts', shortcutsButton)}
    {@render slot('fullscreen', fullscreenButton)}
    <!-- Qui regarde : « Arrêter de regarder » (mot du cœur) à la place de « Quitter le partage ». -->
    {@const leave = guest.watch?.stop ?? t('share.leave')}
    <button class="quit" aria-label={leave} title={leave + t('bar.disconnect_shortcut')} onclick={() => command('disconnect')}>
      <Icon name="power" size={16} stroke={1.9} /><span class="qtext">{leave}</span>
    </button>
  {:else}
    <span class="title" {title}>{title}</span>
    {#if column}{@render statsButton()}<span class="sep"></span>{/if}
    {#if others.length > 0}{@render slot('computers', computersChip)}{/if}
    <!-- KyberNow Share : « Partager », ses pastilles dans le bouton (« 2 invités », « 1 demande ») ;
         inactif, il est estompé et dit pourquoi (infobulle, ou son panneau au toucher). -->
    <div class="anchor">
      <button
        class="chip"
        class:on={!!share?.open}
        class:open={menu === 'share'}
        class:inert={blocked}
        aria-haspopup="dialog"
        aria-expanded={menu === 'share'}
        aria-disabled={blocked}
        aria-label={[t('share.share'), guestCount > 0 ? t(guestCount === 1 ? 'share.guests_one' : 'share.guests_other', { count: guestCount }) : '', requestCount > 0 ? t(requestCount === 1 ? 'share.requests_one' : 'share.requests_other', { count: requestCount }) : ''].filter(Boolean).join(', ')}
        title={blocked && share?.text ? share.text : t('share.share')}
        disabled={opening}
        onpointerdown={(e) => (shareTouch = e.pointerType === 'touch' || e.pointerType === 'pen')}
        onclick={toggleShare}
      >
        {@render chipBody('share', t('share.share'))}
        {#if guestCount > 0}
          <span class="pill">{compact ? guestCount : t(guestCount === 1 ? 'share.guests_one' : 'share.guests_other', { count: guestCount })}</span>
        {/if}
        {#if requestCount > 0}
          <span class="pill ask">{compact ? requestCount : t(requestCount === 1 ? 'share.requests_one' : 'share.requests_other', { count: requestCount })}</span>
        {/if}
      </button>
      {#if menu === 'share'}
        <div class="menu share" role="dialog" aria-label={t('share.title', { name: computerName })}>
          <SharePanel
            {share}
            name={computerName}
            {relay}
            {copied}
            {acting}
            {guestMeta}
            {requestMeta}
            on={{ copy: copyLink, accept, refuse, setRole, kick, guestsSpeak, newCode, stop: stopSharing }}
          />
          {#if shownError}<p class="note refusal" role="alert">{shownError}</p>{/if}
        </div>
      {/if}
    </div>
    <!-- Prêt de l'ordinateur : « Prêter l'ordinateur… », présenté comme « Partager », sa pastille de demandes dans le bouton. -->
    <div class="anchor">
      <button
        class="chip"
        class:on={!!lend?.code}
        class:open={menu === 'lend'}
        class:inert={lendBlocked}
        aria-haspopup="dialog"
        aria-expanded={menu === 'lend'}
        aria-disabled={lendBlocked}
        aria-label={[t('lend.lend'), lendRequests > 0 ? t(lendRequests === 1 ? 'share.requests_one' : 'share.requests_other', { count: lendRequests }) : ''].filter(Boolean).join(', ')}
        title={lendBlocked && lendText ? lendText : t('lend.lend')}
        onpointerdown={(e) => (lendTouch = e.pointerType === 'touch' || e.pointerType === 'pen')}
        onclick={toggleLend}
      >
        {@render chipBody('key', t('lend.lend'))}
        {#if lendRequests > 0}
          <span class="pill ask">{compact ? lendRequests : t(lendRequests === 1 ? 'share.requests_one' : 'share.requests_other', { count: lendRequests })}</span>
        {/if}
      </button>
      {#if menu === 'lend'}
        <div class="menu share lend" role="dialog" aria-label={t('lend.panel_title', { name: computerName })}>
          <LendPanelView
            {lend}
            name={computerName}
            text={lendText}
            {slotAsked}
            acting={lendActing}
            relay={lendRelay.value}
            copied={lendCopied}
            bind:duration={lendDuration}
            bind:steam={lendSteam}
            {trustOnce}
            warning={lendWarning}
            requestMeta={lendRequestMeta}
            on={{ answer, copy: copyLendLink, cancelCode, createCode }}
          />
          {#if lendError && lendError !== lendText}<p class="note refusal" role="alert">{lendError}</p>{/if}
        </div>
      {/if}
    </div>
    {@render recordButton()}
    {@render relayChip()}
    {#if !column}
      <span class="sep"></span>
      {@render statsButton()}
    {/if}
    <span class="sep"></span>
    <!-- Profil : son icône et son nom, même en barre étroite. -->
    <div class="anchor">
      <button class="chip" class:open={menu === 'profile'} aria-haspopup="menu" aria-expanded={menu === 'profile'} aria-label={t('bar.labelled', { name: t('bar.profile'), value: profileName })} title={t('bar.profile_help')} onclick={() => toggle('profile')}>
        {@render chipBody(profileIcon, profileName, true, true)}
      </button>
      {#if menu === 'profile'}
        <div class="menu" role="menu" use:menuKeys={closeMenu} aria-label={t('bar.profile')}>
          {#each profiles as p (p.id)}
            <button role="menuitemradio" aria-checked={p.id === profile} onclick={() => pickProfile(p.id)}>
              <span class="tick">{#if p.id === profile}<Icon name="check" size={14} stroke={2.2} />{/if}</span>
              <span class="name">{p.name}</span><span class="hint">{p.hint}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
    {@render hdrChip()}
    {@render slot('keep_sound', soundChip)}
    {@render slot('mic', micChip)}
    {@render slot('camera', cameraChip)}
    {@render slot('mouse', mouseChip)}
    {@render slot('keys', keysChip)}
    {@render slot('clipboard', clipboardChip)}
    <span class="sep"></span>
    {@render slot('shortcuts', shortcutsButton)}
    {@render slot('fullscreen', fullscreenButton)}
    <button class="quit" aria-label={t('bar.disconnect')} title={t('bar.disconnect') + t('bar.disconnect_shortcut')} onclick={() => command('disconnect')}>
      <Icon name="power" size={16} stroke={1.9} /><span class="qtext">{t('bar.disconnect')}</span>
    </button>
  {/if}
</div>
{#if menu === 'shortcuts' && sheet}
  <!-- La liste des raccourcis, centrée sur l'image (la fenêtre de la barre la couvre) ; un clic à côté la ferme. -->
  <div class="shortcutlayer">
    <ShortcutsPanel {sheet} shortcut={shortcutTexts?.shortcut} onclose={closeShortcuts} />
  </div>
{/if}
{/if}

<style>
  /* La liste des raccourcis : au milieu de la fenêtre, qui couvre l'image ; sous la barre, sans la toucher. */
  .shortcutlayer {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 72px 16px;
    pointer-events: none;
    animation: sheet-fade 0.16s var(--ease-out);
  }

  .shortcutlayer > :global(*) {
    pointer-events: auto;
  }

  /* Barre d'une partie pilotée par la manette : la liste passe sous son bandeau. */
  .bar.padmode ~ .shortcutlayer {
    padding-top: 132px;
  }

  :global(html.bar #app) {
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 6px;
  }

  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    width: max-content;
    height: 52px;
    padding: 0 8px 0 14px;
    border: 1px solid rgb(43 55 66 / 0.9);
    border-radius: 14px;
    background: rgb(9 13 18 / 0.9);
    box-shadow: 0 16px 40px rgb(0 0 0 / 0.5);
    white-space: nowrap;
    animation: drop 0.25s var(--ease-out);
  }

  /* Le nom de l'ordinateur, à côté du symbole. */
  .title {
    max-width: 240px;
    padding: 0 8px 0 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  /* Une puce : icône, libellé, ▾ (SessionChrome.swift, `chip`). */
  .chip {
    position: relative;
    height: 34px;
    padding: 0 10px;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border: 1px solid transparent;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    font-size: 13px;
  }

  .compact .chip {
    padding: 0 8px;
  }

  /* Barre serrée, par crans (`tight`) : elle ne tenait toujours pas, « Plus » plein. */
  .t1 .spark,
  .t2 .pyro .ctext,
  .t2 .still.rec .ctext,
  .t3 .qtext,
  .t5 .chip :global(.ctext):not(.time),
  .t6 .ctext.time {
    display: none;
  }

  .t3 .quit {
    padding: 0 10px;
  }

  .t4 .title {
    max-width: 120px;
  }

  .t4 .left {
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bar.t6 {
    gap: 2px;
    padding: 0 6px 0 8px;
  }

  .t6 .title {
    max-width: 96px;
    padding: 0 4px;
  }

  .t6 .chip {
    padding: 0 5px;
  }

  .t6 .chip .pill {
    padding: 0 6px;
  }

  .t6 .sep {
    display: none;
  }

  .ctext {
    color: var(--muted);
  }

  button.chip:hover,
  .chip.open {
    background: rgb(255 255 255 / 0.07);
  }

  /* Allumée : partage ouvert, code de prêt, « Garder le son ». */
  .chip.on,
  .chip.on:hover {
    background: var(--signal-soft);
    border-color: var(--signal);
  }

  .chip.on :global(svg),
  .chip.play :global(svg),
  .chip.relay :global(svg) {
    color: var(--signal);
  }

  /* PyroWave en Wi-Fi ou par le relais : ambre. */
  .chip.pyro {
    background: rgb(245 184 65 / 0.12);
    box-shadow: inset 0 0 0 1px rgb(245 184 65 / 0.4);
  }

  .chip.pyro :global(svg),
  .chip.pyro .ctext {
    color: var(--warn);
  }

  /* Le bandeau de PyroWave : titre, texte, « Passer en HEVC », croix. */
  .capsule.banner {
    min-height: 44px;
    border-color: rgb(245 184 65 / 0.55);
  }

  .capsule.banner :global(svg) {
    color: var(--warn);
  }

  .capsule.banner strong {
    flex: none;
    color: var(--text);
    font-weight: 600;
  }

  .capsule.banner .switch {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 7px;
    background: rgb(109 91 255 / 0.25);
    box-shadow: inset 0 0 0 1px rgb(154 140 255 / 0.55);
    color: #fff;
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }

  .capsule.banner .switch:hover {
    background: rgb(109 91 255 / 0.4);
  }

  .capsule.banner .x {
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
  }

  .capsule.banner .x:hover {
    color: var(--text);
  }

  .chip.relay.tcp :global(svg),
  .chip.relay.tcp .ctext {
    color: var(--warn);
  }

  /* Enregistrement : le rond plein de « Enregistrer », et la pastille rouge (--kn-bad de brand/v2) pendant. */
  .recdot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: currentColor;
  }

  .chip.rec,
  button.chip.rec:hover {
    background: rgb(255 107 107 / 0.16);
    border-color: rgb(255 107 107 / 0.6);
  }

  button.chip.rec:hover {
    background: rgb(255 107 107 / 0.26);
  }

  .chip.rec .recdot {
    background: var(--bad);
  }

  .chip.rec .ctext {
    color: var(--bad-text);
    font-variant-numeric: tabular-nums;
  }

  /* Le rond bat doucement, une fois par seconde ; fixe quand Windows demande moins d'animations. */
  .recdot.beat {
    animation: beat 1s ease-in-out infinite;
  }

  @keyframes beat {
    50% {
      opacity: 0.35;
      transform: scale(0.8);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .recdot.beat {
      animation: none;
    }
  }

  /* Une pastille sans action (son, presse-papiers, rôle, relais). */
  .chip.still {
    cursor: default;
  }

  .chip.dim,
  .chip.inert,
  .chip.inert:hover {
    opacity: 0.45;
    background: none;
  }

  /* Mesure en direct : chiffres allumés, comme sur Mac. */
  .lit {
    color: #c9c1ff;
    text-shadow:
      0 0 5px rgb(154 140 255 / 0.9),
      0 0 12px rgb(109 91 255 / 0.7);
  }

  .fps {
    font-size: 13px;
    color: var(--muted);
  }

  /* La capsule d'un avis bref, seule en haut de l'image. */
  .capsule {
    margin-top: 16px;
    max-width: calc(var(--room) - 16px);
    min-height: 38px;
    padding: 4px 14px;
    display: inline-flex;
    align-items: center;
    gap: 10px;
    border: 1px solid rgb(43 55 66 / 0.9);
    border-radius: 10px;
    background: rgb(9 13 18 / 0.9);
    box-shadow: 0 16px 40px rgb(0 0 0 / 0.5);
    color: var(--muted);
    font: inherit;
    font-size: 12.5px;
    line-height: 1.25;
    animation: drop 0.25s var(--ease-out);
  }

  .capsule :global(svg),
  .capsule button,
  .capsule.choice .open {
    flex: none;
    white-space: nowrap;
  }

  .capsule :global(svg) {
    color: var(--signal);
  }

  .capsule.choice {
    cursor: pointer;
  }

  .capsule.choice:hover {
    color: var(--text);
    border-color: var(--signal);
  }

  /* « Ouvrir les Réglages » dans l'avis de la caméra refusée. */
  .capsule.choice .open {
    color: var(--signal);
    font-weight: 600;
  }

  @keyframes drop {
    from {
      transform: translateY(-10px);
      opacity: 0;
    }
  }

  /* Barre pilotée par la manette : l'anneau sur l'élément choisi, le bandeau sous la barre. */
  .bar.padmode {
    position: relative;
  }

  .ring {
    box-shadow: 0 0 0 2px var(--signal), 0 0 14px rgb(109 91 255 / 0.55) !important;
  }

  /* Le bandeau sous la barre : un menu ouvert passe dessous. */
  .bar.padmode .menu {
    top: calc(100% + 22px + var(--banner, 40px));
  }

  .stats {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border: 1px solid transparent;
    border-radius: 9px;
    background: none;
    color: inherit;
    text-align: left;
  }

  .stats:hover {
    background: rgb(255 255 255 / 0.06);
  }

  .stats.open {
    background: var(--signal-soft);
    border-color: var(--signal);
  }

  /* « Statistiques » : sous les mesures, aligné sur leur bord gauche. */
  .menu.statspanel {
    left: -8px;
    transform: none;
    width: 392px;
    padding: 18px;
    white-space: normal;
    max-height: calc(100vh - 90px);
    overflow-y: auto;
  }

  .lat {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    padding: 0 4px;
    font-size: 15px;
  }

  .sep {
    width: 1px;
    height: 24px;
    background: var(--line-2);
  }

  .info {
    font-size: 11px;
    color: var(--faint);
  }

  .icon {
    width: 38px;
    height: 34px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .icon:hover {
    background: rgb(255 255 255 / 0.06);
    color: var(--text);
  }

  /* « Raccourcis » pendant que sa liste est ouverte. */
  .icon.open {
    background: rgb(255 255 255 / 0.07);
    color: var(--text);
  }

  .anchor {
    position: relative;
  }

  .caret {
    font-size: 10px;
    color: var(--muted);
  }

  .menu {
    position: absolute;
    top: calc(100% + 12px);
    left: 50%;
    transform: translateX(-50%);
    min-width: 250px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    border: 1px solid rgb(43 55 66 / 0.9);
    border-radius: 12px;
    background: rgb(9 13 18 / 0.96);
    box-shadow: 0 16px 40px rgb(0 0 0 / 0.5);
    animation: drop 0.18s var(--ease-out);
  }

  .menu button {
    display: grid;
    grid-template-columns: 18px auto 1fr;
    align-items: center;
    gap: 8px;
    padding: 9px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--text);
    text-align: left;
    font-size: 13px;
  }

  .menu.keys button {
    grid-template-columns: auto 1fr;
  }

  .menu button:hover {
    background: rgb(255 255 255 / 0.07);
  }

  .tick {
    color: var(--signal);
    display: flex;
  }

  .hint {
    justify-self: end;
    padding-left: 14px;
    font-size: 12px;
    color: var(--muted);
  }

  .menu.keys .hint {
    font-family: var(--mono);
    font-size: 11px;
  }

  /* Ordinateurs : à gauche de la barre, le menu s'aligne sur son bouton. */
  .menu.computers {
    left: -8px;
    transform: none;
    width: max-content;
    min-width: 300px;
    max-width: 480px;
  }

  .menu.computers .name {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .menu button.inert {
    color: var(--ghost);
    cursor: default;
  }

  .menu button.inert:hover {
    background: none;
  }

  /* Point de couleur de l'état, comme dans le menu de l'icône (couleurs d'état de brand/v2). */
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 4px;
    background: var(--ghost);
  }

  .dot.ok {
    background: var(--ok);
  }

  .dot.bad {
    background: var(--bad);
  }

  .dot.warn {
    background: var(--warn);
  }

  .note {
    margin: 4px 10px 6px;
    font-size: 12px;
    line-height: 1.4;
    color: var(--warn);
    white-space: normal;
  }

  .note.refusal {
    color: var(--bad-text);
  }

  /* Les statistiques et, à leur place pour quelques secondes, l'avis d'un changement de rôle. */
  .slot {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: center;
    min-width: 0;
  }

  .slot > * {
    grid-area: 1 / 1;
  }

  .stats.hidden {
    visibility: hidden;
  }

  .notice {
    padding: 0 8px;
    font-size: 14px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    animation: drop 0.25s var(--ease-out);
  }

  /* « Qualité de l'image » de l'invité : le menu s'aligne sur sa puce, avec son titre. */
  .menu.quality {
    left: 0;
    transform: none;
    min-width: 260px;
  }

  .menu-title {
    padding: 6px 10px 8px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--faint);
  }

  /* « Stylet » dans le menu « Souris » : un trait, son titre et le raccourci, ses deux choix. */
  .menu-sep {
    height: 1px;
    margin: 6px 4px;
    background: rgb(43 55 66 / 0.9);
  }

  .pen-title {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }

  .pen-title .hint {
    text-transform: none;
    letter-spacing: 0;
    font-family: var(--mono);
    font-size: 11px;
  }

  .pen-choices {
    display: flex;
    flex-direction: column;
  }

  /* Pastilles dans le bouton « Partager » ou « Prêter l'ordinateur… » : « 2 invités », « 1 demande ». */
  .pill {
    height: 20px;
    padding: 0 8px;
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--signal);
    border-radius: 999px;
    background: var(--signal-soft);
    color: var(--text);
    font-size: 11.5px;
    font-weight: 600;
  }

  /* « 1 demande » : à attendre de l'hôte, pleine. */
  .pill.ask {
    border-color: transparent;
    background: var(--signal-strong);
  }

  .spin {
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 8px;
    vertical-align: -2px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, currentColor 20%, transparent);
    border-top-color: var(--signal, currentColor);
    animation: spin 0.8s linear infinite;
  }

  .spin.big {
    width: 32px;
    height: 32px;
    margin: 0;
    border-width: 3px;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 2.4s;
    }
  }

  .copied {
    font-size: 12px;
    color: var(--ok);
  }

  /* « Se déconnecter », « Quitter le partage », « Rendre l'ordinateur » : en rouge, avec leur icône. */
  .quit {
    height: 36px;
    padding: 0 14px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border: 1px solid rgb(255 107 107 / 0.4);
    border-radius: 9px;
    background: rgb(255 107 107 / 0.14);
    color: #ff8a8a;
    font-size: 13px;
    font-weight: 600;
  }

  .quit:hover {
    background: rgb(255 107 107 / 0.22);
  }

  /* L'ami : « Se déconnecter » (on peut revenir) reste discret à côté de « Rendre l'ordinateur ». */
  .quit.soft {
    border-color: var(--line-2);
    background: rgb(255 255 255 / 0.06);
    color: var(--muted);
  }

  .quit.soft:hover {
    color: var(--text);
    background: rgb(255 255 255 / 0.06);
  }

  /* Prêt de l'ordinateur : le temps restant de l'ami, et le panneau de l'hôte (les styles du partage, en plus). */
  .left {
    padding: 0 6px;
    font-size: 13px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .left.soon {
    color: var(--warn);
  }

  /* Panneau de l'hôte : à gauche de la barre, aligné sur son bouton, comme « Ordinateurs ». */
  .menu.share {
    left: -8px;
    transform: none;
    width: 400px;
    padding: 16px;
    gap: 12px;
    white-space: normal;
    /* Un petit écran : le panneau défile dans la fenêtre de la barre (qui ne dépasse pas l'écran). */
    max-height: calc(100vh - 90px);
    overflow-y: auto;
  }

  .menu.giveback {
    right: 0;
    left: auto;
    transform: none;
    width: 320px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .menu.giveback .confirm {
    margin: 0;
    font-size: 14px;
    white-space: normal;
  }

  .menu.giveback .foot {
    display: flex;
    gap: 8px;
  }

  .menu.giveback button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: auto;
    height: 36px;
    padding: 0 14px;
    border-radius: 8px;
  }

  .menu.giveback .danger-solid {
    background: var(--bad);
    color: #fff;
    font-weight: 600;
  }
  /* La caméra part : rouge, avec un point (docs/link-ui.md, « Caméra de l'appareil »). */
  .chip.live { color: #ff6b6b; }
  .chip .dot { width: 7px; height: 7px; border-radius: 50%; background: #ff6b6b; margin-right: 2px; }
  /* Le libellé de « Raccourcis » et de « Plein écran » : en colonne seulement (la barre en haut n'a que l'icône). */
  .clabel {
    display: none;
  }

  /*
    La barre en colonne, ouverte par le « Bouton flottant » (docs/link-ui.md, « Bouton flottant », « Clic ») : une
    ligne par élément, icône puis libellé, ▸ quand elle ouvre un menu ; l'ordinateur (avec le symbole) en tête, puis
    les mesures sur deux lignes ; les traits deviennent des séparateurs ; « Se déconnecter » en dernier. Largeur de
    sa plus longue ligne, de 220 à 320 points ; posée par l'app à côté du bouton (`--colx`, `--coly`), défile si
    l'image est moins haute qu'elle (`--colh`). Pas d'animation de `transform` : ses menus sont posés en `fixed`.
  */
  .bar.column {
    position: fixed;
    left: var(--colx);
    top: var(--coly);
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    align-content: start;
    gap: 2px 0;
    width: max-content;
    min-width: 220px;
    max-width: 320px;
    height: auto;
    max-height: var(--colh);
    padding: 8px;
    overflow-x: hidden;
    overflow-y: auto;
    border-radius: 14px;
    animation: column-in 0.16s var(--ease-out);
  }

  @keyframes column-in {
    from {
      opacity: 0;
    }
  }

  .bar.column > :global(*) {
    grid-column: 1 / -1;
    min-width: 0;
  }

  /* Le symbole et le nom de l'ordinateur sur la première ligne. */
  .bar.column > :global(:first-child) {
    grid-column: 1;
    margin: 0 2px 0 6px;
  }

  .bar.column > .title {
    grid-column: 2;
    max-width: none;
    padding: 8px 6px;
  }

  .bar.column .left {
    padding: 0 10px 4px;
  }

  .bar.column .anchor,
  .bar.column .slot {
    width: 100%;
  }

  .bar.column .chip,
  .bar.column .icon,
  .bar.column .quit,
  .bar.column .stats {
    width: 100%;
    height: auto;
    min-height: 34px;
    padding: 6px 10px;
    display: flex;
    justify-content: flex-start;
    gap: 10px;
    border-radius: 8px;
    text-align: left;
  }

  .bar.column .chip :global(svg),
  .bar.column .icon :global(svg),
  .bar.column .quit :global(svg) {
    flex: none;
  }

  .bar.column .ctext,
  .bar.column .qtext {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bar.column .clabel {
    display: inline;
  }

  .bar.column .icon {
    font-size: 13px;
  }

  .bar.column .pill {
    flex: none;
  }

  /* ▸ : la ligne ouvre un menu, à côté d'elle. */
  .bar.column .caret {
    margin-left: auto;
    padding-left: 8px;
    font-size: 0;
  }

  .bar.column .caret::after {
    content: '▸';
    font-size: 11px;
  }

  /* Les mesures : la latence et sa courbe, puis le format. */
  .bar.column .stats {
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
  }

  .bar.column .lat {
    padding: 0;
  }

  .bar.column .info {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bar.column .sep {
    width: auto;
    height: 1px;
    margin: 5px 4px;
  }

  .bar.column .quit {
    margin-top: 2px;
  }

  /* Ses menus : posés par `besideRow`, à côté de leur ligne, dans l'image (la fenêtre le temps du menu). */
  .bar.column .menu {
    position: fixed;
    right: auto;
    transform: none;
    max-width: calc(100vw - 12px);
    overflow-y: auto;
    animation: column-in 0.14s var(--ease-out);
  }
</style>
