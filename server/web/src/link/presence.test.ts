// Les mêmes cas que le cœur (apps/core/src/input/presence.rs), horloge avancée à la main.
import { expect, test } from 'vitest'
import { Presence } from './presence'
import { withIdle } from './heartbeat-call'

const MIN = 60_000

function away() {
  const clock = { t: 0 }
  let acts = 0
  const p = new Presence(
    () => acts++,
    () => clock.t,
  )
  p.imageShown()
  clock.t = 10 * MIN
  expect(p.idle()).toBe(10 * MIN)
  return { p, clock, acts: () => acts }
}

const pad = (buttons: boolean[], axes: number[]) => ({ index: 0, buttons: buttons.map((pressed) => ({ pressed })), axes })

test('une action brève compte toujours', () => {
  const acts: Record<string, (p: Presence) => void> = {
    touche: (p) => p.press('key KeyA', true),
    'clic, toucher, texte': (p) => p.act(),
    souris: (p) => p.move(5, 5),
    molette: (p) => p.scroll(0, 100),
    'bouton de manette': (p) => p.pad(pad([true], [])),
    stick: (p) => p.pad(pad([], [0.6, 0])),
  }
  for (const [name, act] of Object.entries(acts)) {
    const { p, acts: count } = away()
    act(p)
    expect(p.idle(), name).toBe(0)
    expect(count(), name).toBe(1)
  }
})

test('répétition, tremblements et dérive ne comptent pas', () => {
  const { p, clock } = away()
  p.press('key KeyA', true)
  for (let i = 0; i < 600; i++) {
    clock.t += 100
    p.press('key KeyA', true)
    p.move(i % 2 ? 1 : -1, 0)
    p.scroll(0, i % 2 ? 1 : -1)
    p.pad(pad([false], [0.03 * (i % 3), 0.15]))
  }
  expect(p.idle()).toBe(MIN)
  for (let i = 0; i < 1000; i++) {
    clock.t += 100
    p.move(20, 0.1)
  }
  expect(p.idle()).toBe(MIN + 100_000)
  // Une vraie main sur la même souris change de cap.
  p.move(0, 40)
  expect(p.idle()).toBe(0)
})

test('un tremblement au hasard et une dérive par à-coups ne comptent pas', () => {
  const { p, clock } = away()
  let x = 7
  const random = (n: number) => (x = (x * 48271) % 2147483647) % n
  for (let i = 0; i < 450_000; i++) {
    clock.t += 8
    p.move(random(3) - 1, random(3) - 1)
  }
  expect(p.idle()).toBe(70 * MIN)
  for (const [jerk, every] of [
    [2, 700],
    [10, 4000],
    [25, 11_000],
  ]) {
    const { p, clock } = away()
    for (let i = 0; i < 200; i++) {
      clock.t += every
      p.move(jerk, 0.2)
    }
    expect(p.idle(), `${jerk} pixels toutes les ${every} ms`).toBe(10 * MIN + 200 * every)
    p.move(-10, 0)
    expect(p.idle()).toBe(0)
  }
})

test('avis affiché, six pixels suffisent', () => {
  const { p, clock } = away()
  const nudge = (pixels: number) => {
    for (let i = 0; i < pixels; i++) {
      clock.t += 1
      p.move(1, 0)
    }
  }
  nudge(8)
  expect(p.idle()).toBeGreaterThan(10 * MIN - 1)
  clock.t += 2000
  p.asked = true
  nudge(5)
  expect(p.idle()).toBeGreaterThan(10 * MIN)
  nudge(1)
  expect(p.idle()).toBe(0)
})

test('un stick poussé doucement compte', () => {
  for (const seconds of [2, 5, 12]) {
    const { p, clock } = away()
    for (let i = 1; i <= seconds * 20; i++) {
      clock.t += 50
      p.pad(pad([], [i / (seconds * 20)]))
    }
    expect(p.idle(), `en ${seconds} s`).toBeLessThan(6000)
  }
})

test('un stick lâché tremble sans compter', () => {
  const { p, clock } = away()
  p.pad(pad([], [1]))
  clock.t += 1500
  p.pad(pad([], [0.02]))
  clock.t += MIN
  for (const v of [-0.01, 0.03, 0]) {
    clock.t += 300
    p.pad(pad([], [v]))
  }
  expect(p.idle()).toBe(MIN + 900)
})

test('un chargement long ou une image qui revient ne trompent pas', () => {
  const clock = { t: 0 }
  const p = new Presence(undefined, () => clock.t)
  clock.t = 40 * MIN
  expect(p.idle()).toBe(0)
  p.imageShown()
  clock.t += 5 * MIN
  p.imageShown()
  expect(p.idle()).toBe(5 * MIN)
})

test('le signe de vie porte la durée au moment où il part', () => {
  expect(withIdle({ guest: 'g' }, null, 500)).toEqual({ guest: 'g' })
  // Dit 60 s d'absence à 1000 ; envoyé 5 s plus tard, onglet masqué ou non.
  expect(withIdle({ guest: 'g' }, { since: 1000 - 60_000, shown: 3 }, 6000)).toEqual({ guest: 'g', idle: { ms: 65_000, shown: 3 } })
  expect(withIdle({}, { since: 10, shown: null }, 5)).toEqual({ idle: { ms: 0, shown: null } })
})
