// La personne est-elle là ? (docs/sessions-inactives.md). Mêmes règles que le cœur des apps
// (apps/core/src/input/presence.rs) : une vraie action, même brève, compte toujours ; une touche tenue qui
// se répète, une souris ou un stick posés qui tremblent et un pointeur qui dérive tout droit, jamais. Rien
// n'est gardé de ce que fait la personne, seulement l'heure de la dernière action.

/** Le pointeur doit s'éloigner d'autant (pixels), en moins d'une seconde (ms). */
const MOVED = 6
const MOVED_WITHIN = 1000
/** Une souris posée tremble au hasard, par pas de cette taille au plus : un geste s'éloigne plus que ce hasard. */
const SMALL_STEP = 3
const DIRECT = 5
/** Sans mouvement compté pendant ce temps, le suivant est un autre élan. */
const STILL = 3000
/** Tout droit, sans changer de cap, pendant ce temps : une dérive ; ou autant d'élans de suite dans ce sens. */
const DRIFT = 5000
const JERKS = 5
const JERK_WITHIN = 30_000
/** Même cap, à 18° près (cosinus). */
const SAME_WAY = 0.95
/** Un stick ou une gâchette bouge d'un quart de sa course, d'un coup ou en douceur, en quelques secondes. */
const AXIS_MOVED = 0.25
const AXIS_WITHIN = 6000
/** Pixels de défilement en moins d'une seconde : un pavé posé n'en fait pas tant. */
const WHEEL_MOVED = 10
const WHEEL_WITHIN = 1000

type Point = [number, number]

/** D'où part le mouvement dans une fenêtre de temps, et ce que le hasard y a pu faire. */
interface Span {
  from: Point
  turn: number
  noise: number
}

interface Run {
  way: Point
  last: number
  before: number
  burst: number
  beforeBurst: number
  bursts: number
  drift: boolean
}

/** Deux fenêtres décalées d'une moitié : un geste plus court qu'une moitié tient en entier dans l'une des deux. */
const turn = (now: number, i: number, length: number) => Math.floor((now + (i * length) / 2) / length)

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
  /** L'avis est affiché : 6 pixels suffisent, même par des pas d'un pixel qui ressemblent au hasard. */
  asked = false
  private at: Point = [0, 0]
  private spans: Span[] = [0, 1].map(() => ({ from: [0, 0], turn: -1, noise: 0 }))
  private run: Run | null = null
  private wheel = 0
  private wheelSince = -Infinity
  private axes = new Map<string, { from: number[]; turn: number[]; last: number }>()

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

  /** Rien touché depuis `ms`, d'après la Station : une page rechargée repart de là. */
  since(ms: number) {
    this.seen = true
    this.acted = this.now() - ms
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
    const step = Math.hypot(dx, dy)
    const to: Point = [this.at[0] + dx, this.at[1] + dy]
    // D'un seul coup : aucun tremblement ne va si loin.
    let way: Point | null = step >= MOVED ? [dx / step, dy / step] : null
    this.spans.forEach((span, i) => {
      const t = turn(now, i, MOVED_WITHIN)
      if (span.turn !== t) Object.assign(span, { from: this.at, turn: t, noise: 0 })
      if (step <= SMALL_STEP) span.noise += step * step
      const [x, y] = [to[0] - span.from[0], to[1] - span.from[1]]
      const far = Math.hypot(x, y)
      if (!way && far >= MOVED && (this.asked || far >= DIRECT * Math.sqrt(span.noise))) way = [x / far, y / far]
    })
    this.at = to
    if (!way) return
    for (const span of this.spans) Object.assign(span, { from: to, noise: 0 })
    if (!this.follows(way, now)) return
    this.moved = now
    this.onAct()
  }

  /** Vrai si ce mouvement compte ; faux pour une dérive, dont les mouvements déjà comptés sont repris. */
  private follows(way: Point, now: number): boolean {
    const run = this.run
    if (!run || run.way[0] * way[0] + run.way[1] * way[1] < SAME_WAY || now - run.last > JERK_WITHIN) {
      this.run = { way, last: now, before: this.moved, burst: now, beforeBurst: this.moved, bursts: 1, drift: false }
      return true
    }
    const pause = now - run.last > STILL
    run.last = now
    if (run.drift) return false
    if (pause) {
      run.burst = now
      run.beforeBurst = this.moved
      run.bursts++
    }
    const jerks = run.bursts >= JERKS
    if (!jerks && now - run.burst < DRIFT) return true
    run.drift = true
    this.moved = jerks ? run.before : run.beforeBurst
    return false
  }

  scroll(dx: number, dy: number) {
    const now = this.now()
    if (now - this.wheelSince > WHEEL_WITHIN) {
      this.wheel = 0
      this.wheelSince = now
    }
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
      const a = this.axes.get(key) ?? { from: [0, 0], turn: [-1, -1], last: 0 }
      this.axes.set(key, a)
      let counted = false
      for (const w of [0, 1]) {
        const t = turn(now, w, AXIS_WITHIN)
        if (a.turn[w] !== t) {
          a.from[w] = a.last
          a.turn[w] = t
        }
        counted ||= Math.abs(value - a.from[w]) >= AXIS_MOVED
      }
      a.last = value
      if (!counted) return
      a.from = [value, value]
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
