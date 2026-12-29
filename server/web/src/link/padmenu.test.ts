import { describe, expect, it } from 'vitest'
import { PadMenu, resting, type PadKey, type PadState } from './padmenu'

/** Une manette qu'on presse. */
function pad(...down: number[]): PadState {
  return { index: 0, axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: down.includes(i) })) }
}
function game() {
  let now = 0
  let state = pad()
  let taken = false
  const nav: PadKey[] = []
  let combos = 0
  const menu = new PadMenu({ taken: () => taken, combo: () => (combos++, (taken = !taken)), nav: (k) => void nav.push(k), read: () => [state, null] })
  return {
    nav,
    combos: () => combos,
    /** Presse ces touches pendant `ms`. */
    hold(ms: number, ...down: number[]) {
      state = pad(...down)
      for (const end = now + ms; now < end; now += 16) menu.poll(now)
    },
    stick(ms: number, x: number, y: number) {
      state = { ...pad(), axes: [x, y, 0, 0] }
      for (const end = now + ms; now < end; now += 16) menu.poll(now)
    },
    close: () => (taken = false),
    seen: () => !menu.holds(0),
  }
}
const COMBO = [4, 5, 8, 9]

describe('la manette conduit la barre', () => {
  it('L1 + R1 + Start + Select, un quart de seconde : une fois par appui', () => {
    const g = game()
    g.hold(200, ...COMBO)
    g.hold(50)
    expect(g.combos()).toBe(0)
    g.hold(100, 4, 5, 8)
    g.hold(1000, ...COMBO)
    expect(g.combos()).toBe(1)
    expect(g.seen()).toBe(false)
    g.hold(50)
    g.hold(300, ...COMBO)
    expect(g.combos()).toBe(2)
  })
  it('le jeu ne revoit la manette qu’une fois ses touches relâchées', () => {
    const g = game()
    g.hold(300, ...COMBO)
    g.hold(50)
    g.hold(300, ...COMBO)
    expect(g.combos()).toBe(2)
    expect(g.seen()).toBe(false)
    g.hold(50, 4)
    expect(g.seen()).toBe(false)
    g.hold(50)
    expect(g.seen()).toBe(true)
  })
  it('croix, stick, A et B : un pas par appui, une direction tenue se répète', () => {
    const g = game()
    g.hold(100, 12)
    expect(g.nav).toEqual([])
    g.hold(50)
    g.hold(300, ...COMBO)
    g.hold(50)
    g.hold(100, 15)
    g.hold(50)
    g.hold(100, 0)
    g.hold(50)
    g.stick(100, 0.1, 0.9)
    g.hold(50)
    g.hold(100, 1)
    expect(g.nav).toEqual(['right', 'accept', 'down', 'back'])
    g.nav.length = 0
    g.hold(50)
    g.hold(420 + 130 * 2 + 100, 13)
    expect(g.nav).toEqual(['down', 'down', 'down', 'down'])
    g.nav.length = 0
    g.hold(50)
    g.hold(2000, 0)
    expect(g.nav).toEqual(['accept'])
  })
  it('une touche déjà tenue à l’ouverture ne choisit rien', () => {
    const g = game()
    g.hold(300, 0, ...COMBO)
    g.hold(100, 0)
    expect(g.nav).toEqual([])
  })
})

it('au repos : même manette, rien d’enfoncé', () => {
  class Pad {
    get id() { return 'x' }
    get index() { return 2 }
    get connected() { return true }
    get mapping() { return 'standard' }
    get timestamp() { return 1 }
    get axes() { return [1, -1] }
    get buttons() { return [{ pressed: true, touched: true, value: 1 }] }
  }
  const p = resting(new Pad() as unknown as Gamepad)
  expect(p).toBeInstanceOf(Pad)
  expect([p.index, p.mapping, p.axes, p.buttons[0].pressed, p.buttons[0].value]).toEqual([2, 'standard', [0, 0], false, 0])
})
