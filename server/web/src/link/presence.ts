// La personne est-elle là ? (docs/sessions-inactives.md). Mêmes règles que le cœur des apps
// (apps/core/src/input/presence.rs) : une vraie action, même brève, compte toujours ; une touche tenue qui
// se répète, une souris ou un stick posés qui tremblent et un pointeur qui dérive tout droit, jamais. Rien
// n'est gardé de ce que fait la personne, seulement l'heure de la dernière action.

/** Le pointeur doit s'éloigner d'autant (pixels). */
const MOVED = 6
/** Sans rien pendant ce temps (ms), le mouvement suivant repart de là. */
const STILL = 3000
/** Tout droit, sans changer de cap, pendant ce temps : une dérive. */
const DRIFT = 5000
/** Même cap, à 18° près (cosinus). */
const SAME_WAY = 0.95
/** Un stick ou une gâchette bouge d'un quart de sa course, en moins d'une seconde. */
const AXIS_MOVED = 0.25
const AXIS_WITHIN = 1000
/** Pixels de défilement : un pavé posé n'en fait pas tant. */
const WHEEL_MOVED = 10

interface Run {
  way: [number, number]
  since: number
  before: number
  drift: boolean
}

export interface Pad {
  index: number
  buttons: readonly { pressed: boolean }[]
  axes: readonly number[]
}

export class Presence {
  private acted: number
  private moved = -Infinity
  private seen = false
  private held = new Set<string>()
  private at: [number, number] = [0, 0]
  private from: [number, number] = [0, 0]
  private lastMove = -Infinity
  private run: Run | null = null
  private wheel = 0
  private lastWheel = -Infinity
  private axes = new Map<string, { from: number; since: number; last: number }>()

  /** `onAct` : après chaque action comptée. `now` : une horloge qui ne recule jamais. */
  constructor(
    private onAct: () => void = () => {},
    private now: () => number = () => performance.now(),
  ) {
    this.acted = now()
  }

  /** Une vraie action : clic, toucher, texte, « Rester ». */
  act() {
    this.acted = this.now()
    this.onAct()
  }

  /** Depuis la dernière action (ms) ; 0 tant que l'image n'est jamais arrivée (chargement long). */
  idle(): number {
    return this.seen ? Math.max(0, this.now() - Math.max(this.acted, this.moved)) : 0
  }

  /** L'image est là. Celle qui revient après une coupure n'est pas une action. */
  imageShown() {
    if (this.seen) return
    this.seen = true
    this.acted = this.now()
  }

  /** Une touche ou un bouton : seul un changement compte. */
  press(code: string, pressed: boolean) {
    if (pressed === this.held.has(code)) return
    if (pressed) this.held.add(code)
    else this.held.delete(code)
    this.act()
  }

  /** La souris a bougé d'autant. */
  move(dx: number, dy: number) {
    const now = this.now()
    if (now - this.lastMove > STILL) {
      this.from = this.at
      this.run = null
    }
    this.lastMove = now
    this.at = [this.at[0] + dx, this.at[1] + dy]
    const [x, y] = [this.at[0] - this.from[0], this.at[1] - this.from[1]]
    const far = Math.hypot(x, y)
    if (far < MOVED) return
    this.from = this.at
    const way: [number, number] = [x / far, y / far]
    if (this.run && this.run.way[0] * way[0] + this.run.way[1] * way[1] >= SAME_WAY) {
      if (this.run.drift) return
      if (now - this.run.since >= DRIFT) {
        this.run.drift = true
        this.moved = this.run.before
        return
      }
    } else {
      this.run = { way, since: now, before: this.moved, drift: false }
    }
    this.moved = now
    this.onAct()
  }

  scroll(dx: number, dy: number) {
    const now = this.now()
    if (now - this.lastWheel > STILL) this.wheel = 0
    this.lastWheel = now
    this.wheel += dx + dy
    if (Math.abs(this.wheel) < WHEEL_MOVED) return
    this.wheel = 0
    this.act()
  }

  pad(pad: Pad) {
    const now = this.now()
    pad.buttons.forEach((b, i) => this.press(`pad ${pad.index} ${i}`, b.pressed))
    pad.axes.forEach((value, i) => {
      const key = `${pad.index} ${i}`
      const a = this.axes.get(key) ?? { from: 0, since: now, last: 0 }
      this.axes.set(key, a)
      if (now - a.since > AXIS_WITHIN) {
        a.from = a.last
        a.since = now
      }
      a.last = value
      if (Math.abs(value - a.from) < AXIS_MOVED) return
      a.from = value
      a.since = now
      this.act()
    })
  }
}

/** Écoute la page, avant la garde des entrées (elle arrête les événements). Rend de quoi arrêter. */
export function watchPresence(p: Presence, pads: () => (Pad | null)[]): () => void {
  // Ce que la page fabrique pour le moteur (positions, molette) n'est pas la personne.
  const real =
    <E extends Event>(fn: (e: E) => void) =>
    (e: Event) => {
      if (e.isTrusted) fn(e as E)
    }
  const act = real(() => p.act())
  const listen: [string, (e: Event) => void][] = [
    ['keydown', real<KeyboardEvent>((e) => !e.repeat && p.press(`key ${e.code}`, true))],
    ['keyup', real<KeyboardEvent>((e) => p.press(`key ${e.code}`, false))],
    ['pointerdown', act],
    ['pointerup', act],
    ['input', act],
    ['mousemove', real<MouseEvent>((e) => p.move(e.movementX, e.movementY))],
    ['touchmove', act],
    ['wheel', real<WheelEvent>((e) => p.scroll(e.deltaX, e.deltaY))],
  ]
  for (const [type, fn] of listen) window.addEventListener(type, fn, { capture: true, passive: true })
  // Une touche de manette dure plus longtemps que cela.
  const timer = setInterval(() => {
    for (const pad of pads()) if (pad) p.pad(pad)
  }, 50)
  return () => {
    clearInterval(timer)
    for (const [type, fn] of listen) window.removeEventListener(type, fn, { capture: true })
  }
}
