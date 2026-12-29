// La manette conduit la barre de session (docs/link-ui.md, « Raccourcis », « Manette ») : L1 + R1 + Start + Select, tenues
// un quart de seconde, l'ouvrent et la ferment ; ensuite la croix ou le stick gauche va d'une commande à l'autre, A choisit,
// B remonte d'un niveau. Pendant ce temps, et jusqu'à ce que ses touches soient relâchées, le jeu voit une manette au repos.
// Mêmes règles que le cœur des apps (apps/core/src/input/pad_combo.rs, gamepad_gate.rs).

export type PadKey = 'up' | 'down' | 'left' | 'right' | 'accept' | 'back'
/** Ce qu'il faut d'une manette du navigateur, disposition « standard ». */
export interface PadState {
  index: number
  buttons: readonly { pressed: boolean }[]
  axes: readonly number[]
}

const COMBO = [4, 5, 8, 9]
const HOLD = 250
/** Tenue, une direction se répète : après ce temps, puis à ce rythme. */
const REPEAT_AFTER = 420
const REPEAT_EVERY = 130
const PUSHED = 0.55
/** Un stick posé n'est jamais tout à fait à zéro. */
const REST = 0.3
const BUTTONS: [number, PadKey][] = [[12, 'up'], [13, 'down'], [14, 'left'], [15, 'right'], [0, 'accept'], [1, 'back']]

const atRest = (p: PadState) => !p.buttons.some((b) => b.pressed) && p.axes.every((a) => Math.abs(a) < REST)
function pressed(p: PadState): Set<PadKey> {
  const keys = new Set(BUTTONS.filter(([b]) => p.buttons[b]?.pressed).map(([, k]) => k))
  const [x = 0, y = 0] = p.axes
  if (Math.max(Math.abs(x), Math.abs(y)) > PUSHED) keys.add(Math.abs(x) > Math.abs(y) ? (x < 0 ? 'left' : 'right') : y < 0 ? 'up' : 'down')
  return keys
}

interface Held {
  keys: Set<PadKey>
  /** Depuis quand les quatre touches sont tenues ; `done` : elles ont déjà servi. */
  combo: number | null
  done: boolean
  repeat: { key: PadKey; at: number } | null
}

export class PadMenu {
  private pads = new Map<number, Held>()
  /** Les manettes que le jeu attend encore de voir relâchées. */
  private settling = new Set<number>()
  private was = false

  constructor(
    private o: {
      /** La barre, un panneau ou une question ont la manette. */
      taken: () => boolean
      combo: () => void
      nav: (k: PadKey) => void
      read: () => (PadState | null)[]
    },
  ) {}

  /** La barre vient de se fermer : ce qui est tenu ne part pas au jeu. */
  private sync(): boolean {
    const now = this.o.taken()
    if (this.was && !now) for (const p of this.o.read()) if (p && !atRest(p)) this.settling.add(p.index)
    this.was = now
    return now
  }
  /** Le jeu voit cette manette au repos. */
  holds(index: number): boolean {
    return this.sync() || this.settling.has(index)
  }

  /** À chaque image. */
  poll(now: number) {
    for (const p of this.o.read()) {
      if (!p) continue
      const taken = this.sync()
      if (!taken && atRest(p)) this.settling.delete(p.index)
      const had = this.pads.get(p.index) ?? { keys: pressed(p), combo: null, done: false, repeat: null }
      this.pads.set(p.index, had)
      const keys = pressed(p)
      if (COMBO.every((b) => p.buttons[b]?.pressed)) {
        had.combo ??= now
        if (!had.done && now - had.combo >= HOLD) {
          had.done = true
          this.o.combo()
        }
      } else {
        had.combo = null
        had.done = false
      }
      const fresh = [...keys].filter((k) => !had.keys.has(k))
      had.keys = keys
      if (!taken) {
        had.repeat = null
        continue
      }
      for (const k of fresh) {
        this.o.nav(k)
        had.repeat = k === 'accept' || k === 'back' ? null : { key: k, at: now + REPEAT_AFTER }
      }
      if (had.repeat && !keys.has(had.repeat.key)) had.repeat = null
      else if (had.repeat && now >= had.repeat.at) {
        had.repeat.at = now + REPEAT_EVERY
        this.o.nav(had.repeat.key)
      }
    }
  }
}

/** La même manette, au repos : le moteur, qui la relit à chaque image, relâche tout ce qu'il tenait. Les vibrations passent. */
export function resting(pad: Gamepad): Gamepad {
  const own = (v: unknown) => ({ value: v, enumerable: true })
  const still = (b: GamepadButton) => Object.create(b, { pressed: own(false), touched: own(false), value: own(0) }) as GamepadButton
  return Object.create(pad, {
    id: own(pad.id),
    index: own(pad.index),
    connected: own(pad.connected),
    mapping: own(pad.mapping),
    timestamp: own(pad.timestamp),
    vibrationActuator: own((pad as { vibrationActuator?: unknown }).vibrationActuator),
    axes: own(pad.axes.map(() => 0)),
    buttons: own(pad.buttons.map(still)),
  }) as Gamepad
}
