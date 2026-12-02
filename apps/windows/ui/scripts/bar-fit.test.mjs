// La barre de session dans une petite fenêtre (src/bar/fit.ts) : `npm run check`.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { contentBottom, nextShape, oneAtATime, TIGHTEST } from '../src/bar/fit.ts'

// La barre d'un hôte avec tout (partage, prêt, enregistrement, relais, PyroWave, HDR…), largeurs relevées dans un
// navigateur : en entier, étroite avec ses 9 commandes (« Raccourcis » compris), puis ce que gagne chaque cran.
const full = 1930 + 34
const narrow = 1216 + 9 * 34
const gains = [74, 170, 105, 24, 70, 110]
const width = (s) => (s.compact ? narrow - s.overflow * 34 - gains.slice(0, s.tight).reduce((a, b) => a + b, 0) : full)
const fit = (room, items = 9) => {
  let s = { compact: false, overflow: 0, tight: 0 }
  for (let n; (n = nextShape(s, items, width(s), room)); ) s = n
  return s
}

test('la barre tient : rien ne change', () => assert.deepEqual(fit(2000), { compact: false, overflow: 0, tight: 0 }))
test('étroite, puis « Plus », avant de se serrer', () => {
  assert.deepEqual(fit(1600), { compact: true, overflow: 0, tight: 0 })
  assert.deepEqual(fit(1300), { compact: true, overflow: 7, tight: 0 })
})
test('« Plus » plein : la barre se serre jusqu’à tenir (session de 853 points, écran de 640)', () => {
  for (const room of [960, 853, 720]) assert.ok(width(fit(room)) <= room - 16, `${width(fit(room))} points dans ${room}`)
  assert.ok(fit(853).tight < fit(720).tight)
})
test('sans commande pour « Plus » (console), elle se serre aussi, et s’arrête au dernier cran', () => {
  assert.ok(fit(1000, 0).tight > 0)
  assert.equal(fit(100).tight, TIGHTEST)
})
test('les mesures passent une à la fois', async () => {
  let running = 0
  let runs = 0
  const measure = oneAtATime(async () => {
    assert.equal(++running, 1)
    runs++
    await new Promise((r) => setTimeout(r, 5))
    running--
  })
  await Promise.all([measure(), measure(), measure()])
  assert.equal(runs, 2)
})
test('la fenêtre grandit d’après tout le contenu du panneau', () => {
  // Panneau de 700 points borné à 210 par une fenêtre de 300.
  assert.equal(contentBottom(70, { scrollHeight: 700, offsetHeight: 212, clientHeight: 210 }), 772)
})
