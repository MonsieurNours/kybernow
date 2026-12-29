// Quand la barre s'ouvre et se referme au pointeur (docs/link-ui.md, « Barre de session au pointeur ») : 0,6 s contre le
// bord haut de l'image, à 2 points au plus, page au premier plan, souris ni capturée ni enfoncée ; elle se referme 0,4 s
// après que le pointeur l'a quittée, jamais sous un panneau ouvert ni pendant qu'on s'en sert au clavier. Avec le
// « Bouton flottant », le bord haut n'ouvre rien. Au toucher, la poignée suffit.

import { hasTouchScreen, isTouch } from './device'

interface Bar {
  openBar(): void
  closeBar(): void
  isOpen(): boolean
  current(): unknown
}

const REACH = 2
const DWELL = 600
const LEAVE = 400
/** La zone du bord haut : la largeur de la barre des maquettes, ou toute la fenêtre. */
const ZONE = 1040
/** Le trait se voit tant que le pointeur bouge, puis ce temps-là. */
const SEEN = 1600

/** Appareil tactile sans souris : le trait reste, la page n'a que les doigts. */
const mouseless = hasTouchScreen && typeof matchMedia === 'function' && !matchMedia('(any-pointer: fine)').matches

export class Reveal {
  /** Le trait du bord haut se voit. */
  edge = $state(mouseless && !isTouch)
  /** Le pointeur est capturé (souris des jeux). */
  locked = $state(typeof document !== 'undefined' && !!document.pointerLockElement)
  /** Bouton flottant : le bord haut n'ouvre rien. */
  button = false
  private dwell: ReturnType<typeof setTimeout> | null = null
  private leaving: ReturnType<typeof setTimeout> | null = null
  private fading: ReturnType<typeof setTimeout> | null = null
  /** Un clic au bord (un onglet de l'ordinateur), ou la barre qui vient de se fermer : il faut d'abord le quitter. */
  private armed = true

  constructor(
    private bar: () => Bar | null,
    private live: () => boolean,
  ) {}

  private stop(which: 'dwell' | 'leaving') {
    const timer = this[which]
    if (timer) clearTimeout(timer)
    this[which] = null
  }

  move(e: PointerEvent) {
    const bar = this.bar()
    if (isTouch || e.pointerType === 'touch' || !bar || !this.live()) return
    if (!mouseless) {
      if (!this.edge) this.edge = true
      if (this.fading) clearTimeout(this.fading)
      this.fading = setTimeout(() => (this.edge = false), SEEN)
    }
    if (this.button) return
    if (bar.isOpen()) {
      const el = document.querySelector<HTMLElement>('.ks-barre')
      const out = !!el && e.clientY > el.getBoundingClientRect().bottom + 24
      const keyed = !!el?.closest('.padded') || (el?.contains(document.activeElement) && document.activeElement?.matches(':focus-visible'))
      if (!out || bar.current() || keyed) this.stop('leaving')
      else
        this.leaving ??= setTimeout(() => {
          this.leaving = null
          if (!bar.current()) bar.closeBar()
        }, LEAVE)
      return
    }
    const at = e.clientY >= 0 && e.clientY <= REACH && Math.abs(e.clientX - innerWidth / 2) <= Math.min(ZONE, innerWidth) / 2
    if (!at) this.armed = true
    if (e.buttons) this.armed = false
    if (!at || !this.armed || this.locked || !document.hasFocus()) return this.stop('dwell')
    this.dwell ??= setTimeout(() => {
      this.dwell = null
      this.armed = false
      if (this.live() && !this.locked && !this.button && document.hasFocus()) this.bar()?.openBar()
    }, DWELL)
  }

  /** Un bouton enfoncé au bord : le clic va à l'ordinateur. */
  down(e: PointerEvent) {
    if (e.clientY <= REACH) this.armed = false
    this.stop('dwell')
  }
  /** Le pointeur sort de la page. */
  leave() {
    this.stop('dwell')
  }

  lock() {
    this.locked = !!document.pointerLockElement
    if (this.locked) this.stop('dwell')
  }

  destroy() {
    this.stop('dwell')
    this.stop('leaving')
    if (this.fading) clearTimeout(this.fading)
  }
}
