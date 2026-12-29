// node --test "apps/cristal/tests/*.test.mjs" : les règles sans page (textes, clavier) et ce que les composants citent.
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { elides, fill, listAt, lookup, strong } from '../lib/format.ts'
import { nearest, step } from '../lib/keys.ts'
import { beside } from '../lib/layer.ts'
import { shelf } from '../lib/shelf.ts'

const here = import.meta.dirname
const lib = join(here, '../lib')
const sources = readdirSync(lib).map((f) => [f, readFileSync(join(lib, f), 'utf8')])

test('une variable prend sa valeur, une inconnue reste', () => {
  assert.equal(fill('Sur {n}, {x}', { n: 'Atelier' }, true), 'Sur Atelier, {x}')
})

test('« de » et « que » s’élident devant une voyelle ou un h, en français seulement', () => {
  assert.equal(fill('Réglages de {n}', { n: 'Atelier' }, true), 'Réglages d’Atelier')
  assert.equal(fill('Réglages de {n}', { n: 'Hugo-PC' }, true), 'Réglages d’Hugo-PC')
  assert.equal(fill('Réglages de {n}', { n: 'PC du bureau' }, true), 'Réglages de PC du bureau')
  assert.equal(fill('avant que {n} parte', { n: 'Élodie' }, true), 'avant qu’Élodie parte')
  assert.equal(fill('de {n}', { n: 'Atelier' }, false), 'de Atelier')
  assert.ok(elides('œuvre') && !elides('Bureau'))
})

test('*mot* est en gras, le reste non', () => {
  assert.deepEqual(strong('Un *mot* ici'), [
    { part: 'Un ', bold: false },
    { part: 'mot', bold: true },
    { part: ' ici', bold: false },
  ])
})

test('une étoile venue d’un nom n’est pas du gras', () => {
  const text = fill('Sur *{n}*, {n}', { n: 'A*B' }, true)
  assert.deepEqual(strong(text), [
    { part: 'Sur ', bold: false },
    { part: 'A*B', bold: true },
    { part: ', A*B', bold: false },
  ])
})

test('les textes se cumulent, la dernière langue demandée gagne, un échec ne bloque pas la suite', async () => {
  let state = { lang: 'fr', trees: {} }
  const wait = {}
  const load = shelf(
    (d, l) => (d === 'x' ? Promise.reject(new Error('illisible')) : new Promise((r) => (wait[d + l] ? setTimeout(r, wait[d + l], `${d}.${l}`) : r(`${d}.${l}`)))),
    () => state,
    (s) => (state = s),
  )
  wait.afr = 20
  await Promise.all([load(['a'], 'fr'), load(['b'], 'fr')])
  await load(['c'], 'fr')
  assert.deepEqual(state, { lang: 'fr', trees: { a: 'a.fr', b: 'b.fr', c: 'c.fr' } })
  wait.aen = 20
  await Promise.all([load([], 'en'), load(['a'], 'fr')])
  assert.equal(state.lang, 'fr')
  await load([], 'en')
  assert.deepEqual(state, { lang: 'en', trees: { a: 'a.en', b: 'b.en', c: 'c.en' } })
  await assert.rejects(load(['x'], 'en'))
  await load(['d'], 'en')
  assert.equal(state.trees.d, 'd.en')
})

test('un menu se pose sous sa commande, au-dessus s’il manque de place, et ne sort pas de la fenêtre', () => {
  const window = { width: 1000, height: 800 }
  const command = (left, top) => ({ left, top, width: 100, height: 44, right: left + 100, bottom: top + 44 })
  assert.deepEqual(beside(command(40, 100), { width: 300, height: 200 }, window), { x: 40, y: 152, height: 640 })
  assert.deepEqual(beside(command(880, 100), { width: 300, height: 200 }, window), { x: 680, y: 152, height: 640 })
  assert.deepEqual(beside(command(40, 700), { width: 300, height: 200 }, window), { x: 40, y: 492, height: 684 })
  assert.equal(beside(command(40, 100), { width: 300, height: 2000 }, { width: 200, height: 800 }).x, 8)
})

test('une clé rend un texte, un groupe rend une liste, une clé absente rien', () => {
  const tree = { a: { 0: 'un', 1: 'deux' }, b: 'x' }
  assert.equal(lookup(tree, 'a.1'), 'deux')
  assert.equal(lookup(tree, 'a'), undefined)
  assert.equal(lookup(tree, 'b.c'), undefined)
  assert.deepEqual(listAt(tree, 'a'), ['un', 'deux'])
})

test('les flèches sautent ce qui est impossible et tournent en boucle', () => {
  assert.equal(step([true, false, true], 0, 1), 2)
  assert.equal(step([true, false, true], 2, 1), 0)
  assert.equal(step([true, false, true], 0, -1), 2)
  assert.equal(step([false, false], 0, 1), -1)
})

test('chaque jeton cité existe dans brand/v3', () => {
  const css = readFileSync(join(here, '../../../brand/v3/produits/web/kybernow.css'), 'utf8')
  const known = new Set([...css.matchAll(/(--kn-[\w-]+):/g)].map((m) => m[1]))
  // Posés par Surface sur sa couche, pas par l'identité.
  for (const k of 'xyh') known.add(`--kn-place-${k}`)
  for (const [name, text] of [...sources, ['cristal.css', readFileSync(join(here, '../cristal.css'), 'utf8')]])
    for (const [, token] of text.matchAll(/var\((--kn-[\w-]+)/g)) assert.ok(known.has(token), `${name} : ${token} n’existe pas`)
})

// Une couleur écrite ici ne suivrait ni le thème, ni la teinte, ni les contrastes élevés : elle vient d'un jeton.
const COLOR = /#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(|(?:color|background|fill|stroke|shadow|border|outline)[\w-]*\s*:[^;{}\n]*\b(?:white|black|gr[ae]y|silver|red|green|blue|yellow|orange|purple|pink)\b/gi
// Un jeton éclairci ou assombri le suit toujours.
const SHADE = /color-mix\(in srgb, var\(--kn-[\w-]+\) \d+%, #(?:000|fff)\)/g
const colors = (text) => (text.replace(SHADE, '').replace(/\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->|^\s*\/\/.*$/gm, '').match(COLOR) ?? [])
// Ce qui ne suit exprès ni le thème ni la teinte.
const FIXED = {
  'session/session.css': 'les commandes en session sont posées sur l’image, toujours sombres',
  'session/touch.css': 'comme sur l’ordinateur',
  'lib/Qr.svelte': 'un QR code reste sombre sur blanc, sinon il ne se lit plus',
}
test('aucune couleur en dur : seulement des jetons', () => {
  for (const bad of ['color: #fff', 'background:#1a2B3c80', 'box-shadow: 0 0 rgb(0 0 0 / .2)', 'fill: oklch(70% .1 200)', 'border: 1px solid white']) assert.equal(colors(bad).length, 1, bad)
  for (const good of ['color: var(--kn-text)', "href('#/acces')", '{#each list as x}', 'color-mix(in srgb, var(--kn-text), transparent)', '--c: color-mix(in srgb, var(--kn-fill) 84%, #000)', 'outline: 2px solid Highlight', "style:mask=\"url(#coupe)\""]) assert.deepEqual(colors(good), [], good)
  const root = join(here, '..')
  const files = readdirSync(root, { recursive: true }).filter((f) => /\.(svelte|ts|js|css)$/.test(f) && !/^(tests|node_modules)\b/.test(f) && !(f in FIXED))
  assert.ok(files.length > 20)
  for (const f of files) assert.deepEqual(colors(readFileSync(join(root, f), 'utf8')), [], `${f} : une couleur se prend dans brand/v3`)
  for (const f in FIXED) assert.ok(colors(readFileSync(join(root, f), 'utf8')).length, `${f} : l'exception ne sert plus`)
})

test('chaque composant est donné par une entrée', () => {
  const index = ['index', 'block', 'thumb', 'texts', 'steps'].map((f) => readFileSync(join(here, `../${f}.ts`), 'utf8')).join()
  for (const [name] of sources) if (name.endsWith('.svelte')) assert.ok(index.includes(`./lib/${name}`), name)
})

test('la croix va à la commande la plus proche, dans son sens', () => {
  const at = (name, left, top, width = 40, height = 40) => ({ name, getBoundingClientRect: () => ({ left, top, width, height, right: left + width, bottom: top + height }) })
  const a = at('a', 0, 0)
  const all = [at('b', 50, 0), at('c', 100, 0), at('d', 0, 60), at('large', 0, 120, 300)]
  const from = (x) => x.getBoundingClientRect()
  assert.equal(nearest(all, from(a), 'right').name, 'b')
  assert.equal(nearest(all, from(a), 'down').name, 'd')
  assert.equal(nearest(all, from(a), 'left'), null)
  assert.equal(nearest([a, ...all], from(all[3]), 'up').name, 'd')
  // Une ligne plus bas, décalée : on y va quand même, sans la confondre avec un voisin de la même ligne.
  assert.equal(nearest([at('b', 50, 0), at('e', 90, 60)], from(a), 'down').name, 'e')
})
