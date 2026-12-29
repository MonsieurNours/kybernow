<!--
  Session dans le navigateur : la page de l'image. La session elle-même (connexion, replis, fin) est
  dans livesession.svelte.ts, l'invité, le prêt, l'enregistrement, le micro et les mesures dans leurs
  modules ; la barre au pointeur (SessionBar, ses Statistiques) et celle du toucher (TouchBar) dans
  leurs composants. Ici : la toile et la couche tactile, le clavier de l'appareil et sa rangée de
  touches, les avis, le bandeau PyroWave, les panneaux « Partager » et « Prêter l'ordinateur… », le
  bouton flottant (« Menu de session »), les raccourcis, et ce qui suit la page (focus, onglet masqué,
  fermeture). Rien ne s'affiche par-dessus l'image quand elle arrive (docs/link-ui.md).
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import Mark from '../lib/Mark.svelte'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import Icon from '../lib/Icon.svelte'
  import { applyKeys, AutoKeyboard, type Keys, type Said } from './autokeyboard'
  import { PointerBar } from './bar.svelte'
  import { buttonCorner, buttonPlace, clampCorner, DRAG_SLOP, placeOf, saveButtonPlace, sessionMenu } from './floatmenu.svelte'
  import type { BorrowStart } from './lend'
  import { hasKeyboardLock, hasTouchScreen, isAppleDevice, isTouch } from './device'
  import { connecting, dive, leave, room, setLive } from './dive.svelte'
  import { diag, diagEnabled, installDiag, watchDiag } from './diag'
  import { isFixedEngine } from './engine'
  import { gamepadsChanged, installGamepadGate, realGamepads, removeGamepadGate } from './gamepads'
  import { installInputGuard, releaseAll, removeInputGuard } from './guard'
  import { allowPackets, engineInputs, forgetInputSocket, injected, watchInputSocket } from './inputs'
  import { MAC_FORCE_QUIT, sendCombo } from './keysmenu'
  import { installAbsoluteMouse, installPointerGate, isRemoteCursorHidden, releasePointer, removeAbsoluteMouse, removePointerGate, setPositionMapper } from './pointer'
  import type { Prefs, TouchMode } from './prefs'
  import { onGpuLost } from './pyrowave/stats'
  import { LiveSession } from './livesession.svelte'
  import type { GuestStart } from './share'
  import { canvas, Stage } from './stage'
  import { MAC_SPECIAL_LABELS, SPECIAL_KEYS, TEXT_ATTRIBUTE, TouchInput, TypedText, sendKey } from './touch'
  import LendAsk from './LendAsk.svelte'
  import LendBox from './LendBox.svelte'
  import SessionBar from './SessionBar.svelte'
  import IdleNotice from './IdleNotice.svelte'
  import { watchPresence } from './presence'
  import SessionStats from './SessionStats.svelte'
  import ShareBox from './ShareBox.svelte'
  import TouchBar from './TouchBar.svelte'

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
    onEnd,
    onLendEnd = () => {},
  }: {
    hostname: string
    prefs: Prefs
    guest?: GuestStart | null
    borrow?: BorrowStart | null
    onEnd: () => void
    onLendEnd?: (error: string | null, over: boolean) => void
  } = $props()

  let sessionEl: HTMLElement
  let textInput: HTMLTextAreaElement
  let fullscreen = $state(!!document.fullscreenElement)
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
  /** Le dernier appui sur le trait du haut est un doigt (la barre attend alors un temps sans toucher). */
  let edgeTouch = false

  // La session, fixée pour toute la durée de la page (rôle compris).
  const s = new LiveSession({
    hostname: () => hostname,
    prefs: () => prefs,
    guest: untrack(() => guest),
    borrow: untrack(() => borrow),
    onEnd: () => onEnd(),
    onLendEnd: (error, over) => onLendEnd(error, over),
    view: {
      freshCanvas: () => stage.freshCanvas(),
      fit: () => stage.fit(),
      textInput: () => textInput ?? null,
      firstImage,
      textField: onTextField,
      closeChrome: () => bar.reset(),
    },
  })
  const stage = new Stage(() => s.canvasSize)
  const bar = new PointerBar(s)
  // Les étapes, l'échec et la fin s'écrivent dans la pièce, à côté du bloc (Room.svelte) ; la session vient dessous
  // et se dévoile à sa première image.
  setLive(s)
  $effect(() => {
    const now = s.phase === 'live' && !s.guest?.switching ? 'live' : s.phase === 'ended' ? 'ended' : 'connecting'
    untrack(() => (now === 'live' ? dive() : now === 'ended' ? leave() : connecting()))
  })
  /** Le haut des panneaux et des avis : sous la barre, même sur deux lignes (téléphone, petite fenêtre). */
  const underBar = $derived((isTouch ? bar.touchOpen : bar.visible && !bar.place) ? Math.max(80, bar.height + 26) : 80)
  /** Colonne ouverte par le bouton flottant : les panneaux (partage, prêt, statistiques) à côté d'elle, du
   * même côté, alignés sur son haut ; sans la place à côté, par-dessus l'image, centrés. */
  const columnPanel = $derived.by(() => {
    const p = bar.visible ? bar.place : null
    if (!p) return null
    const right = bar.hostWidth - (p.left + bar.width + 12) - 16
    const left = p.left - 12 - 16
    const side = p.side === 'right' ? (right >= 360 || right >= left ? 'right' : 'left') : left >= 360 || left >= right ? 'left' : 'right'
    const room = side === 'right' ? right : left
    if (room < 360) return { top: 16, x: null, shift: null, room: null }
    return side === 'right'
      ? { top: p.top, x: p.left + bar.width + 12, shift: '0 0', room }
      : { top: p.top, x: p.left - 12, shift: '-100% 0', room }
  })
  const panelTop = $derived(columnPanel ? columnPanel.top : null)

  // ——— Bouton flottant (docs/link-ui.md, « Bouton flottant ») ———

  /** « Menu de session » de cet ordinateur : le bouton remplace le geste du bord haut, tout de suite. */
  const floating = $derived(!isTouch && sessionMenu(s.hostname) === 'button')
  $effect(() => {
    bar.buttonMode = floating
  })
  /** Montré avec la souris du bureau ; caché quand le pointeur est capturé (souris des jeux). Barre ouverte, il
   * reste à sa place, inversé (retour du 15/12/2026 : une pastille qui disparaissait au clic surprenait). */
  const buttonShown = $derived(floating && s.phase === 'live' && !bar.pointerLocked && !(s.canKbm && s.controls.gameMouse))
  /** Le bouton glissé, en cours (sa place n'est gardée qu'au relâchement). */
  let dragCorner = $state<{ left: number; top: number } | null>(null)
  /** Coin haut gauche du bouton, ramené dans l'image si la fenêtre rétrécit. */
  const buttonAt = $derived(dragCorner ?? buttonCorner(buttonPlace(s.hostname), bar.hostWidth, bar.hostHeight))
  /** À sa place de départ, le bouton pousse la pastille de l'enregistrement à côté de lui. */
  const buttonAtStart = $derived(buttonShown && !dragCorner && !buttonPlace(s.hostname))
  let floatButton = $state<HTMLButtonElement | null>(null)
  let drag: { id: number; x: number; y: number; left: number; top: number; moved: boolean } | null = null
  /** Le clic qui suit un glissement ne doit pas ouvrir la barre. */
  let dragged = false

  /** Pendant un glissement, les mouvements de la souris ne vont pas à l'ordinateur (ses boutons non plus :
   * la garde ne laisse passer que les appuis sur l'image). Après celui de la garde et de `pointer.ts`. */
  function holdMove(e: MouseEvent) {
    e.stopImmediatePropagation()
  }

  function buttonDown(e: PointerEvent) {
    if (e.button !== 0) return
    // Pas de focus au clic : Espace ou Entrée, tapés ensuite pour l'ordinateur, ne rouvriraient pas la barre.
    e.preventDefault()
    dragged = false
    floatButton?.setPointerCapture(e.pointerId)
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, left: buttonAt.left, top: buttonAt.top, moved: false }
    window.addEventListener('mousemove', holdMove, true)
  }

  function buttonMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return
    const dx = e.clientX - drag.x
    const dy = e.clientY - drag.y
    if (!drag.moved && Math.hypot(dx, dy) <= DRAG_SLOP) return
    drag.moved = true
    dragCorner = clampCorner(drag.left + dx, drag.top + dy, bar.hostWidth, bar.hostHeight)
  }

  /** Relâché : après un glissement, la place est gardée pour cet ordinateur sur cet appareil. */
  function buttonUp(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return
    window.removeEventListener('mousemove', holdMove, true)
    dragged = drag.moved
    drag = null
    if (dragged && dragCorner) saveButtonPlace(s.hostname, placeOf(dragCorner.left, dragCorner.top, bar.hostWidth, bar.hostHeight))
    dragCorner = null
    // Glissé barre ouverte : la colonne suit le bouton à sa nouvelle place.
    if (dragged && bar.visible && bar.anchor) tick().then(() => (bar.anchor = buttonRect() ?? bar.anchor))
  }

  /** Le bouton, en points depuis le coin haut gauche de la session (la colonne s'ouvre à côté). */
  function buttonRect() {
    const r = floatButton?.getBoundingClientRect()
    if (!r) return null
    const host = sessionEl.getBoundingClientRect()
    return { left: r.left - host.left, right: r.right - host.left, top: r.top - host.top, bottom: r.bottom - host.top }
  }

  /** Un clic (ou Entrée, Espace au clavier) ouvre la barre en colonne, à côté du bouton ; barre ouverte, il la
   * referme, comme Échap (ses menus avec). Il ne part pas à l'ordinateur. */
  function buttonClick() {
    if (dragged) {
      dragged = false
      return
    }
    if (bar.visible) {
      bar.close()
      bar.hide()
      return
    }
    const r = buttonRect()
    if (r) bar.show(false, r)
  }

  /** Barre ouverte par le bouton : un clic sur l'image ou Échap la referme (le clic et la touche vont aussi
   * à l'ordinateur, comme d'habitude). */
  function closeAnchored(e: Event) {
    if (!bar.visible || !bar.place || bar.menu) return
    if (e instanceof KeyboardEvent ? e.key === 'Escape' : e.target === canvas() || e.target === stage.touchLayer) bar.hide()
  }
  s.metrics.visible = () => bar.visible || bar.menu === 'stats' || bar.touchOpen
  s.metrics.detailed = () => bar.menu === 'stats'

  /** Première image : la toile prend le clavier ; le pointeur du pavé tactile part du centre (sa couche
   * était masquée quand il a été placé). */
  function firstImage() {
    canvas()?.focus()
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
      if (bar.menu === 'keys' || bar.menu === 'mouse') bar.close()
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
    else await document.documentElement.requestFullscreen({ navigationUI: 'hide' }).catch(() => {})
  }

  async function onFullscreenChange() {
    fullscreen = !!document.fullscreenElement
    stage.forgetRect()
    // Plein écran : toutes les touches vont à l'ordinateur (Chrome, Edge).
    if (fullscreen && hasKeyboardLock && s.canKbm) await (navigator as any).keyboard.lock().catch(() => {})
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
    bar.touchOpen = false
    bar.guide = false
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

  /** Ctrl + Alt + Maj : la barre, et la souris rendue ; avec une lettre, les raccourcis de la session
   * (docs/link-ui.md : D se déconnecter, F plein écran, M souris, R enregistrer, S statistiques, V micro). */
  function shortcut(e: KeyboardEvent) {
    if (!(e.ctrlKey && e.altKey && e.shiftKey)) return
    if (['Control', 'Alt', 'Shift'].includes(e.key)) {
      releasePointer()
      bar.toggleVisible()
      return
    }
    const actions: Record<string, (() => void) | null> = {
      KeyD: () => void s.quit(),
      KeyF: () => void toggleFullscreen(),
      KeyM: s.canKbm ? () => s.controls.toggleMouse() : null,
      KeyR: s.hosting && s.recording.state ? () => void s.recording.toggle(false) : null,
      KeyS: isTouch ? null : () => bar.toggle('stats'),
      KeyV: s.mic.shown ? () => s.mic.toggle(false) : null,
    }
    const run = s.phase === 'live' ? actions[e.code] : null
    if (!run) return
    e.preventDefault()
    e.stopPropagation()
    if (!e.repeat) run()
  }

  onMount(() => {
    installDiag()
    // Avant le moteur : seuls les clics sur l'image partent à l'ordinateur, et tout ce qui y est tenu
    // enfoncé est relâché quand la page perd la main.
    // Avant la garde : elle arrête les événements.
    const stopPresence = watchPresence(s.idle.presence, realGamepads)
    installInputGuard({
      isVideo: (target) => target === canvas() || (!!stage.touchLayer && target === stage.touchLayer),
      canvas,
      onRelease: () => {
        if (mods.size) mods = new Set()
      },
      allowed: () => ({ keyboard: s.canKbm, mouse: s.canKbm }),
      // Un clavier d'Apple a sa touche ⌘ : elle part comme ⌘, sans échange.
      swapControl: () => s.stationMac && !isAppleDevice && prefs.controlAsCommand,
      platform: () => i18n.platform,
    })
    installPointerGate(() => s.controls.pointerAllowed())
    installAbsoluteMouse()
    watchInputSocket()
    if (s.guest) installGamepadGate(() => s.canPlay)
    setPositionMapper(stage.position)
    bar.host = sessionEl
    void s.start()
    // Un invité signale sa présence dès l'arrivée : sans nouvelles pendant 20 s, il sort du partage. Celui
    // d'un ami part avec la réponse de `borrow` (son secret et son rythme).
    if (s.g) s.heartbeat.start({ guest: s.g.join.guest })
    else if (!s.b) s.learnStation()

    const timers = [
      // Le temps qui reste au prêt d'un ami (« Encore 1 h 20 »).
      setInterval(() => s.borrowing?.tick(), 10_000),
      // Le temps de l'enregistrement, chaque seconde (barre fermée comprise).
      setInterval(() => s.recording.tick(), 1000),
      setInterval(() => s.idle.tick(), 1000),
      // Souris « Auto » de l'hôte.
      setInterval(() => void s.controls.pollForeground(), 1000),
      setInterval(() => s.metrics.halfSecond(), 500),
      setInterval(() => s.metrics.second(), 1000),
      // La latence du signal de vie (le Worker envoie la dernière connue).
      setInterval(() => s.updateBeat(), 5000),
      setInterval(() => s.phase === 'live' && !s.g && !s.b && void s.refreshTicket(), 3_600_000),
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

    const onBlur = () => {
      bar.pageFocused = false
      bar.cancelDwell()
    }
    const onFocus = () => (bar.pageFocused = true)
    const onLockChange = () => {
      bar.pointerLocked = !!document.pointerLockElement
      if (bar.pointerLocked) bar.cancelDwell()
    }
    bar.pageFocused = document.hasFocus()
    const resize = () => {
      stage.fit()
      stage.forgetRect()
      void bar.relayout()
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
      [window, 'blur', onBlur],
      [window, 'focus', onFocus],
      [document, 'pointerlockchange', onLockChange],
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
      [window, 'pointerdown', closeAnchored],
      [window, 'keydown', closeAnchored],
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

    return () => {
      setLive(null)
      leave()
      stopPresence()
      offGpuLost()
      for (const timer of timers) clearInterval(timer)
      stopDiag()
      for (const [target, type, fn, capture] of listen) target?.removeEventListener(type, fn, capture)
      window.removeEventListener('mousemove', holdMove, true)
      s.destroy()
      bar.destroy()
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

<div class="legacy">
<div class="session" class:touch={isTouch} class:under={room.scene !== 'session'} class:through={room.through} style:--under-bar="{underBar}px" style:--panel-top={panelTop != null ? `${panelTop}px` : null} style:--panel-left={columnPanel?.x != null ? `${columnPanel.x}px` : null} style:--panel-shift={columnPanel?.shift ?? null} style:--panel-room={columnPanel?.room != null ? `${columnPanel.room}px` : null} bind:clientWidth={bar.hostWidth} bind:clientHeight={bar.hostHeight} style:--keys-open={keyboardOpen ? 'calc(100% - var(--vv-h, 100%) - var(--vv-top, 0px) + var(--keys-h))' : null} bind:this={sessionEl} onpointermove={(e) => bar.onPointerMove(e)} onpointerdown={(e) => bar.onPointerDown(e)} onpointerleave={(e) => bar.onPointerLeave(e)} role="application" aria-label={t('session.aria', { host: s.hostname })}>
  <div class="stage" class:kb={keyboardOpen} bind:this={stage.el} oncontextmenu={(e) => e.preventDefault()} role="presentation">
    <div class="canvas-box" bind:this={stage.box}></div>
    <div class="touch-layer" class:active={hasTouchScreen && s.phase === 'live' && s.canKbm} bind:this={stage.touchLayer}></div>
    {#if cursor && s.phase === 'live'}
      <div class="tcursor" style="left: {cursor.x}px; top: {cursor.y}px" aria-hidden="true"></div>
    {/if}
  </div>

  {#if s.phase === 'live'}<IdleNotice idle={s.idle} />{/if}

  {#if s.phase === 'live' && (s.reconnecting || s.notice)}
    <div class="toast frost" role="status">{s.reconnecting || s.notice}</div>
  {/if}

  {#if s.phase === 'live' && s.pyroBanner}
    <!-- PyroWave sans câble connu ou par le relais : au début de la session, 8 s (docs/link-ui.md, « PyroWave »). -->
    <div class="pwbanner frost" class:below={!!(s.reconnecting || s.notice)} role="status">
      <div class="pwtext">
        <strong>{s.pyroBanner === 'relay' ? t('session.pyrowave.titleRelay') : t('session.pyrowave.titleNetwork')}</strong>
        <span>{s.pyroBanner === 'relay' ? t('session.pyrowave.textRelay') : t('session.pyrowave.textNetwork')}</span>
      </div>
      <button type="button" class="pwswitch" onclick={() => s.leavePyroWave()}>{t('session.pyrowave.switch', { format: s.autoFormat() })}</button>
      <button type="button" class="pwclose" aria-label={t('session.pyrowave.close')} onclick={() => s.hidePyroBanner()}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
  {/if}

  {#if s.phase === 'live' && s.controls.soundBlocked && prefs.audio && !s.controls.muted}
    <button type="button" class="sound frost" onpointerdown={(e) => e.preventDefault()} onclick={() => s.controls.unlockSound()}>
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9h4l5-4v14l-5-4H4z" /><path d="M17 9a4 4 0 0 1 0 6" /><path d="M19.5 6.5a8 8 0 0 1 0 11" /></svg>
      {isTouch ? t('session.sound.tap') : t('session.sound.click')}
    </button>
  {/if}

  {#if s.phase === 'live' && s.recording.state?.active && (isTouch ? !bar.touchOpen : !bar.visible)}
    <!-- Barre fermée : la pastille reste là, toujours visible (tout le monde dans la session le voit). -->
    <div class="recfloat" class:aside={buttonAtStart} role="status" aria-label={s.g ? s.recording.hint : s.recording.pill}>
      <span class="beat" aria-hidden="true"></span>
      <span class="mono">{s.g ? s.recording.pill : s.recording.time}</span>
    </div>
  {/if}

  {#if !isTouch && s.phase === 'live'}
    {#if bar.edgeShown}
      <!-- Le trait du bord haut, touchable aussi (docs/link-ui.md, « Barre de session au pointeur »). -->
      <button type="button" class="edge" aria-label={t('session.bar.show')} title={t('session.bar.showHint')} onpointerdown={(e) => (edgeTouch = e.pointerType === 'touch')} onclick={() => bar.show(edgeTouch)}><span></span></button>
    {/if}
    {#if buttonShown}
      <!-- Le bouton flottant : un clic ouvre la barre, un glissement le déplace (docs/link-ui.md). -->
      <button
        type="button"
        class="floatmenu"
        class:dragging={!!dragCorner}
        class:open={bar.visible}
        aria-expanded={bar.visible}
        style:left="{buttonAt.left}px"
        style:top="{buttonAt.top}px"
        aria-label={bar.visible ? t('session.bar.hide') : t('session.bar.show')}
        title={t('session.bar.floating')}
        bind:this={floatButton}
        onpointerdown={buttonDown}
        onpointermove={buttonMove}
        onpointerup={buttonUp}
        onpointercancel={buttonUp}
        onclick={buttonClick}
        oncontextmenu={(e) => e.preventDefault()}
      >
        <Mark size={20} state="now" lit />
      </button>
    {/if}
    <SessionBar {s} {bar} {fullscreen} ontogglefullscreen={toggleFullscreen} />
    {#if bar.menu === 'stats'}
      <SessionStats {s} onclose={() => bar.close()} />
    {/if}
  {/if}

  <!-- Tactile : languette, barre compacte, clavier -->
  {#if isTouch && s.phase === 'live'}
    <TouchBar {s} {bar} {touchMode} onmode={setTouchMode} onkeyboard={openKeyboard} />
    {#if !keyboardOpen}
      {#if s.canKbm && !bar.menu}
        <button type="button" class="fab frost" onpointerdown={(e) => e.preventDefault()} onclick={openKeyboard} aria-label={t('session.touch.openKeyboard')}>
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="6" width="20" height="12" rx="2" /><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8" /></svg>
        </button>
      {/if}
      {#if keyboardOffer && s.canKbm && !bar.menu}
        {@const offer = keyboardOffer}
        <!-- Sous le champ touché ; au-dessus s'il est en bas de l'écran. -->
        <button
          type="button"
          class="kboffer frost"
          style:left="clamp(12px, {offer.x}px, calc(100% - 150px))"
          style:top={offer.y + 90 > window.innerHeight ? `${Math.max(12, offer.y - 74)}px` : `${offer.y + 26}px`}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => showKeyboard(offer.keys)}
        >
          <Icon name="keyboard" size={18} stroke={1.7} />
          {t('session.touch.keyboard')}
        </button>
      {/if}
    {:else}
      <div class="keys" role="toolbar" aria-label={t('session.touch.specialKeys')}>
        {#if keyboardKeys === 'pin'}
          <!-- Le pavé de chiffres d'un iPhone n'a ni lettres ni Entrée. -->
          <button type="button" class="key" aria-label={t('session.touch.letters')} onpointerdown={(e) => e.preventDefault()} onclick={keyboardLetters}>ABC</button>
          <button type="button" class="key" aria-label={t('session.touch.enter')} onpointerdown={(e) => e.preventDefault()} onclick={() => sendKey(canvas(), 'Enter', 'Enter', new Set())}>⏎</button>
        {/if}
        {#each SPECIAL_KEYS as k (k.code)}
          <!-- Face à une Station Mac : « ⌃ », « ⌥ », « ⌘ » au lieu de « Ctrl », « Alt », « ⊞ » (mêmes touches envoyées). -->
          {@const mac = s.stationMac ? MAC_SPECIAL_LABELS[k.code] : undefined}
          <button type="button" class="key" aria-pressed={k.sticky ? mods.has(k.key) : undefined} aria-label={mac?.aria ?? k.aria} onpointerdown={(e) => e.preventDefault()} onclick={() => pressSpecial(k)}>{mac?.label ?? k.label}</button>
        {/each}
        {#if s.stationMac}
          <button type="button" class="key" onpointerdown={(e) => e.preventDefault()} onclick={() => sendCombo(canvas(), MAC_FORCE_QUIT)}>{MAC_FORCE_QUIT.label}</button>
        {:else}
          <button type="button" class="key" onpointerdown={(e) => e.preventDefault()} onclick={() => s.engine?.ctrlAltDel()}>{t('session.touch.cad')}</button>
        {/if}
        <button type="button" class="key close" aria-label={t('session.touch.closeKeyboard')} onclick={closeKeyboard}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
        </button>
      </div>
    {/if}
  {/if}

  {#if s.hosting && s.phase === 'live'}
    {@const host = s.hosting}
    {#if bar.menu === 'share'}
      <ShareBox share={host.share} support={host.shareSupport} computer={s.hostname} onshare={(view) => (host.share = view)} onclose={() => bar.close()} />
    {/if}
    {#if bar.menu === 'lend'}
      <LendBox view={host.lend} support={host.lendSupport} computer={s.hostname} ops={host.ops} onlend={(view) => (host.lend = view)} onclose={() => bar.close()} />
    {:else if host.lend && !host.accepted && !bar.menu}
      <!-- Une demande (ou le créneau d'un ami) : visible même barre fermée ; pas par-dessus un
           panneau ouvert (la pastille de « Prêter l'ordinateur… » la montre). -->
      <LendAsk view={host.lend} ops={host.ops} onlend={(view) => (host.lend = view)} onaccepted={(name) => host.acceptedBy(name)} />
    {/if}
  {/if}

  {#if diagEnabled && diagText}
    <pre class="diag mono" aria-hidden="true">{diagText}</pre>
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
</div>

<style>
  .session {
    /* Hauteur de la rangée de touches au-dessus du clavier de l'appareil. */
    --keys-h: 52px;
    position: fixed;
    inset: 0;
    background: #000;
    overflow: hidden;
    color: var(--text);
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

  .frost {
    background: rgb(9 12 17 / 0.7);
    backdrop-filter: blur(26px) saturate(1.4);
    -webkit-backdrop-filter: blur(26px) saturate(1.4);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.1), inset 0 1px 0 rgb(255 255 255 / 0.07), 0 18px 50px -12px rgb(0 0 0 / 0.7);
  }

  /* Le trait du haut : la barre au clic, sans viser le bord de l'écran. */
  .edge {
    position: absolute;
    left: 50%;
    top: 0;
    width: 220px;
    height: 18px;
    translate: -50% 0;
    padding: 0;
    border: 0;
    background: none;
    display: flex;
    justify-content: center;
    z-index: 4;
  }

  .edge span {
    width: 100%;
    height: 4px;
    border-radius: 0 0 4px 4px;
    background: rgb(255 255 255 / 0.3);
    transition:
      height 0.2s,
      background-color 0.2s;
  }

  .edge:hover span {
    height: 8px;
    background: rgb(154 140 255 / 0.7);
  }

  /* Le bouton flottant : rond, sur le fond sombre de la barre, à demi transparent, plein au survol. */
  .floatmenu {
    position: absolute;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgb(9 12 17 / 0.85);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.14), 0 6px 18px -6px rgb(0 0 0 / 0.7);
    opacity: 0.6;
    cursor: pointer;
    touch-action: none;
    transition: opacity 0.2s;
    z-index: 8;
  }

  .floatmenu:hover,
  .floatmenu:focus-visible,
  .floatmenu.dragging {
    opacity: 1;
  }

  .floatmenu.dragging {
    cursor: grabbing;
  }

  /* Barre ouverte : inversé, fond clair et symbole du fond de la barre, plein même sans survol ; un clic la
     referme. */
  .floatmenu.open {
    background: rgb(245 247 250);
    box-shadow: inset 0 0 0 1px rgb(9 13 18 / 0.18), 0 6px 18px -6px rgb(0 0 0 / 0.7);
    opacity: 1;
  }

  .floatmenu.open :global(svg) {
    filter: none;
  }

  .floatmenu.open :global(svg path) {
    fill: rgb(9 13 18);
  }

  .toast {
    position: absolute;
    left: 50%;
    translate: -50% 0;
    /* Toute la largeur avant de passer à la ligne. */
    width: max-content;
    max-width: calc(100% - 32px);
    padding: 10px 16px;
    border-radius: 12px;
    font-size: 13px;
    color: var(--text-2);
    display: flex;
    align-items: center;
    gap: 10px;
    pointer-events: none;
    top: var(--under-bar, 80px);
  }

  /* PyroWave : bandeau du début, sous l'avis s'il y en a un. */
  .pwbanner {
    position: absolute;
    left: 50%;
    translate: -50% 0;
    top: var(--under-bar, 80px);
    width: max-content;
    max-width: calc(100% - 32px);
    padding: 10px 10px 10px 16px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    box-shadow: inset 0 0 0 1px var(--warn-line);
    z-index: 3;
  }

  .pwbanner.below {
    top: calc(var(--under-bar, 80px) + 52px);
  }

  .pwtext {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--text-2);
  }

  .pwtext strong {
    color: var(--warn-text);
    font-weight: 600;
  }

  .pwswitch {
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    font-size: 13px;
    white-space: nowrap;
  }

  .pwclose {
    width: 32px;
    height: 32px;
    padding: 0;
    display: grid;
    place-items: center;
    background: none;
    color: var(--muted);
  }

  /* Son en attente d'un geste : au-dessus de tout, en bas au centre. */
  .sound {
    position: absolute;
    left: 50%;
    bottom: max(24px, env(safe-area-inset-bottom));
    translate: -50% 0;
    height: 46px;
    padding: 0 18px;
    border: 0;
    border-radius: 23px;
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text);
    font-size: 14px;
    font-weight: 600;
    z-index: 7;
  }

  /* L'enregistrement, barre fermée : la pastille rouge et son rond qui bat une fois par seconde. */
  .recfloat {
    position: absolute;
    top: max(12px, env(safe-area-inset-top));
    left: max(12px, env(safe-area-inset-left));
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 11px;
    border-radius: 14px;
    background: var(--bad-bg);
    box-shadow: inset 0 0 0 1px var(--bad-line);
    color: var(--bad-text);
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    pointer-events: none;
  }

  /* Le bouton flottant à sa place de départ : la pastille à côté de lui. */
  .recfloat.aside {
    left: calc(max(12px, env(safe-area-inset-left)) + 52px);
  }

  /* Un téléphone : sous la languette, pas dessous. */
  @media (max-width: 480px) {
    .session.touch .recfloat {
      top: max(40px, calc(env(safe-area-inset-top) + 34px));
    }
  }

  .beat {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--bad);
    flex: none;
    animation: beat 1s ease-in-out infinite;
  }

  @keyframes beat {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.35;
    }
  }

  .fab {
    position: absolute;
    right: max(20px, env(safe-area-inset-right));
    bottom: max(20px, env(safe-area-inset-bottom));
    width: 54px;
    height: 54px;
    border: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text);
    z-index: 5;
  }

  /* « Clavier », près du champ de texte touché. */
  .kboffer {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 16px;
    border: 0;
    border-radius: 22px;
    font: inherit;
    font-size: 15px;
    color: var(--text);
    z-index: 6;
  }

  .keys {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(var(--vv-top, 0px) + var(--vv-h, 100%) - var(--keys-h));
    height: var(--keys-h);
    box-sizing: border-box;
    padding: 6px max(12px, env(safe-area-inset-left));
    background: var(--ink-2);
    border-top: 1px solid #1e2832;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    z-index: 6;
  }

  .key {
    flex: none;
    height: 38px;
    min-width: 44px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: var(--ink-3);
    box-shadow: inset 0 0 0 1px #1e2832;
    color: var(--text);
    font-size: 13px;
  }

  .key[aria-pressed='true'] {
    background: rgb(154 140 255 / 0.18);
    box-shadow: inset 0 0 0 1px rgb(154 140 255 / 0.6);
  }

  /* « Fermer le clavier » reste à l'écran, les touches défilent dessous. */
  .key.close {
    position: sticky;
    right: 0;
    margin-left: auto;
    display: grid;
    place-items: center;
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

  @media (prefers-reduced-motion: reduce) {
    .beat {
      animation: none;
    }
  }
</style>
