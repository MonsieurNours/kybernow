<!--
  L'app : accueil, ajout, réglages, passage vers la session. Les consoles PlayStation (docs/link-ui.md
  « Consoles PlayStation ») : leur état (`ps_state`, événement `ps-state`), leur association
  (PairSheet), leurs réglages (ConsoleSettings) et leur partie, ouverte comme une session d'ordinateur.

  Comptes KyberNow (docs/link-ui.md « Comptes KyberNow ») : les comptes connectés (`account_list`,
  événement `accounts`), la connexion par la page du relais dans le navigateur (`account_sign_in`,
  « Connexion au compte… » jusqu'à l'événement `account-sign-in` : l'avis « Connecté à {compte}. ») ;
  leurs ordinateurs arrivent avec les autres (`computers`), avec leur pastille d'origine. Une session
  d'appareil fermée ailleurs : l'avis « Ce compte a été déconnecté de cet appareil : reconnectez-vous. »
  (événement `account-signed-out`). Avec un compte, le bouton du compte de la barre de titre montre son nom et son menu
  (docs/relais-prive-et-sso.md, 4) : « Changer de compte » (`account_switch` : déconnecté sans confirmation, puis la
  connexion sur le même relais, « Connexion au compte… » par l'événement `account-signing-in`, aussi quand le menu de
  l'icône le demande), « Gérer le compte », « Se déconnecter » (confirmé dans le menu ; depuis le menu de l'icône,
  l'action `account_sign_out` ouvre ce menu sur la confirmation).

  Mise à jour des Stations (docs/link-ui.md) : au premier lancement après une mise à jour de l'app, l'avis
  « … a aussi une mise à jour » (StationNotice, `take_station_notice` après l'événement `station-notice`), montré
  seulement sur l'accueil, hors session : il attend la fin d'une session ouverte au lancement.

  Accueil et compte KyberNow (docs/link-ui.md) : l'accueil en trois écrans au premier lancement (Welcome,
  `welcome_state`, « Revoir l'accueil » dans les réglages de l'app), fermé par un compte connecté ; sans compte, le
  bouton « Connecter un compte » de la barre de titre, la carte du compte, le bandeau après un appairage
  (`welcome_paired_hint`) et « Hors de chez vous ? » (AwayPrompt, `welcome_away_hint`) quand « Réessayer » ou
  « Se connecter » laisse hors ligne un ordinateur appairé que le relais ne tient pas.
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { Button, theme, Notice, type NoticeText } from '$cristal'
  import { load, tx } from '$cristal/texts'
  import { Block } from '$cristal/block'
  import { surfaces } from '$cristal/lib/layer'
  import { editable } from './lib/nomenu'
  import { EDGE_MOVE, edgePlace } from '../../../../brand/v3/produits/web/plongee.js'
  import Caption from './cristal/Caption.svelte'
  import Connecting from './cristal/Connecting.svelte'
  import { Dive } from './cristal/dive.svelte'
  import { Opening } from './cristal/opening.svelte'
  import End from './cristal/End.svelte'
  import HomeScreen from './cristal/HomeScreen.svelte'
  import Journey, { type Page, type PageAction } from './cristal/Journey.svelte'
  import { fly } from './cristal/flight'
  import { blockAt, layoutOf, type Kind } from './cristal/layout'
  import { tintOf } from './cristal/tints.svelte'
  import { available } from './cristal/available.svelte'
  import { loans } from './cristal/loans.svelte'
  import { listenTitles, titles, type Title } from './cristal/titles.svelte'
  import type { Choice as PaletteChoice } from './settings/Palette.svelte'
  import { applyLang } from './lib/lang'
  import { look } from './journey/look.svelte'
  import type { Start } from './journey/Add.svelte'
  import type { AccountSignIn, AccountView, Action, AppInfo, Battery, BorrowOutcome, Candidate, Chosen, Computer, ConnectInfo, Settings as ComputerSettings, Found, Friend, LendEnd, LendInvite, LendSheetKind, LoanReady, NearAnswer, NearAside, NearAsk, NearView, Phase, ScreensEvent, ShareJoined, Snapshot, StationRestarting, Summary, ThisPc, Update, WatchWords } from './lib/api'
  import { sounds, type Sound } from './lib/sounds'
  import type { PsFound, PsState, StationNotice as StationNoticeData } from './lib/api'
  import type { WelcomeView } from './lib/api'
  import { guestComputer, invoke, sameComputer, isConsoleId, listen, psStatusText, stationBannerFor, values, watchRight } from './lib/api'
  import { i18n, t } from './lib/i18n/index.svelte'

  let computers = $state<Computer[]>([])
  let discovered = $state<Found[]>([])
  let thisPc = $state<ThisPc | null>(null)
  // Une carte qui ne sait pas agrandir : ni réglage, ni réponse de la recherche.
  $effect(() => {
    if (thisPc) available.sharpUpscale = thisPc.upscale !== false
  })
  let selectedId = $state<string | null>(read('kybernow.selected'))
  let settingsId = $state<string | null>(null)
  /** Rubrique des réglages ouverte par une notification ou le menu de l'icône (`station`). */
  let settingsRubric = $state<string | null>(null)
  /** « Ajouter un ordinateur » : la liste, un ordinateur trouvé, ou l'accès à reprendre d'un ordinateur connu. */
  let adding = $state<Start | null>(null)
  /**
   * Le passage de la première session (l'accueil coupé en deux), gardé ouvert pendant toute la
   * session. `restarting` : dernier recours de la connexion, la Station redémarre ; `many` :
   * plusieurs écrans. Les sessions suivantes (plusieurs ordinateurs) ont leur propre fenêtre de
   * connexion, sans passage sur l'accueil.
   */
  let passage = $state<{
    id: string
    phase: Phase['phase']
    opening: boolean
    closing: boolean
    restarting: boolean
    many: boolean
    guest?: ShareJoined
    /** Session d'emprunt (prêt de l'ordinateur) : « Ordinateur de {hôte} », « Préparation de l'ordinateur ». */
    borrow?: { title: string; fingerprint: string | null }
    /** L'emprunt lui-même (la Station passe en mode console) : rien à annuler encore. */
    borrowing?: boolean
    /** Partie sur une console PlayStation : son nom ; `wakes` : « Réveil de la console » en première étape. */
    console?: { name: string; wakes: boolean }
    /** La session d'un autre appareil vient ici : la demande qui l'apporte. */
    coming?: string
    /** Ce PC devient un écran de cet ordinateur. */
    display?: { ask: string; name: string; image: string | null }
  } | null>(null)
  /** Écran en plus : la demande à montrer, et les ordinateurs à qui proposer ce PC. */
  let near = $state<NearView>({ ask: null, computers: [], waits: null })
  let nearAsk = $state<NearAsk | null>(null)
  let offering = $state(false)
  /** Le bord par où l'image entre ; le bloc s'y tient jusqu'à ce qu'il soit refermé. */
  let edge = $state<'left' | 'right' | null>(null)
  /** L'image de cet écran, à la place de celle de l'ordinateur. */
  let edgeImage = $state<string | null>(null)
  /** Les consoles PlayStation : comptes, consoles gardées, consoles qui répondent. */
  let ps = $state<PsState>({ accounts: [], consoles: [], found: [], searched: false })
  /** Les réglages d'une console (à la place de l'accueil, comme ceux d'un ordinateur). */
  let consoleSettingsId = $state<string | null>(null)
  /** La feuille de l'association : une console (`found`), ou un compte seul (« Ajouter un compte », `found` nul). */
  let pairing = $state<{ found: PsFound | null } | null>(null)
  /** « Réessayer » d'une console hors ligne en cours. */
  let psSearching = $state(false)
  /** Comptes et consoles : la liste, l'envoi à un appareil, ou l'attente d'un envoi. */
  let shelf = $state<'list' | 'send' | 'receive' | null>(null)
  /** La page de la connexion à un compte, le temps que le navigateur réponde ; `done` : le compte arrivé. */
  let accountPage = $state<{ relay: string; done: string | null } | null>(null)
  /** Les ordinateurs empruntés (« Ordinateur de {hôte} »), à part des ordinateurs appairés. */
  let friends = $state<Friend[]>([])
  /** Une feuille du prêt côté ami : lien d'invitation, mot de passe, attente de l'hôte, carte de fin. */
  let lendSheet = $state<LendSheetKind | null>(null)
  /**
   * « Rejoindre avec un code » (KyberNow Share) : l'écran du code et du prénom. `code` et `link` :
   * ceux d'un lien `kybernow://join?…`, déjà remplis. Un partage rejoint ouvre une session d'invité
   * (passage ou fenêtre, comme un ordinateur) sans rien ajouter à la liste des ordinateurs.
   */
  let joining = $state<{ code: string; link: string | null } | null>(null)
  /**
   * « Rejoindre avec un code » est tombé sur un code d'invitation (docs/invitations.md) : la feuille « Ajouter
   * {ordinateur} » et son mot de passe. L'ordinateur ajouté est sélectionné sur l'accueil, avec l'avis
   * « {ordinateur} est ajouté. ».
   */
  let inviting = $state<{ ticket: number; computer: string } | null>(null)
  /** Les ordinateurs en session, dans l'ordre d'ouverture (plusieurs ordinateurs, quatre au plus). */
  let sessions = $state<string[]>([])
  let version = $state('')
  let error = $state<string | null>(null)
  let appSheet = $state(false)
  /** Réglages de l'app ouverts par « Rechercher des mises à jour » (menu de l'icône). */
  let appCheck = $state(false)
  let update = $state<Update | null>(null)
  let progress = $state<number | null>(null)
  /** « Version {v} disponible » : la fenêtre qui dit ce qu'elle apporte. */
  let appUpdate = $state(false)
  /** Un avis de l'app : il reste jusqu'à « OK », réglages ouverts compris. */
  let notice = $state<string | null>(null)
  /** « Sur batterie » des réglages de l'app : l'écran que l'accueil annonce en dépend. */
  let battery = $state<Battery>('alleger')
  /** « Réessayer » en cours (accueil). */
  let retrying = $state<string | null>(null)
  /** Les comptes KyberNow connectés sur ce PC (réglages de l'app, pastilles d'origine). */
  let accounts = $state<AccountView[]>([])
  /** « Connexion au compte… » : la page du relais est ouverte dans le navigateur, l'app attend son retour. */
  let signingIn = $state(false)
  /** Le refus de la dernière connexion à un compte, montré aussi dans les réglages de l'app. */
  let signInError = $state<string | null>(null)
  /** Le menu du bouton du compte (avec un compte), ouvert ; `confirm` : « Se déconnecter » à confirmer pour ce compte. */
  let accountMenu = $state<{ confirm: string | null } | null>(null)
  /** Une déconnexion demandée depuis ce menu, en cours (8 s au plus). */
  let signingOut = $state<string | null>(null)
  /** L'incitation au compte : accueil du premier lancement, carte du compte (`welcome_state`). */
  let welcome = $state<WelcomeView | null>(null)
  /** L'accueil en trois écrans est ouvert (premier lancement, ou « Revoir l'accueil »). */
  let welcomeOpen = $state(false)
  /** L'ordinateur dont le bandeau « après un appairage » se montre (sans compte). */
  let pairedHint = $state<string | null>(null)
  /** L'ordinateur qui vient d'être ajouté : son bandeau attend que celui de la mise à jour de sa Station soit parti. */
  let pairedPending = $state<string | null>(null)
  /** « Hors de chez vous ? » : l'ordinateur appairé absent de ce réseau. */
  let awayPrompt = $state<{ id: string; name: string } | null>(null)
  /** L'avis après une mise à jour de l'app : les Stations à mettre à jour aussi. */
  let stationNotice = $state<StationNoticeData | null>(null)
  /** Profil Auto : l'ordinateur dont le panneau du test est ouvert. */
  let autotestId = $state<string | null>(null)
  /** Les réglages de l'app : la rubrique à ouvrir. */
  let appRubric = $state<string | null>(null)
  /** Les pages des réglages et leurs textes : lus à la première ouverture, l'accueil ne les porte pas. */
  let pages = $state.raw<typeof import('./settings') | null>(null)
  let asked = false
  /** Ctrl+K, sur l'accueil et à la fin d'une session. */
  let palette = $state(false)
  $effect(() => {
    if (!(settingsId || appSheet || autotestId || palette) || asked) return
    asked = true
    void Promise.all([import('./settings'), load(['settings', 'admin'], i18n.lang === 'en' ? 'en' : 'fr')]).then(([m]) => (pages = m), (e) => ((asked = false), console.error(e)))
  })

  /** Les parcours et leurs textes (`journey/index.ts`), lus au premier besoin. */
  let steps = $state.raw<typeof import('./journey') | null>(null)
  let stepsAsked = false
  $effect(() => {
    if (!(adding || joining || inviting || lendSheet || asking || pairing || shelf || accountPage || welcomeOpen || awayPrompt || stationNotice || appUpdate || consoleSettingsId || near.computers.length || near.ask) || stepsAsked) return
    stepsAsked = true
    void Promise.all([import('./journey'), load(['settings'], i18n.lang === 'en' ? 'en' : 'fr')]).then(([m]) => (steps = m), (e) => ((stepsAsked = false), console.error(e)))
  })
  /** Le prêt à l'accueil : ses mots se lisent dès qu'un ordinateur est prêté, ou qu'on emprunte celui d'un ami. */
  let lendWords = $state(false)
  $effect(() => {
    if (lendWords || !(friends.length || computers.some((c) => c.lend || c.lend_ask))) return
    void load(['settings'], i18n.lang === 'en' ? 'en' : 'fr').then(() => (lendWords = true), console.error)
  })
  $effect(() => {
    const now = $state.snapshot(computers) as Computer[]
    const open = [...sessions]
    untrack(() => loans.watch(now, open))
  })
  /** Quelqu'un attend une réponse de l'hôte : la question se pose à l'accueil, une fois ; en session, la barre la pose. */
  let answered = $state<string[]>([])
  const askKey = (c: Computer) => `${c.id} ${c.lend_ask!.id ?? ''} ${c.lend_ask!.ends}`
  const asking = $derived(passage ? null : (computers.find((c) => c.lend_ask && !sessions.includes(c.id) && !answered.includes(askKey(c))) ?? null))
  // ── Les sons (docs/sons.md) ──────────────────────────────────────────────
  /** Seulement ici : dès qu'une autre session est ouverte, la page se tait. */
  sounds.free = (mine) => sessions.every((s) => s === mine)
  function heard(sound: Sound, mine = passage?.id) {
    void sounds.play(sound, mine)
  }
  /** Passage, une fois par connexion. Sans dernière image, le bloc ne s'ouvre pas : il part quand la vidéo arrive. Micro
   *  gardé allumé pour cet ordinateur : rien, il l'entendrait. */
  let passed: typeof passage = null
  function passes() {
    if (!passage || passed === passage) return
    passed = passage
    if (!computers.find((c) => c.id === passage?.id)?.settings.microphone) heard('pass')
  }
  const askedNow = $derived(asking ? askKey(asking) : (nearAsk?.id ?? null))
  /** Un champ a le clavier. */
  let typing = $state(false)
  // Un champ qui disparaît avec le clavier ne le dit pas toujours : tant qu'on saisit, la page qui change le relit.
  $effect(() => {
    if (!typing) return
    const seen = new MutationObserver(() => (typing = editable(document.activeElement)))
    seen.observe(document.body, { childList: true, subtree: true })
    return () => seen.disconnect()
  })
  /** Les menus, les feuilles et les questions ouverts. */
  let layers = $state(0)
  onMount(() => surfaces((n) => (layers = n)))
  /** Une page à la place de l'accueil. */
  const onPage = $derived(!!(adding || joining || accountPage || (welcomeOpen && !passage) || (lendSheet && lendSheet.kind !== 'invite' && lendSheet.kind !== 'password')))
  /** On saisit, une question est posée, le test Auto tourne, on se propose ou on attend un écran : une demande attend. */
  const occupied = $derived(typing || layers > 0 || offering || near.waits !== null || onPage || !!(asking || inviting || lendSheet || pairing || shelf || autotestId || palette))
  /** Une demande d'écran : à l'accueil seulement ; pendant une session, elle se pose sur son image. */
  $effect(() => {
    if (near.ask && !nearAsk && !occupied && !passage && sessions.length === 0) nearAsk = near.ask
  })
  $effect(() => {
    if (askedNow) untrack(() => heard('knock'))
  })
  /** Ceux qu'on réveille : leur réponse, ou leur silence une fois l'attente passée. « Ne plus attendre » ne dit rien. */
  let woken = new Set<string>()
  $effect(() => {
    const now = [...computers.map((c) => ({ id: c.id, waking: !!c.waking, on: !!c.online, silent: !!c.wake_note })), ...ps.consoles.map((c) => ({ id: c.id, waking: !!c.waking, on: !['standby', 'offline'].includes(c.status), silent: false }))]
    untrack(() => {
      for (const c of now) if (woken.has(c.id) && !c.waking && (c.on || c.silent)) heard(c.on ? 'lamp' : 'snag')
    })
    woken = new Set(now.filter((c) => c.waking).map((c) => c.id))
  })
  /** Ce PC devient un écran : ce qu'on saisissait reste, et se retrouve après ; le reste se ferme. */
  let kept = $state(false)
  $effect(() => {
    if (kept && !passage && !['connecting', 'session'].includes(dive.scene)) kept = false
  })
  function makeWay() {
    offering = false
    kept = onPage
    if (onPage || inviting || pairing || lendSheet || (typing && !palette)) return void (palette = false)
    closePages()
    settingsId = consoleSettingsId = null
  }
  /** Ce qui était ouvert se ferme : une demande vient d'ailleurs. */
  function closePages() {
    adding = joining = inviting = pairing = shelf = null
    appSheet = false
    palette = false
    if (accountPage && !accountPage.done) cancelSignIn()
    accountPage = null
    if (lendSheet?.kind !== 'waiting') lendSheet = null
  }

  // MARK: - La page : le bloc, l'accueil, la connexion, la fin

  /** Une connexion qui n'a pas abouti, ou une session qui s'est arrêtée : la page dit pourquoi (`problem`). */
  type Failed = { id: string; name: string; reason: string; shown: boolean; phase: Phase['phase']; cause?: string | null; /** Sa raison se lit telle quelle (invité, ami, console). */ said?: boolean; /** Qui partageait. */ host?: string; /** Fermée faute d'activité : la phrase du cœur, et « Revenir ». */ idle?: { text: string; come_back: string | null }; /** Partie sur un autre appareil, ou jamais venue ici : ni panne ni refus. */ aside?: NearAside }

  /** Le dernier échec : ce PC est sur un autre réseau que l'ordinateur. */
  let elsewhere = $state(false)

  const dive = new Dive()
  /** Les textes d'une lecture qui dure, lus seulement dans ce cas. */
  let slowWords = $state(false)
  $effect(() => {
    if (launch.reading && !slowWords) void load(['linkos'], i18n.lang === 'en' ? 'en' : 'fr').then(() => (slowWords = true), console.error)
  })
  const launch = new Opening(import.meta.env.DEV && new URLSearchParams(location.search).has('vitrine'))
  let width = $state(window.innerWidth)
  let height = $state(window.innerHeight)
  const layout = $derived(layoutOf(width, height))
  /** Un échec ou une session coupée : la page à côté du bloc à demi éteint. */
  let failed = $state<Failed | null>(null)
  /** La connexion en cours est partie d'une telle page : elle en garde la mise en page. */
  let journey = $state(false)
  /** La session finie : de quoi se reconnecter, et ce qu'on en dit. */
  let ended = $state<{ id: string; again: boolean; text?: string } | null>(null)
  /** Un mot bref en bas (une version installée, un ordinateur rendu…). */
  let brief = $state<NoticeText | null>(null)
  $effect(() => {
    if (!notice || dive.scene === 'session') return
    brief = { text: notice, ok: t('common.ok') }
    notice = null
  })
  /** Le texte de l'accueil joue son arrivée quand l'ordinateur change, pas à chaque nouvelle. */
  let fresh = $state(false)
  let page: HTMLElement | undefined = $state()

  // Les étapes suivent ce que le cœur annonce (`passage`) ; un appel par changement.
  const stages = { preparing: 'preparing', connecting: 'connecting', first_images: 'first_images', reconnecting: 'connecting', streaming: 'first_images', ending: 'first_images', ended: 'first_images' } as const
  $effect(() => {
    const p = passage
    const on = !!p && !p.opening && !p.closing
    untrack(() => {
      if (on && dive.scene !== 'connecting') {
        failed = null
        ended = null
        fresh = false
        sounds.ready()
        dive.connect(p.console ? (p.console.wakes ? 'asleep' : 'console') : 'computer')
      } else if (!p && dive.scene === 'connecting') dive.cancel()
    })
  })
  $effect(() => {
    const p = passage
    if (!p || p.opening || p.closing) return
    const stage = p.restarting ? 'restarting' : stages[p.phase]
    untrack(() => dive.at(stage))
  })
  dive.onenter = () => {
    if (passage) invoke('session_reveal', { id: passage.id }).catch(() => {})
  }

  // Une page en remplace une autre : le focus va à sa commande principale, s'il n'est pas déjà ailleurs.
  $effect(() => {
    void [dive.scene, failed, ended, onPage]
    tick().then(() => {
      if (document.activeElement === document.body && !settingsId && !consoleSettingsId) page?.querySelector<HTMLElement>(':is(.acts, .connecting) button:not([disabled])')?.focus({ preventScroll: true })
    })
  })
  const cancel = () => passage && !passage.borrowing && invoke('session_command', { id: passage.id, command: 'disconnect' })
  function shortcut(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'k' || !available.palette) return
    e.preventDefault()
    // Une question en cours, une feuille, des réglages : la recherche attend.
    if (palette) palette = false
    else if (!away && !welcomeOpen && !adding && !joining && !inviting && !lendSheet && !pairing && !autotestId && (dive.scene === 'home' || dive.scene === 'end') && !document.querySelector('.surface')) palette = true
  }
  function found(c: PaletteChoice) {
    palette = false
    if (c.do === 'computer') {
      const x = computers.find((y) => y.id === c.id)
      if (!x) return
      select(c.id)
      if (c.act === 'show') void show(c.id)
      else if (c.act === 'connect') void connect(c.id)
      else if (c.act === 'watch') void watch(c.id)
      else if (c.act === 'wake') void ((x.wake?.length ?? 0) > 0 ? wake(c.id) : retry(c.id))
    } else if (c.do === 'friend') {
      const f = friends.find((y) => y.id === c.id)
      if (!f) return
      select(c.id)
      if (c.borrow) void borrow({ friend: f.id }, f.owner, f.state === 'busy')
    } else if (c.do === 'console') {
      select(c.id)
      play(c.id)
    } else if (c.do === 'title') {
      select(c.id)
      openTitle(c.id, c.title, c.art)
    } else if (c.do === 'setting') {
      if (c.app) {
        appCheck = false
        appRubric = c.at
        appSheet = true
      } else if (selected ?? computers[0]) {
        settingsRubric = c.at
        settingsId = (selected ?? computers[0]).id
      }
    } else if (c.id === 'installer') {
      adding = { kind: 'list' }
    } else if (c.id === 'rejoindre') void join()
    else if (c.id === 'ecran') offering = true
    else if (c.id === 'reglagesapp') {
      appRubric = null
      appSheet = true
    } else if (c.id === 'compte') {
      if (accounts.length) accountMenu = { confirm: null }
      else void connectAccount()
    }
  }
  function escape(e: KeyboardEvent) {
    shortcut(e)
    if (e.key !== 'Escape' || dive.scene !== 'connecting') return
    // Une page gardée dessous ne doit pas le prendre aussi.
    e.preventDefault()
    cancel()
  }

  const goHome = () => {
    journey = false
    failed = null
    ended = null
    dive.scene = 'home'
    fresh = true
  }
  const back = (): PageAction => ({ label: tx('link', 'end.home'), run: goHome })

  /**
   * Pourquoi la connexion n'a pas abouti, et quoi faire (docs/link-ui.md ; maquettes « ajouter », x1 à x7). L'ordinateur
   * est interrogé juste après : ce qu'il répond, ou son silence, dit souvent la vraie raison, et la page le suit.
   */
  const problem = $derived.by((): Page | null => {
    if (!failed) return null
    const { id, reason: said, shown, phase, cause } = failed
    const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
    const e = (k: string) => tx('link', `errors.${k}`)
    // Le nom technique que le cœur met entre parenthèses reste au journal.
    const reason = said.replace(/\s*\([A-Za-z]+\)\.?$/, '').replace(/^./, (x) => x.toUpperCase())
    const c = computers.find((x) => x.id === id)
    const name = c?.name ?? failed.name
    const again: PageAction = { label: f(shown ? 'sessionStopped.resume' : 'common.tryAgain'), main: true, run: () => reconnect(id) }
    const journal = () => void invoke('share_log').catch(() => {})
    const page = (title: string, lead: string, actions: PageAction[], more: Partial<Page> = {}): Page => ({ name, dot: 'alert', title, lead, actions, ...more })
    // Personne n'a bougé : ni panne ni refus. La page attend qu'on revienne.
    if (failed.idle) {
      const again = !c ? () => (goHome(), (joining = rejoin ?? { code: '', link: null })) : watchRight(c)?.only ? () => (goHome(), watch(id)) : () => reconnect(id)
      const comeBack = failed.idle.come_back
      return { name, dot: 'off', title: failed.idle.text.replace(/\.$/, ''), actions: [...(comeBack ? [{ label: comeBack, main: true, run: again }] : []), { ...back(), main: !comeBack }] }
    }
    if (failed.aside) {
      // Elle a pu passer depuis chez un troisième appareil. Plus personne en session là-bas, ou jamais venue : il n'y a qu'à reprendre la main.
      const there = failed.aside.to !== null ? near.there?.find((x) => x.id === id) : undefined
      const first: PageAction = there ? { label: there.bring, main: true, run: () => (goHome(), void bring(id)) } : { label: tx('session', 'openElsewhere.takeBackControl'), main: true, run: () => reconnect(id) }
      return { name, dot: 'off', title: failed.aside.to !== null && there?.name ? tx('session', 'continueOn.theSessionContinuesOn', { n: there.name }) : failed.aside.title, lead: failed.aside.text, actions: [first, back()] }
    }
    // Le partage est fini, ou continue sans vous : la page dit qui.
    if (cause === 'share_stopped' && failed.host) return page(f('shareStopped.stoppedSharing', { personne: failed.host }), f('shareStopped.askThemForANew'), [{ label: f('join.joinWithACode'), main: true, run: () => (goHome(), void join()) }, back()], { dot: 'off' })
    if (cause === 'share_removed' && failed.host) return page(f('removedFromShare.removedYouFromTheShare', { personne: failed.host }), f('removedFromShare.theShareGoesOnWithout'), [{ ...back(), main: true }], { dot: 'off' })
    // Un invité, un ami, une console : la raison telle quelle.
    if (failed.said) return page(shown ? f('sessionStopped.theSessionStopped') : t('app.connection_failed'), reason, isConsoleId(id) ? [again, back()] : [{ ...back(), main: true }])
    if (cause === 'remote_off') return page(e('remoteOff.title'), e('remoteOff.text'), [{ ...back(), main: true }])
    if (shown) return page(f('sessionStopped.theSessionStopped'), reason, [again, back()], { journal })
    if (!navigator.onLine) return page(e('network.title'), e('network.text'), [{ ...again, label: e('network.action') }, back()])
    // Ajouté par un code, l'ordinateur a créé un accès pour cet appareil : refusé, c'est qu'on le lui a retiré.
    if (c?.problem === 'password_refused' && c.by_code) return page(e('revoked.title'), e('revoked.text'), [{ label: f('passwordChanged.askForAccessWithA'), main: true, run: () => (goHome(), repair(c)) }, back()])
    if (c?.online === false && elsewhere && accounts.length === 0) return page(e('away.title'), e('away.text'), [{ label: e('away.action'), main: true, run: () => (goHome(), void connectAccount()) }, back()])
    if (c?.online === false && (c.wake?.length ?? 0) > 0) return page(e('asleep.title'), e('asleep.text'), [{ label: f('asleep.wake'), icon: 'power', main: true, run: () => (goHome(), wake(id)) }, back()])
    if (c?.online === false) return page(e('silent.title'), f('noAnswer.hasntSentAnythingBackFor', { n: name }), [again, back()], { checks: [f('noAnswer.itsOnAndSignedIn'), f('noAnswer.theStationIconIsNext'), f('noAnswer.thisDeviceAndTheComputer')], journal })
    if (phase === 'first_images' || phase === 'streaming') return page(f('noPicture.thePictureIsntComingThrough'), reason, [again, back()], { checks: [f('noPicture.restartTheComputerIfYoure'), f('noPicture.checkThatItsGraphicsDriver')], journal })
    // Une raison que les maquettes ne nomment pas : le texte du cœur, sous un titre qui n'accuse personne.
    return page(t('app.connection_failed'), reason, [again, back()], { journal })
  })

  // Mot de passe changé, Station réinstallée : la page qui le dit est aussi celle qui le règle.
  $effect(() => {
    const c = failed && !failed.said && !failed.shown ? computers.find((x) => x.id === failed!.id) : null
    if (!c || (c.problem === 'password_refused' && c.by_code) || !c.problem) return
    untrack(() => (goHome(), repair(c)))
  })

  /** Mot de passe refusé, accès retiré, Station réinstallée : on redonne un accès à cet appareil, sur le même ordinateur. */
  function repair(c: Computer) {
    settingsId = null
    if (c.problem === 'password_refused' && c.by_code) adding = { kind: 'found', found: { id: c.id, name: c.name, host: c.host, port: c.port, fingerprint: c.fingerprint } }
    else adding = { kind: c.problem === 'reinstalled' ? 'reinstalled' : 'password', computer: c }
  }

  function reconnect(id: string) {
    journey = !!failed
    failed = null
    ended = null
    if (isConsoleId(id)) play(id)
    else if (computers.some((c) => c.id === id)) connect(id)
    else goHome()
  }

  /**
   * La fin de la session du passage. L'app a déjà mis l'accueil derrière la fenêtre de la session et donné la nouvelle
   * dernière image ; `session_dismiss` ferme cette fenêtre une fois l'image peinte ici.
   */
  async function finish(id: string, shown: boolean, next: { failed?: Failed; text?: string; again?: boolean; quiet?: boolean; image?: string | null }) {
    const mine = passage
    sounds.ready()
    const image = next.image ?? computers.find((c) => c.id === id)?.preview ?? null
    const land = await dive.leave(next.quiet || next.failed ? 'home' : shown ? 'end' : 'home', image, shown)
    await invoke('session_dismiss', { id }).catch(() => {})
    // Une connexion est repartie pendant que l'image rentrait dans le bloc : la page est à elle.
    if (passage !== mine) return
    failed = next.failed ?? null
    if (failed && !failed.said) {
      void invoke('poll_now', { id }).catch(() => {})
      elsewhere = false
      if (accounts.length === 0) void invoke<boolean>('on_other_network', { id }).then((yes) => failed?.id === id && (elsewhere = yes), () => {})
    }
    ended = !next.failed && !next.quiet && shown ? { id, again: next.again !== false, text: next.text } : null
    passage = null
    fresh = !shown
    land()
    // Une session coupée par une panne ne rentre pas en silence : l'accroc prend la place du retour.
    if (next.failed && !next.failed.idle && !next.failed.aside) heard('snag', id)
    else if (shown || next.failed?.aside) heard('back', id)
  }

  // Une session se cache derrière l'accueil rappelé par l'icône : il se montre tel quel.
  function recalled() {
    if (dive.scene === 'session' && sessions.length > 0) dive.home()
  }

  function read(k: string) {
    try {
      return localStorage.getItem(k)
    } catch {
      return null
    }
  }

  /** La console choisie sur l'accueil ; sans ordinateur ni ordinateur d'ami, la première. */
  const selectedConsole = $derived(
    ps.consoles.find((c) => c.id === selectedId) ?? (computers.length === 0 && friends.length === 0 ? (ps.consoles[0] ?? null) : null),
  )
  /** L'ordinateur d'un ami choisi sur l'accueil (prêt de l'ordinateur). */
  const selectedFriend = $derived(selectedConsole ? null : (friends.find((f) => f.id === selectedId) ?? (computers.length === 0 ? (friends[0] ?? null) : null)))
  const selected = $derived(selectedFriend || selectedConsole ? null : (computers.find((c) => c.id === selectedId) ?? computers[0] ?? null))
  /** Les listes d'ordinateurs : chez vous, puis chaque équipe d'un compte KyberNow. */
  const lists = $derived.by(() => {
    const teams = new Map<string, string>()
    for (const c of computers) if (c.account?.owner.kind === 'organization') teams.set(c.account.owner.id, c.account.owner.name)
    return [{ value: 'home', label: t('home.at_home') }, ...[...teams].map(([value, label]) => ({ value, label }))]
  })
  const list = $derived(selected?.account?.owner.kind === 'organization' ? selected.account.owner.id : 'home')
  /** Un ordinateur de la liste montrée. */
  const mineNow = (c: Computer) => (c.account?.owner.kind === 'organization' ? c.account.owner.id : 'home') === list
  function pickList(v: string) {
    const first = computers.find((c) => (c.account?.owner.kind === 'organization' ? c.account.owner.id : 'home') === v)
    if (first) select(first.id)
  }
  /** Les jeux et les apps de l'ordinateur choisi : le bloc leur laisse la place, connexion et fin comprises. */
  const rowShown = $derived(available.titles && !!selected && !selectedConsole && !selectedFriend && titles.of(selected.id).shelf !== 'hidden' && ((!selected.lend && !(lendWords && loans.shows(selected))) || titles.of(selected.id).shelf === 'ready'))
  /** Où se tient le bloc. */
  /** Un parcours donne son bloc ; sans lui, celui de l'accueil. */
  const stele = $derived(!!selectedConsole && !look.now)
  /** L'image derrière la page. L'ordinateur d'un ami ou d'un partage n'en laisse pas : jamais celle d'un autre à sa place. */
  const behind = $derived(import.meta.env.DEV && look.fake ? look.fake : edgeImage ? edgeImage : look.now ? look.now.picture : failed && !computers.some((c) => c.id === failed!.id) ? null : (selected?.preview ?? null))
  const pictured = $derived(!!behind)
  /** Les Stations du réseau, sans celles déjà là. */
  const strangers = $derived(discovered.filter((x) => !computers.some((c) => sameComputer(c, x))))
  let ready = $state(false)
  $effect(() => {
    const l = look.now
    if (!ready || dive.scene === 'connecting' || dive.scene === 'session') return
    untrack(() => {
      dive.view?.block.beam(l?.beam ?? 0, 420)
      dive.view?.block.ajar(l?.ajar ?? 0, 520)
    })
  })
  const kind = $derived<Kind>(look.now ? look.now.at : selectedConsole ? 'console' : problem || (journey && dive.scene === 'connecting') || (!selected && !selectedFriend) ? 'journey' : selectedFriend || (lendWords && loans.shows(selected) && !rowShown) ? 'loan' : rowShown ? 'titles' : 'alone')
  /** Le titre choisi, tant que sa session n'est pas à l'écran. */
  let opening = $state<{ id: string; title: Title } | null>(null)
  const openingOf = $derived(opening && passage?.id === opening.id ? opening.title : null)
  /** Le titre choisi pendant que son ordinateur était éteint : il s'ouvre quand il répond, dans les deux minutes que
   *  dure son réveil. Après, ou « Ne plus attendre », rien ne s'ouvre plus de soi-même. */
  let planned = $state<{ id: string; title: Title } | null>(null)
  const PLANNED_FOR = 120_000
  $effect(() => {
    if (!planned) return
    const timer = setTimeout(() => (planned = null), PLANNED_FOR)
    return () => clearTimeout(timer)
  })
  // Partie ailleurs entre-temps (réglages, ajout, feuille) : rien ne s'ouvre par-dessus.
  $effect(() => {
    if (planned && (away || onPage || lendSheet || inviting)) planned = null
  })
  /** Où se servir de ce PC comme écran : la liste montrée, ses éteints compris ; aucun n'y sait le faire, tous ceux qui savent. */
  const displayable = $derived.by(() => {
    const able = (c: Computer) => near.computers.includes(c.id)
    const shown = computers.filter((c) => mineNow(c) && (able(c) || c.online === false))
    return shown.some(able) ? shown : computers.filter(able)
  })
  let land = () => {}
  /** Le temps que met le bloc à se refermer (docs/plongee.md). */
  const CLOSES = 640
  function openTitle(id: string, title: Title, art: Element | null) {
    const c = computers.find((x) => x.id === id)
    if (!c || (c.lend && c.online !== false) || !titles.of(id).can_launch) return
    if (c.online === false) {
      planned = { id, title }
      if ((c.wake?.length ?? 0) > 0 && !c.waking) void wake(id)
      else if (!c.waking) void retry(id)
      return
    }
    if (page && !sessions.includes(id)) land = fly(art, blockAt(layout, kind), page)
    void connect(id, title)
  }
  $effect(() => {
    const p = planned
    const c = p && computers.find((x) => x.id === p.id)
    if (!p || !c?.online || passage || sessions.length > 0) return
    planned = null
    // Prêté entre-temps : ouvrir le reprendrait à la personne.
    if (!c.lend) void connect(p.id, p.title)
  })
  const consoleSettingsFor = $derived(ps.consoles.find((c) => c.id === consoleSettingsId) ?? null)
  const settingsFor = $derived(pages ? (computers.find((c) => c.id === settingsId) ?? null) : null)
  const appOpen = $derived(appSheet && !!pages)
  /** Ce PC devient un écran pendant une saisie dans les réglages : ils attendent dessous, sans cacher les étapes. */
  const under = $derived(!!passage?.display)
  /** Une page de réglages couvre l'accueil. */
  const away = $derived(!under && (!!settingsFor || appOpen || !!consoleSettingsFor))
  function leaveSettings() {
    settingsId = null
    tick().then(() => page?.querySelector<HTMLElement>('.acts button:not([disabled])')?.focus({ preventScroll: true }))
  }
  /** Ce que le passage montre : l'ordinateur, ou « Invité sur {nom} » pour une session d'invité. */
  const passageFor = $derived(
    computers.find((c) => c.id === passage?.id) ??
      (passage?.guest
        ? guestComputer(passage.guest)
        : passage?.borrow
          ? guestComputer(passage.borrow)
          : passage?.display
            ? { name: passage.display.name, preview: null, fingerprint: null }
          : passage?.console
            ? // La signature d'une console vient de son nom (comme sur Mac).
              { name: passage.console.name, preview: null, fingerprint: passage.console.name }
            : null),
  )

  function select(id: string) {
    fresh = selectedId !== id
    journey = false
    selectedId = id
    planned = null
    error = null
    failed = null
    ended = null
    try {
      localStorage.setItem('kybernow.selected', id)
    } catch {}
  }

  onMount(() => {
    const off = [
      listen<Computer[]>('computers', (c) => (computers = c)),
      listenTitles(),
      listen<Friend[]>('lend-friends', (f) => (friends = f)),
      listen<Found[]>('discovered', (d) => (discovered = d)),
      listen<ThisPc>('this-pc', (p) => (thisPc = p)),
      // Demande d'une autre ouverture, gardée par l'app jusqu'à ce qu'on la prenne.
      listen<null>('action-ready', () => invoke<Action | null>('take_action').then((a) => a && handle(a))),
      // L'avis après une mise à jour de l'app, prêt une fois les Stations vérifiées.
      listen<null>('station-notice', takeStationNotice),
      listen<Update | null>('update', (u) => (update = u)),
      listen<string[]>('sessions', (s) => (sessions = s)),
      listen<PsState>('ps-state', (s) => (ps = s)),
      listen<string>('lang', (l) => applyLang(l)),
      listen<NearView>('near', (v) => (near = v)),
      // L'écran se prépare : le bloc va au bord qui touche l'ordinateur, les étapes commencent.
      listen<{ id: string; ask: string; computer: string; name: string; place: 'left' | 'right'; moves?: boolean }>('near-open', (o) => {
        makeWay()
        select(o.computer)
        edgeImage = null
        // La session d'un autre appareil : une connexion ordinaire, rien de plus à l'écran.
        if (o.moves) {
          journey = false
          return void (passage = { id: o.id, phase: 'preparing', opening: false, closing: false, restarting: false, many: false, coming: o.ask })
        }
        edge = o.place === 'left' ? 'right' : 'left'
        passage = { id: o.id, phase: 'preparing', opening: false, closing: false, restarting: false, many: false, display: { ask: o.ask, name: o.name, image: null } }
      }),
      // `ask` : la demande qui n'aboutit pas ; l'écran d'une autre, en route, continue.
      listen<{ id: string; ask: string | null; computer?: string; text: string | null; aside?: NearAside | null }>('near-failed', ({ ask, computer, text, aside }) => {
        if (ask !== null && (passage?.display?.ask === ask || passage?.coming === ask) && !passage.opening) passage = null
        if (aside && computer && !passage) {
          select(computer)
          failed = { id: computer, name: '', reason: '', shown: false, phase: 'preparing', said: true, aside }
          heard('back', computer)
        }
        if (!passage) edge = null
        if (text) brief = { text, icon: 'non' }
      }),
      // « Toujours accepter » : dit quand l'ordinateur l'a gardé lui aussi.
      listen<string>('near-kept', (name) => (brief = { text: tx('link', 'titles.request.acquis', { n: name }) })),
      listen<string>('near-picture', (url) => void (passage?.display && (passage.display.image = url))),
      listen<number>('update-progress', (p) => (progress = p)),
      listen<AccountView[]>('accounts', (a) => {
        accounts = a
        refreshWelcome()
      }),
      listen<AccountSignIn>('account-sign-in', (r) => {
        signingIn = false
        if (r.kind === 'signed_in') {
          signInError = null
          // Connecté depuis l'accueil du premier lancement : l'écran 3 est passé, les ordinateurs du compte arrivent.
          if (welcomeOpen) finishWelcome()
          pairedHint = null
          awayPrompt = null
          if (accountPage) accountPage = { ...accountPage, done: r.account }
          else notice = t('account.signed_in', { account: r.account })
        } else if (r.kind === 'failed') {
          signInError = r.message
          if (!accountPage && !welcomeOpen) error = r.message
        } else accountPage = null
      }),
      // La session de l'appareil a été fermée ailleurs (page du compte, nouveau mot de passe) : ses ordinateurs sont partis.
      listen<string>('account-signed-out', (m) => (notice = m)),
      // « Changer de compte » (bouton du compte ou menu de l'icône) : la page du relais est ouverte.
      listen<null>('account-signing-in', () => {
        signInError = null
        signingIn = true
      }),
      listen<Phase>('session-status', (p) => {
        if (!passage || passage.id !== p.id) return
        // « La Station redémarre… » jusqu'à l'étape suivante (voir StationRestarting).
        passage.restarting = false
        // Une console qui dort : son réveil d'abord (« Réveil de la console »).
        if (passage.console && p.phase === 'preparing') passage.console.wakes = true
        // Connectée mais sans image encore : le passage attend la première,
        // il ne s'ouvre pas sur du noir.
        passage.phase = p.phase === 'streaming' && !passage.opening ? 'first_images' : p.phase
      }),
      listen<StationRestarting>('session-station-restarting', ({ id }) => {
        if (passage && passage.id === id) passage.restarting = true
      }),
      // Les écrans de la session : « Préparation des écrans » avec plusieurs.
      listen<ScreensEvent>('session-screens', ({ id, screens }) => {
        if (passage && passage.id === id) passage.many = screens > 1
      }),
      // La connexion reprend en session (écrans de ce PC ou profil changés) : ses étapes
      // reviennent sur l'écran principal, l'accueil les montre de nouveau.
      listen<ScreensEvent>('session-replan', ({ id, screens }) => {
        if (!passage || passage.id !== id) return
        passage.restarting = false
        passage.closing = false
        passage.opening = false
        passage.phase = 'preparing'
        passage.many = screens > 1
      }),
      listen<null>('home-front', recalled),
      listen<null>('hush', () => sounds.cut()),
      // La première image est prête, sa fenêtre encore voilée : on entre dans la dernière image.
      listen<string>('session-picture', (id) => {
        if (!passage || passage.id !== id) return
        const url = passage.display?.image
        if (!url) return dive.picture()
        // L'image de cet écran d'abord : le bloc s'ouvre sur elle, jamais sur une ancienne.
        edgeImage = url
        void Promise.race([dive.view?.picture(url), new Promise((ok) => setTimeout(ok, 250))]).then(() => passage?.id === id && dive.picture())
      }),
      listen<string>('session-shown', (id) => {
        if (!passage || passage.id !== id) return
        passage.opening = true
        dive.entered()
      }),
      listen<{ id: string; summary: Summary; lend?: LendEnd | null; lent?: boolean; resume?: boolean; aside?: NearAside | null; near?: { text: string; image: string | null; failed: boolean } | null }>('session-ended', ({ id, summary, lend, lent, resume, aside, near: display }) => {
        // Une session d'emprunt : sa carte de fin (texte du prêt, ou « Revenir » pendant 15 min) ;
        // l'ordinateur rendu aussi. Rendu faute d'activité : la page de fin le dit.
        if (lend && !summary.idle) lendSheet = { kind: 'end', end: lend }
        // Seulement la session du passage : une session suivante montre son échec dans
        // sa propre fenêtre de connexion, ou par une notification.
        if (!passage || passage.id !== id) return void (resume && connect(id))
        const shown = passage.opening
        // Ce PC n'est plus un écran : le bloc se referme au même bord, puis rejoint l'accueil.
        if (passage.display) {
          edgeImage = display?.image ?? edgeImage
          void finish(id, shown, { quiet: true, image: edgeImage }).then(() => {
            if (display) brief = { text: display.text, icon: display.failed ? 'non' : undefined }
            setTimeout(() => passage || ((edge = null), (edgeImage = null)), matchMedia('(prefers-reduced-motion: reduce)').matches || !shown ? 0 : CLOSES)
          })
          return
        }
        const name = passageFor?.name ?? ''
        const phase = passage.phase
        const guest = !!(passage.guest || passage.borrow)
        // Un invité ou un ami : la raison du partage ou du prêt, telle quelle (« Léa a arrêté le partage. »).
        if (resume) finish(id, shown, { quiet: true }).then(() => connect(id))
        else if (aside) finish(id, shown, { failed: { id, name, reason: '', shown, phase, said: true, aside } })
        else if (summary.idle) finish(id, shown, { failed: { id, name, reason: '', shown, phase, said: true, idle: summary.idle } })
        // Prêté : l'accueil le dit, à la place de « Session finie ».
        else if (lend || lent) finish(id, shown, { quiet: true })
        // Ni panne ni « Se déconnecter » d'ici : la page dit pourquoi.
        else if (!summary.error) finish(id, shown, { again: !guest, text: summary.requested || guest || isConsoleId(id) ? undefined : tx('session', 'openElsewhere.anotherDeviceTookOverOr') })
        else finish(id, shown, { failed: { id, name, reason: summary.error, shown, phase, cause: summary.cause, host: passage.guest?.host, said: guest || isConsoleId(id) } })
      }),
    ]
    // L'état complet une fois les écoutes en place (rien ne passe entre deux).
    // Lectures indépendantes, en même temps ; une qui échoue (noté au journal
    // de la page) n'empêche ni les autres, ni le lien `kybernow://` reçu au
    // lancement (`take_action`), ni l'avis des Stations.
    const logged = (what: string) => (e: unknown) => console.error(`${what} :`, e)
    Promise.all(off).then(() =>
      Promise.allSettled([
        invoke<Snapshot>('snapshot').then((s) => {
          computers = s.computers
          discovered = s.discovered
          thisPc = s.this_pc ?? thisPc
          version = s.version
          sessions = s.sessions ?? []
        }, logged('snapshot')),
        invoke<Friend[]>('lend_friends').then((f) => (friends = f), logged('lend_friends')),
        invoke<PsState>('ps_state').then((s) => (ps = s), logged('ps_state')),
        invoke<NearView>('near_state').then((v) => (near = v ?? near), logged('near_state')),
        invoke<AccountView[]>('account_list').then((a) => (accounts = a), logged('account_list')),
        invoke<WelcomeView>('welcome_state').then((w) => {
          welcome = w
          if (w.show) welcomeOpen = true
        }, logged('welcome_state')),
        invoke<AppInfo>('app_info').then((i) => {
          update = i.update
          battery = i.battery ?? battery
          sounds.on = i.interface_sounds
          applyLang(i.lang)
        }, logged('app_info')),
      ])
        .then(() => invoke<Action | null>('take_action'))
        .then((a) => {
          // Un titre ou un raccourci : pas d'accueil, la connexion prend la suite.
          const start = a && ['connect', 'title', 'watch'].includes(a.kind) ? 'title' : computers.length || friends.length || ps.consoles.length ? 'normal' : 'first'
          void launch.begin(start, () => blockAt(layout, kind), selected?.online === false)
          if (a) void handle(a)
        })
        .catch(logged('take_action'))
        .finally(takeStationNotice),
    )
    return () => off.forEach((p) => p.then((f) => f()))
  })

  function takeStationNotice() {
    invoke<StationNoticeData | null>('take_station_notice')
      .then((n) => n && n.stations.length > 0 && (stationNotice = n))
      .catch(() => {})
  }

  /** Demande venue de l'extérieur : lien, barre des tâches, notification, menu de l'icône. */
  async function handle(a: Action) {
    // Une demande venue d'ailleurs (lien, menu de l'icône…) passe avant l'accueil du premier lancement, qui revient au
    // prochain lancement (il n'est pas marqué vu).
    if (a.kind !== 'updated' && a.kind !== 'show') welcomeOpen = false
    settingsId = null
    settingsRubric = null
    consoleSettingsId = null
    if (a.kind !== 'updated') closePages()
    if (a.kind === 'show') {
      if (computers.some((c) => c.id === a.id) || ps.consoles.some((c) => c.id === a.id)) select(a.id)
    } else if (a.kind === 'ps_settings') {
      // « Réglages de {nom} » depuis la barre d'une partie.
      if (!ps.consoles.some((c) => c.id === a.id)) return
      select(a.id)
      consoleSettingsId = a.id
    } else if (a.kind === 'add_console') {
      shelf = 'list'
    } else if (a.kind === 'settings') {
      if (!computers.some((c) => c.id === a.id)) return
      select(a.id)
      settingsRubric = a.rubric
      settingsId = a.id
    } else if (a.kind === 'app') {
      appCheck = a.check
      appRubric = null
      appSheet = true
    } else if (a.kind === 'autotest') {
      // Le panneau du test du profil Auto (menu de l'icône, ou demandé pendant la session).
      if (!computers.some((c) => c.id === a.id)) return
      select(a.id)
      autotestId = a.id
    } else if (a.kind === 'connect') {
      if (!computers.some((c) => c.id === a.id)) return
      select(a.id)
      connect(a.id)
    } else if (a.kind === 'title') {
      // Depuis l'icône : la session s'ouvre et lance le titre. Sa liste n'est peut-être pas encore lue.
      if (!computers.some((c) => c.id === a.id)) return
      select(a.id)
      if (!titles.of(a.id).titles.length) await titles.read(a.id)
      const title = titles.of(a.id).titles.find((x) => x.id === a.title)
      if (title) openTitle(a.id, title, null)
    } else if (a.kind === 'watch') {
      if (!computers.some((c) => c.id === a.id)) return
      select(a.id)
      watch(a.id)
    } else if (a.kind === 'add') {
      adding = { kind: 'list' }
    } else if (a.kind === 'join') {
      join(a.link)
    } else if (a.kind === 'borrow') {
      try {
        lendSheet = { kind: 'invite', link: a.link, invite: await invoke<LendInvite>('lend_invite', { link: a.link }) }
      } catch (e) {
        error = String(e)
      }
    } else if (a.kind === 'link') {
      try {
        const c = await invoke<Candidate>('parse_link', { link: a.link })
        // N'importe quelle page peut ouvrir ce lien : l'adresse se remplit, rien ne part, et l'empreinte sera celle de
        // l'ordinateur, à comparer dans Admin.
        adding = { kind: 'address', host: `${c.host.includes(':') ? `[${c.host}]` : c.host}:${c.port}` }
      } catch (e) {
        error = String(e)
      }
    } else if (a.kind === 'updated') {
      invoke<AppInfo>('app_info').then((i) => (notice = t('app.installed', { version: i.version })))
    } else if (a.kind === 'account_sign_out') {
      // « Se déconnecter » du menu de l'icône : la même confirmation que le bouton du compte, dans son menu.
      if (!accounts.some((x) => x.key === a.key)) return
      accountMenu = { confirm: a.key }
    }
  }

  /** « Ajouter cet écran » : l'attente se voit aussitôt (`near.waits`). */
  async function offer(id: string, place: 'left' | 'right') {
    await invoke('near_offer', { id, place }).catch((e) => (brief = { text: String(e), icon: 'non' }))
  }
  /** L'ordinateur, « Préparation de l'écran » et « Annuler », tant qu'on l'attend. */
  let waiting = $state<NoticeText | null>(null)
  $effect(() => {
    void i18n.lang
    waiting = near.waits === null ? null : { text: `${near.waits} · ${tx('link', 'connection.steps.display.text')}`, icon: 'ecranplus', ok: tx('link', 'titles.useAsDisplay.annuler'), key: near.rank }
  })
  /** « Reprendre ici » : l'appareil en session doit dire oui ; l'accueil montre l'attente. */
  async function bring(id: string) {
    await invoke('near_bring', { id }).catch((e) => (brief = { text: String(e), icon: 'non' }))
  }
  async function answerNear(a: NearAsk, answer: NearAnswer) {
    if (answer === 'no' || answer === 'never') brief = { text: tx('link', 'titles.request.refus'), icon: 'non' }
    await invoke('near_answer', { ask: a.id, answer }).catch((e) => (brief = { text: String(e), icon: 'non' }))
  }

  /** « Rejoindre avec un code », avec le code d'un lien (`kybernow://join?…`) s'il y en a un. */
  async function join(link: string | null = null) {
    error = null
    inviting = null
    if (!link) {
      joining = { code: '', link: null }
      return
    }
    try {
      joining = { code: await invoke<string>('share_link_code', { link }), link }
    } catch (e) {
      joining = null
      error = String(e)
    }
  }

  /**
   * Le partage est rejoint : sa session s'ouvre comme celle d'un ordinateur — la première avec le passage
   * de l'accueil (titré « Invité sur {nom} »), les suivantes dans une fenêtre avec leur propre fenêtre de
   * connexion. La fin se lit telle que le cœur la dit.
   */
  /** Le partage rejoint en dernier : « Revenir » le redemande. */
  let rejoin: { code: string; link: string | null } | null = null
  async function joined(j: ShareJoined, replacing: string | null = null) {
    if (joining) rejoin = joining
    joining = null
    error = null
    // `replacing` : le passage d'attente de « Regarder », que celui de la session remplace.
    const following = sessions.length > 0 || (passage !== null && passage.id !== replacing)
    const fresh = () => ({ id: j.id, phase: 'preparing' as const, opening: false, closing: false, restarting: false, many: false, guest: j })
    if (!following) passage = fresh()
    else if (replacing && passage?.id === replacing) passage = null
    const mine = following ? null : passage
    try {
      const started = await invoke<ConnectInfo>('share_connect', { id: j.id })
      if (started.windowed) {
        if (passage?.id === j.id && !passage.opening) passage = null
      } else if (!passage || passage !== mine || passage.closing) {
        passage = fresh()
      }
    } catch (e) {
      if (passage?.id === j.id && !passage.opening) passage = null
      error = String(e)
    }
  }

  // MARK: - Regarder (droit « Regarder » d'un compte KyberNow)

  /**
   * « Regarder » un ordinateur d'un compte : la Station fait entrer ce PC en spectateur (10 s au plus), puis la
   * session s'ouvre comme celle d'un invité, titrée « Regarder {nom} » (mot du cœur). Sans autre session, le
   * passage s'ouvre tout de suite, sans « Annuler » tant que la Station n'a pas répondu. Refus : le texte du cœur.
   */
  async function watch(id: string) {
    error = null
    const c = computers.find((x) => x.id === id)
    if (!c) return
    const pendingId = 'watch-preparing'
    if (sessions.length === 0 && passage === null) {
      const w = await invoke<WatchWords>('share_watch_words', { name: c.name }).catch(() => null)
      if (w && passage === null)
        passage = { id: pendingId, phase: 'preparing', opening: false, closing: false, restarting: false, many: false, guest: { id: pendingId, title: w.title, host: '', role: 'spectator', fingerprint: c.fingerprint }, borrowing: true }
    }
    try {
      await joined(await invoke<ShareJoined>('share_watch', { id }), pendingId)
    } catch (e) {
      if (passage?.id === pendingId) passage = null
      error = String(e)
    }
  }

  // MARK: - Prêt de l'ordinateur, côté ami

  /**
   * « Emprunter » (l'ordinateur d'un ami) ou la suite de « Rejoindre avec un code » (un code de prêt) : le passage
   * s'ouvre sur « Préparation de l'ordinateur » pendant que la Station passe en mode console (30 s au plus), sauf
   * ordinateur occupé (l'hôte doit accepter : « En attente de {hôte}… »). Pendant une autre session, la feuille
   * `preparing` montre les mêmes étapes jusqu'à la fenêtre de connexion. Sans mot de passe retenu, il est demandé.
   */
  /** La dernière demande d'emprunt : « Demander à nouveau ». */
  let lastBorrow: { source: Parameters<typeof borrow>[0]; host: string; busy: boolean } | null = null
  async function borrow(source: { friend?: string; ticket?: number; password?: string; remember?: boolean }, host: string, busy = false) {
    error = null
    lastBorrow = { source, host, busy }
    const friend = friends.find((f) => f.id === source.friend)
    if (friend && (friend.state === 'password' || friend.state === 'refused') && !source.password) {
      lendSheet = { kind: 'password', friend, refused: friend.state === 'refused' ? t('lend.refused_credentials') : undefined }
      return
    }
    lendSheet = null
    const following = sessions.length > 0 || passage !== null
    const pendingId = 'lend-preparing'
    if (!following && !busy)
      passage = { id: pendingId, phase: 'preparing', opening: false, closing: false, restarting: false, many: false, borrow: { title: host ? t('lend.computer_of', { host }) : '', fingerprint: null }, borrowing: true }
    else if (!busy) lendSheet = { kind: 'preparing', host }
    const preparing = lendSheet
    try {
      const r = await invoke<BorrowOutcome>('lend_borrow', { friend: source.friend ?? null, ticket: source.ticket ?? null, password: source.password ?? null, remember: source.remember ?? null })
      if (r.kind === 'ready') return loanReady(r)
      if (passage?.id === pendingId) passage = null
      lendSheet = { kind: 'waiting', wait: r.wait, host: r.host }
    } catch (e) {
      if (passage?.id === pendingId) passage = null
      if (preparing && lendSheet === preparing) lendSheet = null
      // Le mot de passe est refusé, donné à l'instant ou retenu : il se corrige dans sa fenêtre.
      if (friend && String(e) === t('lend.refused_credentials')) lendSheet = { kind: 'password', friend, refused: String(e) }
      else error = String(e)
    }
  }

  /** Le prêt est accordé : sa session s'ouvre comme celle d'un ordinateur (passage, ou fenêtre pendant une autre session). */
  async function loanReady(j: LoanReady) {
    lendSheet = null
    error = null
    const following = sessions.length > 0 || (passage !== null && passage.id !== 'lend-preparing')
    const fresh = () => ({ id: j.id, phase: 'preparing' as const, opening: false, closing: false, restarting: false, many: false, borrow: { title: j.title, fingerprint: j.fingerprint } })
    if (!following) passage = fresh()
    else if (passage?.id === 'lend-preparing') passage = null
    const mine = following ? null : passage
    try {
      const started = await invoke<ConnectInfo>('lend_connect', { id: j.id })
      if (started.windowed) {
        if (passage?.id === j.id && !passage.opening) passage = null
      } else if (!passage || passage !== mine || passage.closing) {
        passage = fresh()
      }
    } catch (e) {
      if (passage?.id === j.id && !passage.opening) passage = null
      error = String(e)
    }
  }

  /** « Revenir » (carte de fin) : la même demande, pendant 15 min. */
  async function comeBack() {
    const host = lendSheet?.kind === 'end' ? lendSheet.end.host : ''
    error = null
    // « Préparation » tant que la Station n'a pas répondu : aucune autre connexion ne part entre-temps.
    lendSheet = { kind: 'preparing', host }
    try {
      const r = await invoke<BorrowOutcome>('lend_come_back')
      if (r.kind === 'ready') loanReady(r)
      else lendSheet = { kind: 'waiting', wait: r.wait, host: r.host || host }
    } catch (e) {
      lendSheet = null
      error = String(e)
    }
  }

  /** « Retirer » l'ordinateur d'un ami de cet appareil. */
  async function removeFriend(id: string) {
    try {
      await invoke('lend_remove', { id })
      if (selectedId === id) selectedId = computers[0]?.id ?? null
    } catch (e) {
      error = String(e)
    }
  }

  /** « Reprendre l'ordinateur » (préavis de 2 min) ou « Reprendre tout de suite », depuis l'accueil de l'hôte. */
  async function takeBack(id: string, now: boolean) {
    error = null
    try {
      await invoke('lend_take_back', { id, now })
    } catch (e) {
      error = String(e)
    }
  }

  // MARK: - Accueil et compte KyberNow

  function refreshWelcome() {
    invoke<WelcomeView>('welcome_state')
      .then((w) => (welcome = w))
      .catch(() => {})
  }

  /** « Passer », « Plus tard », un compte connecté, « Ajouter » ou « Rejoindre avec un code » : l'accueil est vu. */
  function finishWelcome() {
    welcomeOpen = false
    invoke<WelcomeView>('welcome_done')
      .then((w) => (welcome = w))
      .catch(() => {})
  }

  /** « Créer un compte » (carte, « Hors de chez vous ? ») : la page d'inscription dans le navigateur, puis l'avis. */
  async function signUp() {
    error = null
    try {
      await invoke('welcome_sign_up')
      notice = t('welcome.sign_up_notice')
    } catch (e) {
      error = String(e)
    }
  }

  /**
   * « Dernier relais » (docs/relais-prive-et-sso.md, 5) : sans compte, le relais du dernier compte connecté sur ce PC
   * quand ce n'est pas share.kybernow.app (`welcome_state`, gardé dans `app.json`). « Connecter un compte » devient
   * alors « Se connecter à {relais} » partout (barre de titre, accueil sans ordinateur, carte, bandeaux, accueil du
   * premier lancement, « Hors de chez vous ? », réglages de l'app) et ouvre directement la page de ce relais ;
   * « Un autre relais… » reste dans les réglages de l'app.
   */
  const lastRelay = $derived(
    accounts.length === 0 && welcome?.last_relay ? { relay: welcome.last_relay, label: welcome.last_relay_label ?? welcome.last_relay } : null,
  )
  const signInLabel = $derived(lastRelay ? t('account.sign_in_to', { relay: lastRelay.label }) : null)

  /**
   * « Connecter un compte » (barre de titre, accueil, carte, bandeaux, « Hors de chez vous ? ») : le relais public, ou
   * le dernier relais (« Se connecter à {relais} »).
   */
  async function connectAccount() {
    awayPrompt = null
    const relay = lastRelay
    const e = await signIn(relay?.relay ?? null)
    if (e) error = e
    else if (!welcomeOpen) {
      closePages()
      accountPage = { relay: relay?.label ?? values.default_relay, done: null }
    }
  }

  async function closeCard() {
    try {
      welcome = await invoke<WelcomeView>('welcome_close_card')
    } catch {}
  }

  /** Un ordinateur ajouté (appairage, invitation) : le bandeau, une fois, sans compte (voir l'effet ci-dessous). */
  function pairedOnce(id: string) {
    if (accounts.length === 0) pairedPending = id
  }

  /**
   * Un seul bandeau à la fois sous la rangée « Se connecter » : la mise à jour de la Station passe d'abord. Le bandeau
   * après un appairage n'est demandé (et compté comme montré) que quand il peut vraiment se montrer : l'ordinateur
   * ajouté choisi sur l'accueil, sans bandeau de sa Station.
   */
  $effect(() => {
    const id = pairedPending
    if (!id || accounts.length > 0 || welcomeOpen || selected?.id !== id || stationBannerFor(selected, sessions)) return
    pairedPending = null
    invoke<boolean>('welcome_paired_hint', { id, stationBanner: false })
      .then((show) => show && (pairedHint = id))
      .catch(() => {})
  })

  /**
   * « Réessayer » ou « Se connecter » laisse hors ligne un ordinateur appairé que le relais ne tient pas (pas « Hors de
   * chez vous ») : « Hors de chez vous ? », une fois par jour au plus, sans compte.
   */
  function awayOnce(id: string) {
    const c = computers.find((x) => x.id === id)
    if (!c || c.online !== false || c.away || c.account || accounts.length > 0) return
    invoke<boolean>('welcome_away_hint', { id })
      .then((show) => show && (awayPrompt = { id, name: c.name }))
      .catch(() => {})
  }

  // MARK: - Comptes KyberNow

  /**
   * « Se connecter à un compte KyberNow » (accueil : le relais public) ou « Ajouter un compte » (le relais choisi) :
   * la page du relais s'ouvre dans le navigateur, « Connexion au compte… » jusqu'à son retour. Rend le refus (adresse du
   * relais illisible, navigateur qui ne s'ouvre pas), ou `null`.
   */
  async function signIn(relay: string | null = null): Promise<string | null> {
    error = null
    signInError = null
    try {
      await invoke('account_sign_in', { relay })
      signingIn = true
      return null
    } catch (e) {
      signingIn = false
      return String(e)
    }
  }

  /**
   * « Changer de compte » : déconnecté sans confirmation (l'action dit ce qu'elle fait), puis la connexion s'ouvre sur le
   * même relais (`account::sign_in_switching` : le relais propose d'abord « Utiliser un autre compte »).
   */
  async function switchAccount(key: string) {
    error = null
    signInError = null
    signingIn = true
    try {
      await invoke('account_switch', { key })
    } catch (e) {
      signingIn = false
      error = String(e)
    }
  }

  async function manageAccount(key: string) {
    error = null
    try {
      await invoke('account_manage', { key })
    } catch (e) {
      error = String(e)
    }
  }

  /** « Se déconnecter », confirmé dans le menu du bouton du compte. */
  async function signOutAccount(key: string) {
    signingOut = key
    try {
      await invoke('account_sign_out', { key })
    } finally {
      signingOut = null
    }
  }

  /** Le bouton du compte se montre sur l'accueil (pas sur l'accueil du premier lancement ni dans des réglages). */
  const accountButton = $derived(!welcomeOpen && !settingsFor && !consoleSettingsFor)
  // Plus de compte, ou plus de bouton : son menu se ferme.
  $effect(() => {
    if (accounts.length === 0 || !accountButton) accountMenu = null
  })

  /** « Annuler » pendant « Connexion au compte… » (la page fermée sans revenir). */
  function cancelSignIn() {
    signingIn = false
    invoke('account_sign_in_cancel').catch(() => {})
  }

  async function installUpdate() {
    progress = 0
    try {
      await invoke('install_update')
    } catch (e) {
      progress = null
      error = String(e)
    }
  }

  async function connect(id: string, title: Title | null = null) {
    error = null
    planned = null
    opening = title && { id, title }
    // Pendant une session, l'ordinateur s'ouvre dans sa propre fenêtre (plusieurs ordinateurs) :
    // pas de passage sur l'accueil. L'app tranche (`windowed`).
    const following = sessions.length > 0 || passage !== null
    const fresh = () => ({ id, phase: 'preparing' as const, opening: false, closing: false, restarting: false, many: false })
    if (!following) passage = fresh()
    const mine = following ? null : passage
    try {
      const started = await invoke<ConnectInfo>('connect', { id, title: title?.id ?? null })
      if (started.windowed) {
        if (passage?.id === id && !passage.opening) passage = null
      } else if (passage && passage === mine && !passage.closing) {
        passage.many = started.screens > 1
      } else {
        // La première session après tout (l'accueil croyait une session ouverte, ou le passage
        // précédent, celui du même ordinateur compris, se refermait encore) : son passage.
        passage = { ...fresh(), many: started.screens > 1 }
      }
    } catch (e) {
      if (passage?.id === id && !passage.opening) {
        failed = { id, name: passageFor?.name ?? '', reason: String(e), shown: false, phase: passage.phase }
        heard('snag', id)
        passage = null
        void invoke('poll_now', { id }).catch(() => {})
      } else error = t('app.connect_failed', { error: String(e) })
      awayOnce(id)
    }
  }

  /** « Afficher la session » : la fenêtre de cet ordinateur passe devant (plusieurs ordinateurs). */
  async function show(id: string) {
    try {
      await invoke('show_session', { id })
    } catch (e) {
      error = String(e)
    }
  }

  /** Hors ligne : « Réessayer » interroge l'ordinateur tout de suite. */
  async function retry(id: string) {
    error = null
    retrying = id
    try {
      await invoke('poll_now', { id })
      awayOnce(id)
    } catch (e) {
      error = String(e)
    } finally {
      retrying = null
    }
  }

  /**
   * Hors ligne, cartes réseau connues : le paquet de réveil. L'app sonde ensuite l'ordinateur
   * jusqu'à son retour (2 min au plus) et le dit par `waking`, fenêtre ouverte ou non.
   */
  async function wake(id: string) {
    error = null
    try {
      await invoke('wake', { id })
    } catch (e) {
      error = String(e)
    }
  }

  async function setBattery(b: Battery) {
    battery = b
    battery = await invoke<Battery>('set_battery', { battery: b })
  }

  /**
   * Comme le menu de l'icône : retouches effacées, appliqué tout de suite pendant sa session. Auto sans test gardé :
   * le panneau du test (ou à la fin de la session de cet ordinateur).
   */
  async function setProfile(id: string, profile: Computer['settings']['profile']) {
    try {
      const chosen = await invoke<Chosen>('set_profile', { id, profile })
      if (chosen === 'test') autotestId = id
    } catch (e) {
      error = String(e)
    }
  }

  /** « Refaire le test » : le panneau, ou à la fin de la session si cet ordinateur est en session. */
  function runAutotest(id: string) {
    // En session : l'avis « Le test se fera à la fin de la session. » (barre de la session, sinon notification).
    if (sessions.includes(id)) invoke('autotest_later', { id, told: true }).catch(() => {})
    else autotestId = id
  }

  function added(id: string) {
    select(id)
    pairedOnce(id)
  }

  // MARK: - Consoles PlayStation

  /**
   * « Jouer », « Réveiller et jouer » : la partie s'ouvre comme une session d'ordinateur — la première avec le
   * passage de l'accueil, les suivantes dans leur fenêtre (l'app tranche, `windowed`). Une console qui dort
   * commence par son réveil.
   */
  async function play(id: string) {
    error = null
    const c = ps.consoles.find((x) => x.id === id)
    const following = sessions.length > 0 || passage !== null
    const fresh = () => ({
      id,
      phase: (c?.status === 'standby' ? 'preparing' : 'connecting') as Phase['phase'],
      opening: false,
      closing: false,
      restarting: false,
      many: false,
      console: { name: c?.name ?? '', wakes: c?.status === 'standby' },
    })
    if (!following) passage = fresh()
    const mine = following ? null : passage
    try {
      const started = await invoke<{ windowed: boolean }>('ps_play', { id })
      if (started.windowed) {
        if (passage?.id === id && !passage.opening) passage = null
      } else if (!passage || passage !== mine || passage.closing) {
        passage = fresh()
      }
    } catch (e) {
      if (passage?.id === id && !passage.opening) passage = null
      error = String(e)
    }
  }

  /** « Associer » : la feuille de l'association ; depuis l'ajout, l'ajout se ferme d'abord (comme sur Mac). */
  function pair(found: PsFound) {
    error = null
    adding = null
    pairing = { found }
  }

  /** « Réessayer » (console hors ligne) : une recherche tout de suite. */
  async function psSearch() {
    error = null
    psSearching = true
    try {
      ps = await invoke<PsState>('ps_search_now')
    } catch (e) {
      error = String(e)
    } finally {
      psSearching = false
    }
  }

  async function chooseAccount(id: string, account: string) {
    try {
      await invoke('ps_choose_account', { id, account })
    } catch (e) {
      error = String(e)
    }
  }
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} onkeydown={escape} onfocusin={(e) => (typing = editable(e.target))} onfocusout={() => (typing = false)} />

<div class="kept" class:put={under}>
{#if pages && settingsFor}
  {#key settingsFor.id}
    <pages.ComputerSettings
      computer={settingsFor}
      others={computers.filter((c) => c.id !== settingsFor!.id)}
      {thisPc}
      {battery}
      start={settingsRubric}
      accountName={settingsFor.account ? (accounts.find((a) => a.key === settingsFor!.account!.account)?.name ?? null) : null}
      inSession={sessions.includes(settingsFor.id)}
      {version}
      onback={leaveSettings}
      onremoved={leaveSettings}
      onwake={wake}
      onfix={repair}
    />
  {/key}
{:else if pages && appSheet}
  <pages.AppSettings
    start={appRubric}
    {update}
    {progress}
    {thisPc}
    {battery}
    check={appCheck}
    {accounts}
    {signingIn}
    {signInError}
    {lastRelay}
    {ps}
    onsignin={signIn}
    oncancelsignin={cancelSignIn}
    onbattery={setBattery}
    onback={() => (appSheet = false)}
    oninstall={installUpdate}
    onwelcome={() => ((appSheet = false), (error = null), (welcomeOpen = true))}
    onpsaccount={() => (pairing = { found: null })}
    onpshandoff={() => (shelf = 'send')}
    onpair={pair}
  />
{:else if steps && consoleSettingsFor}
  {#key consoleSettingsFor.id}
    <steps.ConsoleSettings console={consoleSettingsFor} theme={theme.now} onclose={() => (consoleSettingsId = null)} onpair={pair} onremoved={() => ((consoleSettingsId = null), (selectedId = null))} />
  {/key}
{/if}
</div>

<!-- Le bloc vit avec la page, réglages ouverts compris : en créer un juste avant une session la ralentirait. -->
<div class="kn" data-theme={theme.now} data-tint={stele ? 'rubis' : tintOf(selected?.id)} class:away={away} inert={away} bind:this={page}>
  {#if page}
    <Block
      place={edge ? edgePlace(edge, width, height) : blockAt(layout, kind)}
      at={edge ?? kind}
      glide={edge ? EDGE_MOVE : undefined}
      shape={stele ? 'stele' : 'block'}
      tint={stele ? 'rubis' : tintOf(selected?.id)}
      dark={theme.now === 'dark'}
      life={look.now?.life ?? (!selected && !selectedConsole && !selectedFriend ? 0 : selectedConsole ? +(!!passage?.console || selectedConsole.waking || !['standby', 'offline'].includes(selectedConsole.status)) : selectedFriend ? +!['off', 'offline'].includes(selectedFriend.state) : problem ? 0.42 : selected && selected.online === false ? 0 : 1)}
      picture={behind}
      follow={page}
      onready={(v) => ((dive.view = v), launch.ready(v), (ready = true))}
      onphase={(p) => {
        dive.phase(p)
        if ((p === 'opening' || p === 'waiting') && dive.scene === 'connecting') passes()
      }}
    />
  {/if}
  <Caption glass={pictured} />
  {#if launch.reading}
    {@const b = blockAt(layout, kind)}
    <div class="reading" role="status" style:left="{b.x / layout.unit}px" style:top="{(b.y + b.side * 0.68) / layout.unit}px" style:zoom={layout.unit} style:font-size="19.5px">
      {#if slowWords}
        <p>{tx('linkos', launch.phase === 'slow' ? 'slowStart.readingYourComputers' : 'slowStart.thisIsTakingLongerThan')}</p>
        {#if launch.phase === 'long'}
          <div class="acts"><Button size="large" onclick={() => launch.begin('normal', () => blockAt(layout, kind))}>{tx('linkos', 'slowStart.openWithoutWaiting')}</Button><Button kind="bare" size="large" onclick={() => void invoke('share_log').catch((e) => (error = String(e)))}>{tx('linkos', 'slowStart.sendTheLog')}</Button></div>
        {/if}
      {/if}
    </div>
  {/if}
  <div class="ui" class:shut={launch.closed} class:enters={launch.phase === 'normal' || launch.phase === 'first'} class:first={launch.phase === 'first'} inert={!launch.awake} class:covered={dive.covered} class:pictured style:zoom={layout.unit} style:--left={layout.left} style:--top={layout.top}>
    {#if dive.scene === 'connecting' && passageFor}
      <Connecting
        name={openingOf?.name ?? passageFor.name}
        sub={openingOf ? tx('link', 'titles.sur', { n: passageFor.name }) : undefined}
        steps={dive.steps}
        titles={rowShown}
        {journey}
        {stele}
        first={passage?.borrow ? t('lend.preparing') : passage?.many ? tx('link', 'connection.displays') : undefined}
        cancellable={!passage?.borrowing}
        side={edge}
        oncancel={cancel}
        onstep={(n, of) => dive.step(n, of)}
        onwake={(f) => (dive.wake = f)}
      />
    {:else if dive.scene === 'session'}
      <!-- La session est à l'écran, dans sa fenêtre : rien à dessiner ici. -->
    {:else if onPage}
      <!-- La page ouverte est juste après : elle reste en place pendant que ce PC est un écran. -->
    {:else if problem}
      <Journey page={problem} />
    {:else if dive.scene === 'end' && ended}
      <End titles={rowShown} game={isConsoleId(ended.id)} text={ended.text} again={ended.again ? () => reconnect(ended!.id) : undefined} home={goHome} />
    {:else}
      <HomeScreen
        {computers}
        {discovered}
        {thisPc}
        {battery}
        {selected}
        {selectedConsole}
        consoles={ps.consoles}
        psFound={ps.found}
        {psSearching}
        onplay={play}
        onpair={pair}
        onconsolesettings={(id) => (consoleSettingsId = id)}
        onconsoles={() => (shelf = 'list')}
        onchooseaccount={chooseAccount}
        onpssearch={psSearch}
        {friends}
        {selectedFriend}
        {sessions}
        {accounts}
        {signingIn}
        {signInLabel}
        onsignin={connectAccount}
        oncancelsignin={cancelSignIn}
        onswitch={switchAccount}
        onmanage={manageAccount}
        onsignout={signOutAccount}
        {signingOut}
        bind:accountMenu
        onpalette={() => (palette = true)}
        onapp={() => ((appCheck = false), (appRubric = null), (appSheet = true))}
        {welcome}
        {pairedHint}
        onsignup={signUp}
        onclosecard={closeCard}
        onpairedlater={() => (pairedHint = null)}
        retrying={retrying !== null && retrying === selected?.id}
        {error}
        {fresh}
        {lists}
        {list}
        onlist={pickList}
        onselect={select}
        onconnect={connect}
        there={near.there?.find((x) => x.id === selected?.id) ?? null}
        onbring={(id) => void bring(id)}
        onunbring={(id) => void invoke('near_unbring', { id }).catch((e) => console.error('near_unbring :', e))}
        onwatch={watch}
        onshow={show}
        onretry={retry}
        onwake={wake}
        ontitle={openTitle}
        {planned}
        onunplan={() => (planned = null)}
        onnotice={(text, icon) => (brief = { text, icon })}
        onsettings={(id, rubric) => ((settingsRubric = rubric ?? null), (settingsId = id))}
        onprofile={setProfile}
        onadd={(found) => (adding = found ? { kind: 'found', found } : { kind: 'list' })}
        onjoin={() => join()}
        ondisplay={near.computers.length && near.waits === null ? () => (offering = true) : undefined}
        onborrow={(f) => borrow({ friend: f.id }, f.owner, f.state === 'busy')}
        onremovefriend={removeFriend}
        ontakeback={takeBack}
        {lendWords}
        {update}
        {progress}
        onnews={() => (appUpdate = true)}
      />
    {/if}
    {#if onPage && steps && (kept || !['connecting', 'session'].includes(dive.scene))}
      <div class="kept" class:put={dive.scene === 'connecting' || dive.scene === 'session'}>
        {#if welcomeOpen}
          <steps.Welcome
            discovered={strangers}
            relay={lastRelay?.label ?? welcome?.relay ?? values.default_relay}
            {signInLabel}
            {signingIn}
            error={signInError ?? error}
            onsignin={connectAccount}
            oncancelsignin={cancelSignIn}
            onadd={(found) => (finishWelcome(), (adding = { kind: 'found', found }))}
            onjoin={() => (finishWelcome(), void join())}
            ondone={finishWelcome}
            onsaid={(text) => (brief = { text, icon: 'navigateur' })}
          />
        {:else if accountPage}
          <steps.Account
            relay={accountPage.relay}
            connected={accountPage.done}
            {computers}
            error={signInError}
            onsignin={async (relay) => {
              const no = await signIn(relay)
              if (!no) accountPage = { relay: relay ?? values.default_relay, done: null }
              return no
            }}
            oncancel={cancelSignIn}
            onclose={() => (accountPage = null)}
          />
        {:else if joining}
          <steps.Join
            code={joining.code}
            link={joining.link}
            onclose={() => (joining = null)}
            onjoined={(j, code) => ((joining = { code, link: joining?.link ?? null }), void joined(j))}
            onborrow={(ticket) => ((joining = null), void borrow({ ticket }, ''))}
            oninvite={(ticket, computer) => ((joining = null), (inviting = { ticket, computer }))}
          />
        {:else if adding}
          {#key adding}
            <steps.Add
              start={adding}
              {discovered}
              {computers}
              onclose={() => (adding = null)}
              onadded={added}
              onfriend={(id) => ((adding = null), select(id))}
              onlend={(link, invite) => ((adding = null), (lendSheet = { kind: 'invite', link, invite }))}
              onaccount={() => ((adding = null), void connectAccount())}
              onjoin={() => ((adding = null), void join())}
              onconsole={() => ((adding = null), (shelf = 'list'))}
              onconsolefound={(f) => ((adding = null), pair(f))}
              onconnect={(id) => ((adding = null), void connect(id))}
            />
          {/key}
        {:else if lendSheet}{@render borrowing(lendSheet)}{/if}
      </div>
    {/if}
    {#if pages}
      <div class="menus"><pages.Palette
        open={palette}
        {computers}
        {friends}
        {sessions}
        selected={selected ?? computers[0] ?? null}
        consoles={ps.consoles}
        listOf={(c) => (c.account?.owner.kind === 'organization' ? c.account.owner.name : t('home.at_home'))}
        consoleState={psStatusText}
        display={near.computers.length > 0 && near.waits === null}
        from={() => page?.querySelector('.search button')}
        onclose={() => (palette = false)}
        onpick={found}
      /></div>
    {/if}
  </div>
</div>

<!-- Au-dessus de tout : l'accueil, les réglages, une feuille. -->
<div data-tint={selectedConsole ? 'rubis' : tintOf(selected?.id)}><Notice notice={waiting ?? brief} onend={() => (waiting ? void invoke('near_cancel').catch((e) => console.error('near_cancel :', e)) : (brief = null))} /></div>

{#snippet borrowing(sheet: LendSheetKind)}
  {#if steps}
    {#key sheet}
      <steps.Borrow
        {sheet}
        onclose={() => (lendSheet = null)}
        onadded={(id) => ((lendSheet = null), select(id))}
        onpassword={(f, password, remember) => void borrow({ friend: f.id, password, remember }, f.owner, f.state === 'busy')}
        onready={(j) => void loanReady(j)}
        onagain={() => ((lendSheet = null), lastBorrow && void borrow(lastBorrow.source, lastBorrow.host, lastBorrow.busy))}
        oncomeback={() => void comeBack()}
      />
    {/key}
  {/if}
{/snippet}

{#if steps}
  <!-- Les questions par-dessus l'accueil ou les réglages. -->
  <div class="kn over" data-theme={theme.now} data-tint={pairing || shelf ? 'rubis' : tintOf(selected?.id)}>
    {#if lendSheet?.kind === 'invite' || lendSheet?.kind === 'password'}{@render borrowing(lendSheet)}{/if}
    {#if inviting}
      <steps.Invite
        ticket={inviting.ticket}
        computer={inviting.computer}
        onclose={() => (inviting = null)}
        onadded={(x) => {
          inviting = null
          select(x.id)
          notice = t('invite.added', { name: x.name })
          pairedOnce(x.id)
        }}
      />
    {/if}
    {#if asking}
      {@const c = asking}
      {#key askKey(c)}<steps.LendAsk computer={c.id} name={c.name} ask={c.lend_ask!} onclose={() => (answered = [...answered, askKey(c)])} />{/key}
    {/if}
    {#if nearAsk}
      {@const a = nearAsk}
      {#key a.id}
        <steps.NearAsk
          ask={a}
          gone={near.ask?.id !== a.id}
          onanswer={(x) => void answerNear(a, x)}
          onexpire={() => (brief = { text: tx('link', 'titles.request.expire'), icon: 'horloge' })}
          onclose={() => (nearAsk = null)}
        />
      {/key}
    {/if}
    {#if offering}
      <steps.UseAsDisplay
        computers={displayable.map((c) => ({ id: c.id, name: c.name, tint: tintOf(c.id), online: near.computers.includes(c.id) }))}
        chosen={selected?.id ?? null}
        from={() => page?.querySelector('.plus button')}
        onpick={(id, place) => void offer(id, place)}
        onclose={() => (offering = false)}
      />
    {/if}
    {#if pairing}
      {#key pairing}<steps.Pair target={pairing.found} {ps} onclose={() => (pairing = null)} onaccount={() => (shelf = appSheet ? null : 'list')} onpaired={select} onplay={(id) => void play(id)} />{/key}
    {/if}
    {#if shelf}
      <steps.Shelf
        {ps}
        start={shelf}
        onclose={() => (shelf = null)}
        onpair={pair}
        onaddaccount={() => (pairing = { found: null })}
      />
    {/if}
    {#if appUpdate && update}<steps.Update {update} {progress} from={() => page?.querySelector<HTMLElement>('.top .new button')} onclose={() => (appUpdate = false)} oninstall={installUpdate} />{/if}
    {#if awayPrompt}
      <steps.Away name={awayPrompt.name} {signInLabel} onsignin={() => void connectAccount()} onsignup={() => void signUp()} onclose={() => (awayPrompt = null)} />
    {/if}
    <!-- Après une mise à jour de l'app : sur l'accueil, jamais en session (l'avis attend la fin de celle-ci). -->
    {#if stationNotice && sessions.length === 0 && !passage && !onPage}
      <steps.Stations notice={stationNotice} {computers} {version} onclose={() => (stationNotice = null)} />
    {/if}
  </div>
{/if}

{#if pages && autotestId}
  {@const target = computers.find((c) => c.id === autotestId)}
  {#if target}
    {#key target.id}
      <div class="kn rg" data-theme={theme.now} data-tint={tintOf(target.id)}>
        <pages.AutoTest computer={target} here={t('settings.this_pc_inline')} dark={theme.now === 'dark'} onclose={() => (autotestId = null)} onapplied={() => {}} />
      </div>
    {/key}
  {/if}
{/if}

<style>
  .kn {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  /* Des réglages par-dessus : la page reste en place, sans se dessiner. */
  .away {
    visibility: hidden;
  }
  /* Une couche de questions : elle ne prend que ce qu'elles couvrent. */
  .over {
    position: static;
    overflow: visible;
  }
  .ui {
    position: absolute;
    inset: 0;
    z-index: 2;
  }
  .ui > :global(*),
  .kept > :global(*) {
    transition: opacity 0.18s linear;
  }
  /* L'ouverture (docs/mouvement.md, « Démarrage ») : l'accueil paraît et monte de dix points. */
  .kept {
    display: contents;
  }
  .kept.put {
    display: none;
  }
  .shut {
    opacity: 0;
  }
  .enters {
    animation: enters 0.31s var(--kn-ease-out) 0.33s both;
  }
  .enters.first {
    animation-duration: 0.36s;
    animation-delay: 0.2s;
  }
  @keyframes enters {
    from {
      opacity: 0;
      translate: 0 10px;
    }
  }
  .reading {
    position: absolute;
    z-index: 2;
    translate: -50% 0;
    width: 24em;
    display: grid;
    justify-items: center;
    gap: 11.5px;
    text-align: center;
    color: var(--kn-text-second);
    animation: enters 0.2s linear both;
  }
  .reading .acts {
    display: flex;
    gap: 10px;
    margin-top: 6px;
  }
  @media (prefers-reduced-motion: reduce) {
    .enters,
    .enters.first,
    .reading {
      animation: fades 0.2s linear both;
    }
  }
  @keyframes fades {
    from {
      opacity: 0;
    }
  }
  /* Pendant l'ouverture, plus rien par-dessus l'image. */
  .covered {
    pointer-events: none;
  }
  .covered > :global(*),
  .covered > .kept > :global(*) {
    opacity: 0;
  }
  /* Sur la dernière image : le secondaire se lit, les contours deviennent du verre. Les menus ont leur propre fond. */
  .pictured > :global(:not(.menus)) {
    --kn-muted: #3e4b55;
    --kn-line-strong: rgb(11 17 23 / 0.26);
    --kn-line: rgb(11 17 23 / 0.16);
    --lead: var(--kn-text);
  }
  [data-theme='dark'] .pictured > :global(:not(.menus)) {
    --kn-muted: #c2ced3;
    --kn-line-strong: rgb(227 237 240 / 0.3);
    --kn-line: rgb(227 237 240 / 0.16);
    text-shadow: 0 1px 14px rgb(5 7 10 / 0.45);
  }
  /* Un champ de la page laisse deviner l'image ; ceux d'une fenêtre restent pleins. */
  .pictured > :global(.page),
  .pictured > .kept > :global(.page) {
    --entry: color-mix(in srgb, var(--kn-band) 82%, transparent);
  }
  .pictured :global(:not(.loan) > .acts .kn-bt.outline) {
    background: color-mix(in srgb, var(--kn-background) 42%, transparent);
  }
  .pictured :global(.surface .acts .kn-bt.outline) {
    background: none;
  }
  .pictured :global(.kn-bt.primary) {
    text-shadow: none;
  }
</style>
