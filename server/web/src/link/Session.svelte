<!--
  Session dans le navigateur : la page de l'image. La session elle-même (connexion, replis, fin) est dans
  livesession.svelte.ts ; les commandes sont celles de toutes les pages ($cristal/session), nourries par desk.svelte.ts.
  Ici : la toile et la couche tactile, le clavier de l'appareil et sa rangée de touches, l'ouverture de la barre (bord haut,
  bouton flottant, poignée, raccourcis), et ce qui suit la page (focus, onglet masqué, fermeture).
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { theme } from '$cristal'
  import type { NoticeFacts } from '$cristal/session'
  import { SessionDeck, SessionEdge, SessionFloating, SessionGrip, SessionSigns } from '$cristal/session'
  import '$cristal/session/touch.css'
  import { tx } from '$cristal/texts'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { applyKeys, AutoKeyboard, type Keys, type Said } from './autokeyboard'
  import { Desk } from './desk.svelte'
  import { buttonPlace, saveButtonPlace, sessionMenu } from './floatmenu.svelte'
  import type { BorrowStart } from './lend'
  import type { ScreenInfo } from './screen.svelte'
  import { canFullscreen, hasKeyboardLock, hasTouchScreen, isAppleDevice, isTouch } from './device'
  import { connecting, dive, leave, room, setLive } from './dive.svelte'
  import { diag, diagEnabled, installDiag, watchDiag } from './diag'
  import { isFixedEngine } from './engine'
  import { gamepadsChanged, installGamepadGate, realGamepads, removeGamepadGate } from './gamepads'
  import { PadMenu } from './padmenu'
  import { installInputGuard, releaseAll, removeInputGuard } from './guard'
  import { allowPackets, engineInputs, forgetInputSocket, injected, watchInputSocket } from './inputs'
  import { MAC_FORCE_QUIT, sendCombo } from './keysmenu'
  import Know from './Know.svelte'
  import { installAbsoluteMouse, installPointerGate, isRemoteCursorHidden, releasePointer, removeAbsoluteMouse, removePointerGate, setPositionMapper } from './pointer'
  import type { Prefs, TouchMode } from './prefs'
  import { onGpuLost } from './pyrowave/stats'
  import { Reveal } from './reveal.svelte'
  import { LiveSession } from './livesession.svelte'
  import Settings from './Settings.svelte'
  import SoundButton from './SoundButton.svelte'
  import type { GuestStart } from './share'
  import { canvas, Stage } from './stage'
  import { loadSessionTexts } from './text'
  import { MAC_SPECIAL_LABELS, SPECIAL_KEYS, TEXT_ATTRIBUTE, TouchInput, TypedText, sendKey } from './touch'
  import { watchPresence } from './presence'
  import { ICONS } from '../../../../brand/v3/produits/web/symboles.js'
  import { kept } from '../lib/kept'

  /** `guest` : la session d'un invité du partage (KyberNow Share, docs/kybernow-share.md) : pas de
   * préparation de l'écran ni de jeton d'Admin, une barre réduite, les droits de son rôle.
   * `borrow` : la session d'un ami qui emprunte l'ordinateur (docs/pret.md) : son écran virtuel, le
   * clavier, la souris et les manettes, ni presse-papiers ni réglages de la Station ; `onLendEnd` dit
   * pourquoi elle n'a pas pu commencer, ou si le prêt est fini. */
  let {
    hostname,
    prefs = $bindable(),
    guest = null,
    borrow = null,
    screen = null,
    idle,
    platform,
    onEnd,
    onLendEnd = () => {},
  }: {
    hostname: string
    prefs: Prefs
    guest?: GuestStart | null
    borrow?: BorrowStart | null
    /** L'ordinateur ouvert depuis le relais, au nom d'un compte (screen.svelte.ts) ; avec `guest`, une place. */
    screen?: ScreenInfo | null
    /** Depuis quand la personne n'a rien touché dans la page (ms), avec `screen`. */
    idle?: () => number
    /** Le système de l'ordinateur, quand la page le sait déjà. */
    platform?: string
    onEnd: () => void
    onLendEnd?: (error: string | null, over: boolean) => void
  } = $props()

  let sessionEl: HTMLElement
  let textInput: HTMLTextAreaElement
  let deck: ReturnType<typeof SessionDeck> | null = $state(null)
  /** La barre est ouverte ; le panneau montré, relu après chaque geste. */
  let open = $state(false)
  let panel = $state<string | null>(null)
  let gripEl: HTMLElement | null = $state(null)
  let floatEl: HTMLButtonElement | null = $state(null)
  let touchMode = $state<TouchMode>(untrack(() => prefs.touch))
  let keyboardOpen = $state(false)
  /** Le clavier de l'appareil d'après le champ de l'ordinateur (docs/clavier-automatique.md), au toucher seulement. */
  const autoKeyboard = new AutoKeyboard(isTouch && untrack(() => prefs.autoKeyboard))
  /** La dernière touche d'un vrai clavier : tant qu'il sert, rien à proposer. Le navigateur ne dit pas quand on le
   * débranche. */
  let hardwareKeyAt = -Infinity
  const HARDWARE_MS = 60_000
  /** Le bouton « Clavier » près du champ touché, et les touches de ce champ. */
  let keyboardOffer = $state<{ x: number; y: number; keys: Keys } | null>(null)
  /** Les touches du clavier ouvert. */
  let keyboardKeys = $state<Keys>('text')
  /** Le dernier toucher ; aucun au départ sur un ordinateur verrouillé : le bouton vient au milieu. */
  let lastTap: { x: number; y: number } | null = null
  const offerPlace = () => lastTap ?? { x: window.innerWidth / 2 - 66, y: window.innerHeight * 0.6 }
  /** Pointeur du pavé tactile, dessiné par la page. */
  let cursor = $state<{ x: number; y: number } | null>(null)
  /** Touches collantes de la rangée au-dessus du clavier de l'appareil. */
  let mods = $state(new Set<string>())
  let diagText = $state('')
  let touch: TouchInput | null = null

  // La session, fixée pour toute la durée de la page (rôle compris).
  const s = new LiveSession({
    hostname: () => hostname,
    prefs: () => prefs,
    guest: untrack(() => guest),
    borrow: untrack(() => borrow),
    screen: untrack(() => screen),
    idle: untrack(() => idle),
    onEnd: () => onEnd(),
    onLendEnd: (error, over) => onLendEnd(error, over),
    view: {
      freshCanvas: () => stage.freshCanvas(),
      fit: () => stage.fit(),
      textInput: () => textInput ?? null,
      firstImage,
      textField: onTextField,
      closeChrome: () => deck?.closeBar(),
      notify: (text, ms) => notify({ text, ms }),
      pyroWarning: (kind) => desk.pyroWarning(kind),
      hold: (on) => (on ? stage.hold() : stage.release()),
    },
  })
  if (s.screen) s.stationMac = untrack(() => platform) === 'macos'
  const stage = new Stage(() => s.canvasSize)
  /** Un avis demandé avant que la barre soit là, ou sous la pièce qui s'ouvre encore : il attend de pouvoir être lu. */
  let waiting: NoticeFacts[] = []
  const readable = $derived(!!deck && room.scene === 'session')
  function notify(n: NoticeFacts) {
    if (readable) deck?.notify(n, true)
    else waiting.push(n)
  }
  $effect(() => {
    if (!readable) return
    untrack(() => {
      const all = waiting
      waiting = []
      for (const n of all) deck?.notify(n, true)
      arrival()
    })
  })
  const desk = new Desk(s, {
    notify,
    deck: () => deck,
    fullscreen: () => void toggleFullscreen(),
    keyboard: (on) => (on ? void openKeyboard() : closeKeyboard()),
    keyboardOpen: () => keyboardOpen,
    touch: () => touchMode,
    setTouch: setTouchMode,
    settings: () => openSettings(),
  })
  const reveal = new Reveal(() => deck, () => s.phase === 'live')
  $effect(() => {
    const lang = i18n.lang
    untrack(() => void loadSessionTexts(lang))
  })
  /** L'image est là, ou c'est encore la dernière pendant qu'elle se relance. */
  const shown = $derived(s.phase === 'live' || s.relaunching)
  // Les étapes, l'échec et la fin s'écrivent dans la pièce, à côté du bloc (Room.svelte) ; la session vient dessous
  // et se dévoile à sa première image.
  setLive(s)
  $effect(() => {
    const now = shown && !s.guest?.switching ? 'live' : s.phase === 'ended' ? 'ended' : 'connecting'
    untrack(() => (now === 'live' ? dive() : now === 'ended' ? leave(s.failed) : connecting()))
  })

  /** La barre dit elle-même quand elle s'ouvre, se ferme ou change de panneau. */
  function onstate(isOpen: boolean, shownPanel: string | null) {
    open = isOpen
    panel = shownPanel
    if (panel === 'stats') s.metrics.refresh()
  }
  /** La barre, une question ou les réglages : ce qu'on tape et ce que fait la manette ne vont plus à l'ordinateur. */
  const asking = () => !!desk.card || !!desk.sheet
  const taken = () => !!deck?.isOpen() || asking() || sheet !== ''
  s.metrics.visible = () => open || desk.pinned
  s.metrics.detailed = () => panel === 'stats'

  // ——— Le menu de session : la barre en haut, ou le bouton flottant ———

  const floating = $derived(!isTouch && sessionMenu(s.hostname) === 'button')
  $effect(() => {
    reveal.button = floating
  })
  /** Montré avec la souris du bureau ; caché quand le pointeur est capturé (souris des jeux). */
  const buttonShown = $derived(floating && shown && !reveal.locked && !(s.canKbm && s.controls.gameMouse && !open))
  const spot = (el: HTMLElement | null) => {
    if (!el) return null
    const { left, top, width, height } = el.getBoundingClientRect()
    return { left, top, width, height }
  }
  /** D'où naît la barre : la place du bouton ou de la poignée, relue à chaque ouverture et à chaque déplacement. */
  let handle = $state<ReturnType<typeof spot>>(null)
  /** `keyed` : au clavier ou à la manette, elle prend le focus. */
  async function openBar(keyed = false, to?: 'stats') {
    handle = isTouch ? spot(gripEl) : floating ? spot(floatEl) : null
    await tick()
    deck?.openBar(to, keyed)
  }
  // Le menu change de forme pendant qu'il est ouvert : la colonne naît du bouton qui vient d'apparaître.
  $effect(() => {
    const el = floatEl
    if (floating && el) untrack(() => open && (handle = spot(el)))
    else if (!floating && !isTouch) untrack(() => (handle = null))
  })
  function toggleBar(keyed = false) {
    if (deck?.isOpen()) deck.closeBar()
    else void openBar(keyed)
  }

  // Une question ou la liste des raccourcis prend le clavier et la souris : ce que l'ordinateur tenait est relâché, et la souris capturée est
  // rendue pour pouvoir répondre.
  $effect(() => {
    if (!asking()) return
    untrack(() => {
      releaseAll()
      releasePointer()
    })
  })

  // ——— La manette, dans la barre ———

  const padMenu = new PadMenu({
    taken: () => s.phase === 'live' && taken(),
    combo: () => {
      if (!shown || desk.card) return
      if (sheet) closeSettings()
      else if (desk.sheet) desk.shortcuts(false)
      else toggleBar(true)
    },
    nav: (k) => {
      if (!sheet) deck?.pad(k)
      else if (k === 'back') closeSettings()
    },
    read: realGamepads,
  })

  // ——— Les réglages, par-dessus l'image ———

  let sheet = $state<'' | 'settings' | 'know'>('')
  /** Ce qui demande une nouvelle image s'il change : elle repart à la fermeture des réglages. */
  const picture = () => JSON.stringify([prefs.codec, prefs.bitrate, prefs.transport, prefs.virtualDisplay, prefs.size, prefs.custom, prefs.audio])
  let before = ''
  function openSettings() {
    before = picture()
    sheet = 'settings'
  }
  function closeSettings() {
    sheet = ''
    touchMode = prefs.touch
    if (touch) touch.mode = prefs.touch
    autoKeyboard.setEnabled(isTouch && prefs.autoKeyboard)
    if (picture() !== before) s.relaunch()
  }

  /** Première image : la toile prend le clavier ; le pointeur du pavé tactile part du centre (sa couche
   * était masquée quand il a été placé). */
  function firstImage() {
    // Une relance demandée depuis un panneau ne lui prend pas le clavier.
    if (!deck?.isOpen()) canvas()?.focus()
    tick().then(() => {
      if (!touch || !stage.touchLayer) return
      const r = stage.touchLayer.getBoundingClientRect()
      touch.cursor = { x: r.left + r.width / 2, y: r.top + r.height / 2 }
      if (isTouch && touchMode === 'trackpad') cursor = touch.cursor
    })
  }

  // Un invité sans clavier ni souris n'envoie rien de la page, et ce qu'il tenait est relâché (touches,
  // boutons, pointeur capturé, clavier de l'appareil, menus de la souris et des touches).
  $effect(() => {
    allowPackets(s.canKbm)
    if (s.canKbm) return
    untrack(() => {
      releaseAll()
      releasePointer()
      if (keyboardOpen) closeKeyboard()
      dropOffer()
    })
  })

  // Le clavier du navigateur et le champ de texte du moteur suivent les mêmes droits : en plein écran
  // (Chrome, Edge), toutes les touches vont à l'ordinateur seulement avec le clavier et la souris ; sans,
  // elles reviennent au navigateur (Échap, raccourcis), et le champ que le moteur lit n'écoute plus.
  $effect(() => {
    const kbm = s.canKbm
    untrack(() => {
      textInput?.toggleAttribute(TEXT_ATTRIBUTE, engineInputs() && kbm)
      if (!s.guest || !hasKeyboardLock || !document.fullscreenElement) return
      const keyboard = (navigator as any).keyboard
      if (kbm) keyboard.lock().catch(() => {})
      else keyboard.unlock?.()
    })
  })

  // Les manettes d'un invité suivent son rôle (voir `gamepads.ts`) : le moteur ne les voit que s'il joue.
  let padsAllowed = untrack(() => s.canPlay)
  $effect(() => {
    const play = s.canPlay
    untrack(() => {
      if (play === padsAllowed) return
      padsAllowed = play
      gamepadsChanged(play)
    })
  })

  async function toggleFullscreen() {
    if (document.fullscreenElement) await document.exitFullscreen().catch(() => {})
    else if (canFullscreen) await document.documentElement.requestFullscreen({ navigationUI: 'hide' }).catch(() => {})
  }

  async function onFullscreenChange() {
    stage.forgetRect()
    // Plein écran : toutes les touches vont à l'ordinateur (Chrome, Edge).
    if (document.fullscreenElement && hasKeyboardLock && s.canKbm) await (navigator as any).keyboard.lock().catch(() => {})
    setTimeout(stage.fit, 50)
  }

  function pressSpecial(k: (typeof SPECIAL_KEYS)[number]) {
    if (k.sticky) {
      const next = new Set(mods)
      if (next.has(k.key)) next.delete(k.key)
      else next.add(k.key)
      mods = next
      return
    }
    sendKey(canvas(), k.key, k.code, mods)
    mods = new Set()
  }

  // Clavier de l'appareil : texte en Unicode (par le moteur s'il est corrigé), touches par leur code.
  const typed = new TypedText(
    () => textInput ?? null,
    canvas,
    () => mods,
    () => (mods = new Set()),
  )

  /** Le bouton « Clavier » de toujours : ouvert à la main, il reste jusqu'à ce qu'on le ferme. */
  function openKeyboard() {
    autoKeyboard.byHand(true)
    return showKeyboard('text')
  }

  async function showKeyboard(keys: Keys) {
    keyboardOffer = null
    keyboardKeys = keys
    applyKeys(textInput, keys)
    keyboardOpen = true
    deck?.closeBar()
    await tick()
    textInput.focus()
    stage.trackViewport(keyboardOpen)
  }

  function closeKeyboard() {
    autoKeyboard.byHand(false)
    foldKeyboard()
  }

  function foldKeyboard() {
    keyboardOpen = false
    textInput?.blur()
    tick().then(() => stage.trackViewport(keyboardOpen))
  }

  /** Clavier fermé par l'appareil (bouton du clavier, autre app) : la rangée de touches part avec lui.
   * Les touches de la rangée gardent le focus. */
  function onTextBlur() {
    if (keyboardOpen && !swappingKeys) closeKeyboard()
  }

  /** L'ordinateur dit le type du champ qui a le clavier. Le navigateur n'ouvre le sien que pendant un toucher :
   * un bouton « Clavier » vient près du champ, et s'en va quand on le quitte. */
  function onTextField(said: Said) {
    const order = autoKeyboard.hears(said, performance.now())
    if (order) followOrder(order)
    else if (keyboardOffer) {
      // Le même champ touché de nouveau : le bouton suit. L'ordinateur ne sait plus : il part.
      if (said.field === 'unknown') dropOffer()
      else keyboardOffer = { ...offerPlace(), keys: keyboardOffer.keys }
    }
  }

  function followOrder(order: Keys | 'close') {
    if (order === 'close') {
      // Pas par la personne : le même toucher peut donner un autre champ juste après.
      if (keyboardOpen) foldKeyboard()
      keyboardOffer = null
    } else if (keyboardOpen) {
      // Les touches suivent le champ (sur iPhone et iPad, à la prochaine ouverture).
      keyboardKeys = order
      applyKeys(textInput, order)
    } else if (s.canKbm) {
      keyboardOffer = { ...offerPlace(), keys: order }
    }
  }

  function dropOffer() {
    if (!keyboardOffer) return
    keyboardOffer = null
    autoKeyboard.byHand(false)
  }

  /** Un vrai clavier (il donne un `code` à ses touches) : rien à ouvrir. */
  function watchHardware(e: KeyboardEvent) {
    if (!isTouch || !e.isTrusted || !e.code || e.code === 'Unidentified') return
    hardwareKeyAt = performance.now()
    dropOffer()
    autoKeyboard.setEnabled(false)
  }

  /** « ABC » : un code PIN de Windows peut avoir des lettres. Le champ perd puis reprend le focus dans ce
   * toucher : c'est ce qui fait changer le clavier d'un iPhone. */
  function keyboardLetters() {
    if (autoKeyboard.letters() !== 'password') return
    keyboardKeys = 'password'
    applyKeys(textInput, 'password')
    swappingKeys = true
    textInput.blur()
    textInput.focus()
    swappingKeys = false
  }
  let swappingKeys = false

  function setTouchMode(m: TouchMode) {
    touchMode = m
    prefs.touch = m
    if (touch) touch.mode = m
    cursor = m === 'trackpad' ? (touch?.cursor ?? null) : null
  }

  /** La touche « / », où qu'elle soit sur ce clavier (Maj + « : » en français). */
  let slashes = new Set(['Slash'])
  void (navigator as any).keyboard?.getLayoutMap?.().then((m: Map<string, string>) => (slashes = new Set([...m].filter(([, v]) => v === '/' || (v === ':' && m.get('KeyQ') === 'a')).map(([k]) => k))), () => {})
  if (i18n.lang === 'fr' && !(navigator as any).keyboard?.getLayoutMap) slashes.add('Period')

  /** Ctrl + Alt + Maj rend la souris tout de suite ; relâchées sans autre touche, elles ouvrent ou ferment la barre. */
  let chord = false
  /** Ctrl + Alt + Maj + une touche : les raccourcis de la session (docs/link-ui.md, « Raccourcis »). */
  function shortcut(e: KeyboardEvent) {
    const mod = ['Control', 'Alt', 'Shift', 'AltGraph'].includes(e.key)
    if (e.type === 'keyup') {
      if (chord && mod) {
        chord = false
        if (shown) toggleBar(true)
      }
      return
    }
    // Barre ouverte ou question posée, et le focus est resté sur l'image (ou parti avec le bouton touché) : Échap remonte d'un
    // niveau, Tab entre dans la question ou la barre.
    if (!isOwn(e.target) && !sheet && ((e.key === 'Escape' && (open || asking())) || (e.key === 'Tab' && !e.ctrlKey && !e.altKey && asking()))) {
      e.preventDefault()
      e.stopPropagation()
      return deck?.key(e)
    }
    if (!(e.ctrlKey && e.altKey && e.shiftKey)) return void (chord = false)
    if (mod) {
      releasePointer()
      chord = true
      return
    }
    chord = false
    const stats = () => {
      if (deck?.current() === 'stats') deck.closeBar()
      else void openBar(true, 'stats')
    }
    const actions: Record<string, (() => void) | null> = {
      KeyB: () => toggleBar(true),
      KeyD: () => void s.quit(),
      KeyF: () => void toggleFullscreen(),
      KeyM: s.canKbm && !isTouch ? () => s.controls.toggleMouse() : null,
      KeyR: s.hosting && s.recording.state ? () => void s.recording.toggle(false) : null,
      KeyS: stats,
      KeyV: s.mic.shown ? () => s.mic.toggle(true) : null,
    }
    const run = !shown ? null : slashes.has(e.code) || e.key === '/' ? () => desk.shortcuts(!desk.sheet) : actions[e.code]
    if (!run) return
    e.preventDefault()
    e.stopPropagation()
    if (!e.repeat) run()
  }

  /** Les trois premières sessions d'un ordinateur : où est le menu. Ensuite, comment lire la liste des raccourcis. */
  const SEEN_KEY = 'kybernow.link.arrivals'
  let arrived = false
  function arrival() {
    if (arrived) return
    arrived = true
    let count = 0
    try {
      const seen = JSON.parse(kept.getItem(SEEN_KEY) ?? '{}')
      count = s.hosting ? (Number(seen[s.hostname]) || 0) : 3
      if (count < 3) kept.setItem(SEEN_KEY, JSON.stringify({ ...seen, [s.hostname]: count + 1 }))
    } catch {
      count = 3
    }
    const place = isTouch ? 'pullTheMenuInFrom' : floating ? 'theMenuIsInThis' : 'theMenuIsAtThe'
    if (count < 3 && !(s.controls.gameMouse && !isTouch)) notify({ text: tx('session', `arrival.${place}`), ms: 5000 })
    else if (!isTouch) notify({ text: t('cristal.web.shortcutsHint', { keys: `${tx('session', 'shortcuts.ctrlAltShift')}/` }), icon: 'clavier', low: true, ms: 5000 })
  }

  /** Ce qu'on vise ou tape dans la barre, un panneau ou les réglages reste à la page. */
  const isOwn = (el: EventTarget | null) => el instanceof Element && !!el.closest('.ks, .kn')

  onMount(() => {
    installDiag()
    // Avant le moteur : seuls les clics sur l'image partent à l'ordinateur, et tout ce qui y est tenu
    // enfoncé est relâché quand la page perd la main.
    // Avant la garde : elle arrête les événements.
    const stopPresence = watchPresence(s.idle.presence, realGamepads)
    installInputGuard({
      isVideo: (target) => target === canvas() || (!!stage.touchLayer && target === stage.touchLayer),
      isOwn,
      canvas,
      onRelease: () => {
        if (mods.size) mods = new Set()
      },
      allowed: () => ({ keyboard: s.canKbm && !asking(), mouse: s.canKbm && !asking() }),
      // Un clavier d'Apple a sa touche ⌘ : elle part comme ⌘, sans échange.
      swapControl: () => s.stationMac && !isAppleDevice && prefs.controlAsCommand,
      platform: () => i18n.platform,
    })
    installPointerGate(() => s.controls.pointerAllowed())
    installAbsoluteMouse()
    watchInputSocket()
    installGamepadGate(() => s.canPlay, (i) => padMenu.holds(i))
    setPositionMapper(stage.position)
    void s.start()
    // Un invité signale sa présence dès l'arrivée : sans nouvelles pendant 20 s, il sort du partage. Celui
    // d'un ami part avec la réponse de `borrow` (son secret et son rythme).
    if (s.g) s.heartbeat.start({ guest: s.g.join.guest })
    else if (s.hosting) s.learnStation()
    if (s.g && s.screen) s.screen.seat()

    const timers = [
      // Le temps qui reste au prêt d'un ami (« Encore 1 h 20 »).
      setInterval(() => s.borrowing?.tick(), 10_000),
      // Le temps de l'enregistrement, chaque seconde (barre fermée comprise).
      setInterval(() => s.recording.tick(), 1000),
      setInterval(() => s.idle.tick(), 1000),
      // Souris « Auto » de l'hôte.
      setInterval(() => void s.controls.pollForeground(), 1000),
      setInterval(() => s.metrics.halfSecond(), 500),
      setInterval(() => {
        s.metrics.second()
        desk.tick()
      }, 1000),
      // La latence du signal de vie (le Worker envoie la dernière connue).
      setInterval(() => s.updateBeat(), 5000),
      setInterval(() => s.phase === 'live' && s.hosting && void s.refreshTicket(), 3_600_000),
    ]
    const stopDiag = watchDiag(
      (text) => (diagText = text),
      () => {
        const c = canvas()
        const r = c?.getBoundingClientRect()
        return [
          `positions page ${injected.count} · sorties ${diag.outside} · dernière ${diag.lastX},${diag.lastY} · toile ${r ? `${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}×${Math.round(r.height)}` : '—'}`,
          `capture ${document.pointerLockElement ? 'oui' : 'non'} · pointeur de l'ordinateur ${isRemoteCursorHidden() ? 'masqué' : 'visible'} · transport ${s.plan?.protocol ?? '—'} · moteur ${isFixedEngine() ? 'corrigé' : "d'origine"}${engineInputs() ? ', entrées par le moteur' : ''}`,
        ]
      },
    )

    const resize = () => {
      stage.fit()
      stage.forgetRect()
      if (deck?.isOpen()) handle = isTouch ? spot(gripEl) : floating ? spot(floatEl) : null
    }
    const viewport = () => {
      stage.forgetRect()
      if (keyboardOpen) stage.trackViewport(keyboardOpen)
    }
    // Ctrl+W, ⌘W, ⌘Q en pleine session : le navigateur demande confirmation. Un invité sort sans façon (il
    // rejoint de nouveau avec le code), un ami aussi (fermer la fenêtre ne rend pas l'ordinateur).
    const beforeUnload = (e: BeforeUnloadEvent) => {
      if (s.g || s.b || s.phase !== 'live' || s.ended) return
      e.preventDefault()
      e.returnValue = ''
    }
    // Tout clic ou toute touche est un geste : le son peut y reprendre.
    const gesture = () => void s.controls.soundGesture()
    const closing = () => s.leavePage()
    // Onglet qui passe en arrière-plan : un signal tout de suite, et le débit plafonné jusqu'au retour.
    const visibility = () => {
      if (document.visibilityState === 'hidden' && s.heartbeat.running) s.heartbeat.now()
      s.idle.look()
      s.controls.applyBitrate()
    }
    const listen: [EventTarget | undefined | null, string, EventListener, boolean?][] = [
      [window, 'keydown', shortcut as EventListener, true],
      [window, 'keyup', shortcut as EventListener, true],
      [document, 'pointerlockchange', () => reveal.lock()],
      [window, 'resize', resize],
      [window, 'scroll', stage.forgetRect, true],
      [window.visualViewport, 'resize', viewport],
      [window.visualViewport, 'scroll', viewport],
      [window, 'beforeunload', beforeUnload as EventListener],
      [document, 'fullscreenchange', onFullscreenChange],
      [window, 'pointerdown', gesture],
      [window, 'keydown', gesture],
      [window, 'keydown', watchHardware as EventListener, true],
      [window, 'pagehide', closing],
      [document, 'visibilitychange', visibility],
    ]
    for (const [target, type, fn, capture] of listen) target?.addEventListener(type, fn, capture)
    if (document.fullscreenElement) void onFullscreenChange()

    // Safari : pas de correction automatique (elle remplacerait un mot déjà parti).
    textInput.setAttribute('autocorrect', 'off')
    // Écran tactile, même avec une souris ou un pavé à côté (iPad avec clavier) : les doigts passent par la
    // couche tactile. Avec un pointeur précis à côté, le doigt touche directement (le pointeur reste la souris).
    if (hasTouchScreen && stage.touchLayer) {
      touch = new TouchInput(stage.touchLayer, canvas, isTouch ? touchMode : 'direct', (p) => (cursor = isTouch && touchMode === 'trackpad' ? p : null))
      if (isTouch && touchMode === 'trackpad') cursor = touch.cursor
      touch.onClick = (p) => {
        lastTap = p
        const now = performance.now()
        // Un vrai clavier qui ne sert plus depuis un moment a pu être débranché.
        if (isTouch && prefs.autoKeyboard && now - hardwareKeyAt > HARDWARE_MS) autoKeyboard.setEnabled(true)
        autoKeyboard.aimed(now)
      }
    }
    const offGpuLost = onGpuLost(() => void s.onGpuLost())
    // Relue à chaque image, comme le fait le moteur ; page cachée, rien ne se lit.
    let frame = requestAnimationFrame(function read() {
      padMenu.poll(performance.now())
      frame = requestAnimationFrame(read)
    })

    return () => {
      setLive(null)
      leave()
      stopPresence()
      offGpuLost()
      cancelAnimationFrame(frame)
      for (const timer of timers) clearInterval(timer)
      stopDiag()
      for (const [target, type, fn, capture] of listen) target?.removeEventListener(type, fn, capture)
      s.destroy()
      reveal.destroy()
      stage.destroy()
      releasePointer()
      removePointerGate()
      removeAbsoluteMouse()
      removeInputGuard()
      removeGamepadGate()
      allowPackets(true)
      setPositionMapper(() => null)
      forgetInputSocket()
      touch?.destroy()
    }
  })
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="session"
  class:touch={isTouch}
  class:under={room.scene !== 'session'}
  class:through={room.through}
  bind:this={sessionEl}
  onpointermove={(e) => reveal.move(e)}
  onpointerdown={(e) => reveal.down(e)}
  onpointerleave={() => reveal.leave()}
  role="application"
  aria-label={t('session.aria', { host: s.hostname })}
>
  <div class="stage" class:kb={keyboardOpen} bind:this={stage.el} oncontextmenu={(e) => e.preventDefault()} role="presentation">
    <div class="canvas-box" bind:this={stage.box}></div>
    <div class="touch-layer" class:active={hasTouchScreen && s.phase === 'live' && s.canKbm} bind:this={stage.touchLayer}></div>
    {#if cursor && s.phase === 'live'}
      <div class="tcursor" style:left="{cursor.x}px" style:top="{cursor.y}px" aria-hidden="true"></div>
    {/if}
  </div>

  <!-- La base commune (.kn) : sans elle, un bouton garde l'allure du navigateur. -->
  <div class="kn chrome">
  {#if shown}
    <SessionSigns signs={floating ? [] : desk.signs} pinned={panel === 'stats' ? undefined : desk.figures} tint="spectre" open={open && !isTouch} touch={isTouch} />
    {#if isTouch}
      <SessionGrip tint="spectre" keyboard={s.canKbm ? keyboardOpen : undefined} high={keyboardOpen} hidden={open} bind:el={gripEl} onopen={() => openBar()} onkeyboard={() => (keyboardOpen ? closeKeyboard() : void openKeyboard())} />
    {:else if buttonShown}
      <SessionFloating
        place={buttonPlace(s.hostname)}
        onplace={(p) => saveButtonPlace(s.hostname, p)}
        onpress={() => toggleBar(!!floatEl?.matches(':focus-visible'))}
        ondrag={() => deck?.closeBar()}
        signs={desk.signs}
        tint="spectre"
        {open}
        bind:el={floatEl}
      />
    {:else if !floating && !open}
      <SessionEdge shown={reveal.edge && !reveal.locked} onopen={() => openBar(!!document.activeElement?.matches('.ks-fente:focus-visible'))} />
    {/if}
    <SessionDeck
      bind:this={deck}
      facts={desk.facts}
      ask={desk.ask}
      card={desk.card}
      shortcuts={desk.sheet}
      onshortcuts={desk.shortcuts}
      dim={s.relaunching}
      {handle}
      touch={isTouch}
      onidle={() => canvas()?.focus()}
      {onstate}
    />
    {#if s.controls.soundBlocked && prefs.audio && !s.controls.muted}<SoundButton onclick={() => s.controls.unlockSound()} />{/if}
    <div class="ks" data-app={isTouch ? 'tactile' : undefined} data-theme="dark" data-tint="spectre">
      {#if keyboardOffer && !keyboardOpen && s.canKbm && !open}
        {@const offer = keyboardOffer}
        <!-- Sous le champ touché ; au-dessus s'il est en bas de l'écran. -->
        <button
          type="button"
          class="ks-kbp"
          style:left="clamp(12px, {offer.x}px, calc(100% - 150px))"
          style:top={offer.y + 90 > window.innerHeight ? `${Math.max(12, offer.y - 74)}px` : `${offer.y + 26}px`}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => showKeyboard(offer.keys)}><svg class="ks-ic" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.sessionClavier} /></svg><span>{tx('session', 'common.keyboard')}</span></button
        >
      {/if}
      {#if keyboardOpen}
        <div class="ks-clavier">
          <div class="ks-pc" role="toolbar" aria-label={t('session.touch.specialKeys')} tabindex="-1" onpointerdown={(e) => e.preventDefault()}>
            {#if keyboardKeys === 'pin'}
              <!-- Le pavé de chiffres d'un iPhone n'a ni lettres ni Entrée. -->
              <button type="button" aria-label={tx('session', 'pinPad.fullKeyboard')} onclick={keyboardLetters}>ABC</button>
              <button type="button" aria-label={tx('session', 'pinPad.enter')} onclick={() => sendKey(canvas(), 'Enter', 'Enter', new Set())}>⏎</button>
            {/if}
            {#each SPECIAL_KEYS as k (k.code)}
              <!-- Face à une Station Mac : « ⌃ », « ⌥ », « ⌘ » au lieu de « Ctrl », « Alt », « ⊞ » (mêmes touches envoyées). -->
              {@const mac = s.stationMac ? MAC_SPECIAL_LABELS[k.code] : undefined}
              <button type="button" aria-pressed={k.sticky ? mods.has(k.key) : undefined} aria-label={mac?.aria ?? k.aria} onclick={() => pressSpecial(k)}>{mac?.label ?? k.label}</button>
            {/each}
            {#if s.stationMac}
              <button type="button" onclick={() => sendCombo(canvas(), MAC_FORCE_QUIT)}>{tx('session', 'keys.esc2')}</button>
            {:else}
              <button type="button" onclick={() => s.engine?.ctrlAltDel()}>{tx('session', 'keys.ctrlAltDel')}</button>
            {/if}
            <button type="button" class="ks-ferme" aria-label={tx('session', 'clavier.hideTheKeyboard')} onclick={closeKeyboard}><svg class="ks-ic" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.bas} /></svg></button>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  </div>

  {#if s.own && s.mode}
    <div class="kn sheets" data-theme={theme.now} data-tint="spectre">
      <Settings
        open={sheet === 'settings'}
        from={() => null}
        bind:prefs
        hostname={s.hostname}
        mode={s.mode}
        plan={s.plan}
        codecs={s.codecList}
        protocol={s.plan?.protocol ?? null}
        blocked={false}
        info={s.stationInfo}
        screen={!!s.screen}
        onClose={closeSettings}
        onKnow={() => (sheet = 'know')}
        onSignedOut={() => void s.quit()}
      />
      <Know open={sheet === 'know'} from={() => null} codecs={s.codecList} info={s.stationInfo} plan={s.plan} protocol={s.plan?.protocol ?? null} mode={s.mode} onClose={closeSettings} />
    </div>
  {/if}

  {#if diagEnabled && diagText}
    <pre class="diag" aria-hidden="true">{diagText}</pre>
  {/if}

  <textarea
    class="ime"
    bind:this={textInput}
    disabled={!s.canKbm}
    onkeydown={typed.keydown}
    onbeforeinput={typed.beforeinput}
    oncompositionstart={typed.compositionstart}
    oncompositionend={typed.compositionend}
    oninput={typed.input}
    onblur={onTextBlur}
    autocapitalize="off"
    autocomplete="off"
    spellcheck="false"
    aria-label={t('session.textInput')}
  ></textarea>
</div>

<style>
  .session {
    /* Hauteur de la rangée de touches au-dessus du clavier de l'appareil. */
    --keys-h: 56px;
    position: fixed;
    inset: 0;
    background: #000;
    overflow: hidden;
    user-select: none;
    -webkit-user-select: none;
  }

  /* Sous la pièce, tant que la première image n'est pas là. */
  .session.under {
    opacity: 0;
    pointer-events: none;
  }
  .session.through {
    opacity: 1;
  }

  .stage {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }

  /* Clavier ouvert : l'image au-dessus de la rangée de touches, elle-même juste au-dessus du clavier
     (variables posées par `Stage.trackViewport`). */
  .stage.kb {
    top: var(--vv-top, 0px);
    bottom: auto;
    height: calc(var(--vv-h, 100%) - var(--keys-h));
  }

  .canvas-box {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
  }

  .canvas-box :global(canvas) {
    display: block;
    outline: none;
    touch-action: none;
  }

  .touch-layer {
    position: absolute;
    inset: 0;
    display: none;
    touch-action: none;
  }

  .touch-layer.active {
    display: block;
  }

  .tcursor {
    position: fixed;
    width: 0;
    height: 0;
    pointer-events: none;
  }

  .tcursor::before {
    content: '';
    position: absolute;
    left: -7px;
    top: -7px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid #fff;
    box-shadow: 0 0 0 1px rgb(0 0 0 / 0.6);
  }

  .diag {
    position: absolute;
    left: 12px;
    bottom: 12px;
    margin: 0;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgb(0 0 0 / 0.75);
    color: #c9f2da;
    font-size: 11px;
    line-height: 1.6;
    pointer-events: none;
    z-index: 9;
  }

  /* Champ caché qui fait apparaître le clavier de l'appareil. */
  .ime {
    position: fixed;
    left: 0;
    bottom: 0;
    width: 1px;
    height: 1px;
    opacity: 0;
    padding: 0;
    border: 0;
    resize: none;
    font-size: 16px;
  }

  /* La dernière image, le temps que la suivante arrive. */
  .canvas-box :global(canvas) {
    grid-area: 1 / 1;
  }

  /* Les touches de l'ordinateur, juste au-dessus du clavier de l'appareil. */
  .ks-clavier {
    top: calc(var(--vv-top, 0px) + var(--vv-h, 100%) - var(--keys-h));
    bottom: auto;
    height: var(--keys-h);
    background: #0b1016;
  }

  .chrome {
    position: absolute;
    inset: 0;
    background: none;
    pointer-events: none;
  }

  .sheets {
    position: absolute;
    background: none;
  }
</style>
