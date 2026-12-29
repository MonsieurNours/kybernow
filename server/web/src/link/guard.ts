// Garde des entrées. Le moteur de Kyber écoute les boutons de la souris sur
// toute la fenêtre (`window`, en propagation) et le clavier sur `document`,
// sans regarder la cible ni le focus. Installée avant lui, en capture :
// - elle ne lui laisse que les appuis de souris qui visent l'image (un clic
//   dans la barre de session cliquerait aussi sur l'ordinateur, sous la barre) ;
// - elle suit les touches et les boutons enfoncés, et les relâche sur
//   l'ordinateur quand la page perd la main (autre fenêtre, onglet masqué,
//   souris rendue) : sinon Maj, Alt ou un clic resteraient tenus là-bas ;
// - elle remet la molette en pixels, 120 par cran (`wheel.ts`) : le moteur
//   ignore tout `deltaMode` autre que DOM_DELTA_PIXEL (Firefox compte en
//   lignes : sa molette serait muette) ; et sur la couche tactile, qui
//   recouvre la toile, la molette n'atteindrait pas le moteur (il l'écoute
//   sur la toile). Face à une Station Windows, elle retourne l'horizontale ;
// - face à une Station Mac, avec « Ctrl agit comme ⌘ », elle échange Ctrl et
//   ⊞ des touches tapées (`keyswap.ts`) : le moteur ne voit pas la frappe
//   d'origine, mais sa copie au code échangé.
//
// `click` et `auxclick` ne sont pas arrêtés : le moteur ne les lit pas, et les
// arrêter en capture sur `window` couperait aussi les boutons de la page.

import { isWindowsChromium } from './device'
import { keyOfCode, missingModifiers, otherSide, outgoingCode } from './keyswap'
import { wheelScale, wheelSign } from './wheel'

interface GuardOptions {
  /** La cible est-elle l'image (toile ou couche tactile) ? */
  isVideo: (t: EventTarget | null) => boolean
  /** La cible est-elle une commande de la page (barre, panneau, réglages) ? Ce qu'on y tape et y vise reste à la page. */
  isOwn?: (t: EventTarget | null) => boolean
  /** La toile, où renvoyer les relâchements. */
  canvas: () => HTMLElement | null
  /** Après un relâchement général (modificateurs collants à oublier). */
  onRelease: () => void
  /** Ce que cette session peut envoyer à l'ordinateur (tout, pour l'hôte). */
  allowed?: () => { keyboard: boolean; mouse: boolean }
  /** « Ctrl agit comme ⌘ » en vigueur (face à une Station Mac, hôte seulement), lu à chaque touche. */
  swapControl?: () => boolean
  /** Le système de la Station (`platform` de `/api/session`) : le sens de sa molette horizontale. */
  platform?: () => string
}

let options: GuardOptions | null = null

/** Boutons enfoncés sur l'image : leur relâchement part à l'ordinateur, où
 * que la souris soit lâchée (sinon le bouton resterait enfoncé là-bas). */
const buttons = new Set<number>()

/** Touches enfoncées, par `code` envoyé (ce que lit le moteur), avec leur `key`. */
const keys = new Map<string, string>()

function rights() {
  return options?.allowed?.() ?? { keyboard: true, mouse: true }
}

/** `releaseAll` est en train de relâcher : ses relâchements (touches, boutons) passent même sans le droit
 * qui vient d'être repris, pour que le moteur n'en garde rien d'enfoncé (Kyber relâche de son côté). */
let releasing = false

/** Modificateurs envoyés par un clic, au côté supposé : relâchés aussi quand c'est l'autre côté qui se lève. */
const assumed = new Set<string>()

/** Les modificateurs tenus avec le clic que l'ordinateur n'a pas (Ctrl enfoncée avant que la page ait le clavier :
 * le moteur ignore ses répétitions) partent d'abord, sinon Ctrl + clic arriverait en clic seul (docs/link-ui.md,
 * « Modificateurs et clics »). Le navigateur ne dit pas le côté : la gauche. AltGr s'annonce aussi comme Ctrl. */
function pressHeldModifiers(e: MouseEvent) {
  if (!rights().keyboard) return
  for (const code of missingModifiers(e, e.getModifierState('AltGraph'), (c) => keys.has(c), options?.swapControl?.() ?? false)) {
    assumed.add(code)
    sendModifier('keydown', code)
  }
}

function sendModifier(type: 'keydown' | 'keyup', code: string) {
  const target = options?.canvas() ?? document.body
  target.dispatchEvent(new KeyboardEvent(type, { key: keyOfCode(code), code, bubbles: true, cancelable: true }))
}

function onMouseButton(e: MouseEvent) {
  if (!rights().mouse && !releasing) {
    e.stopImmediatePropagation()
    return
  }
  if (e.type === 'mousedown') {
    if (options?.isVideo(e.target)) {
      if (e.isTrusted) pressHeldModifiers(e)
      buttons.add(e.button)
      return
    }
  } else if (buttons.delete(e.button)) {
    return
  }
  e.stopImmediatePropagation()
}

/** Mouvements d'un invité sans souris, ou au-dessus d'une commande de la page : le moteur ne les voit pas. */
function onMouseMove(e: MouseEvent) {
  if (!rights().mouse || options?.isOwn?.(e.target)) e.stopImmediatePropagation()
}

function onKey(e: KeyboardEvent) {
  if (releasing) return
  if (options?.isOwn?.(e.target)) {
    // Enfoncée sur l'image, relâchée sur la barre : l'ordinateur doit la voir remonter.
    if (e.type === 'keyup' && keys.has(e.code)) sendRelease(e)
    return
  }
  if (!rights().keyboard) {
    // Le moteur écoute `document` : l'arrêter ici suffit, et les autres
    // écouteurs de `window` (raccourci de la barre) restent servis.
    e.stopPropagation()
    return
  }
  if (!e.code) return
  // Touche tapée (pas une copie de la page) : Ctrl et ⊞ échangés au besoin.
  if (e.isTrusted) {
    const pressed = e.type === 'keydown'
    const out = outgoingCode(e.code, pressed, options?.swapControl?.() ?? false, (c) => keys.has(c))
    if (!pressed) {
      const guess = [otherSide(out), otherSide(e.code)].find((c) => assumed.has(c) && !keys.has(otherSide(c)))
      if (guess) sendModifier('keyup', guess)
    }
    if (out !== e.code) {
      forward(e, out)
      return
    }
  }
  if (e.type === 'keydown') keys.set(e.code, e.key)
  else {
    keys.delete(e.code)
    assumed.delete(e.code)
  }
}

function sendRelease(e: KeyboardEvent) {
  const target = options?.canvas() ?? document.body
  target.dispatchEvent(new KeyboardEvent('keyup', { key: e.key, code: e.code, location: e.location, bubbles: true, cancelable: true }))
}

/** Une touche tapée dans la barre s'arrête au document, où le moteur écoute : posé avant lui, après la page. */
function keepOwn(e: KeyboardEvent) {
  if (options?.isOwn?.(e.target)) e.stopImmediatePropagation()
}

/** Le moteur reçoit la touche sous le code `code` : la frappe d'origine
 * s'arrête ici (les autres écouteurs de `window`, raccourci de la barre
 * compris, la voient encore), sa copie part de la toile et repasse par
 * `onKey`, qui la note. Sans modificateurs : le moteur ne lit que le code, et
 * le raccourci de la barre ne doit pas la prendre pour un Ctrl. */
function forward(e: KeyboardEvent, code: string) {
  e.stopPropagation()
  e.preventDefault()
  // Le moteur ignore les répétitions.
  if (e.repeat) return
  const target = options?.canvas() ?? document.body
  target.dispatchEvent(new KeyboardEvent(e.type, { key: keyOfCode(code), code, location: e.location, bubbles: true, cancelable: true }))
}

function onWheel(e: WheelEvent) {
  if (!options || !options.isVideo(e.target)) return
  if (!rights().mouse) {
    e.stopImmediatePropagation()
    return
  }
  if (!e.isTrusted) return
  const canvas = options.canvas()
  if (!canvas) return
  // `deltaMode` lu en premier : Firefox garde alors les lignes d'une molette
  // (et les pixels d'un pavé tactile) au lieu d'un compte approché.
  const mode = e.deltaMode
  const k = wheelScale(mode, isWindowsChromium, window.innerHeight)
  const kx = k * wheelSign(options.platform?.() ?? '')
  if (mode === WheelEvent.DOM_DELTA_PIXEL && k === 1 && (kx === 1 || !e.deltaX) && e.target === canvas) return
  e.preventDefault()
  e.stopImmediatePropagation()
  canvas.dispatchEvent(
    new WheelEvent('wheel', {
      bubbles: true,
      cancelable: true,
      clientX: e.clientX,
      clientY: e.clientY,
      deltaX: e.deltaX * kx,
      deltaY: e.deltaY * k,
      deltaMode: WheelEvent.DOM_DELTA_PIXEL,
      ctrlKey: e.ctrlKey,
      shiftKey: e.shiftKey,
      altKey: e.altKey,
      metaKey: e.metaKey,
    }),
  )
}

const MENU_KEYS = ['MetaLeft', 'MetaRight', 'AltLeft', 'AltRight']

/** Relâche sur l'ordinateur tout ce que la page y tient enfoncé. */
export function releaseAll() {
  const target = options?.canvas() ?? document.body
  const key = (type: 'keydown' | 'keyup', code: string, k: string) =>
    target.dispatchEvent(new KeyboardEvent(type, { key: k, code, bubbles: true, cancelable: true }))
  // ⊞ ou Alt relâché seul ouvre le menu Démarrer ou la barre de menus de
  // l'app : un appui sur Ctrl entre les deux l'en empêche (comme AutoHotkey).
  if (MENU_KEYS.some((c) => keys.has(c)) && !keys.has('ControlLeft') && !keys.has('ControlRight')) {
    key('keydown', 'ControlLeft', 'Control')
    key('keyup', 'ControlLeft', 'Control')
  }
  releasing = true
  try {
    for (const [code, k] of [...keys]) key('keyup', code, k)
    keys.clear()
    assumed.clear()
    for (const button of [...buttons]) {
      target.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, cancelable: true, button, buttons: 0 }))
    }
    buttons.clear()
  } finally {
    releasing = false
  }
  options?.onRelease()
}

function onBlur() {
  releaseAll()
}

function onVisibility() {
  if (document.visibilityState === 'hidden') releaseAll()
}

function onPointerLock() {
  if (!document.pointerLockElement) releaseAll()
}

export function installInputGuard(o: GuardOptions) {
  options = o
  window.addEventListener('mousedown', onMouseButton, true)
  window.addEventListener('mouseup', onMouseButton, true)
  window.addEventListener('mousemove', onMouseMove, true)
  window.addEventListener('keydown', onKey, true)
  window.addEventListener('keyup', onKey, true)
  document.addEventListener('keydown', keepOwn)
  document.addEventListener('keyup', keepOwn)
  window.addEventListener('wheel', onWheel, { capture: true, passive: false })
  window.addEventListener('blur', onBlur)
  document.addEventListener('visibilitychange', onVisibility)
  document.addEventListener('pointerlockchange', onPointerLock)
}

export function removeInputGuard() {
  window.removeEventListener('mousedown', onMouseButton, true)
  window.removeEventListener('mouseup', onMouseButton, true)
  window.removeEventListener('mousemove', onMouseMove, true)
  window.removeEventListener('keydown', onKey, true)
  window.removeEventListener('keyup', onKey, true)
  document.removeEventListener('keydown', keepOwn)
  document.removeEventListener('keyup', keepOwn)
  window.removeEventListener('wheel', onWheel, true)
  window.removeEventListener('blur', onBlur)
  document.removeEventListener('visibilitychange', onVisibility)
  document.removeEventListener('pointerlockchange', onPointerLock)
  buttons.clear()
  keys.clear()
  assumed.clear()
  options = null
}
