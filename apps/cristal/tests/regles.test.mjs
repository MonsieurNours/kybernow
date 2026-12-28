// node --test "apps/cristal/tests/*.test.mjs" : les règles sans page (textes, clavier) et ce que les composants citent.
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { elides, fill, listAt, lookup, strong } from '../lib/format.ts'
import { step } from '../lib/keys.ts'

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
  for (const [name, text] of [...sources, ['cristal.css', readFileSync(join(here, '../cristal.css'), 'utf8')]])
    for (const [, token] of text.matchAll(/var\((--kn-[\w-]+)/g)) assert.ok(known.has(token), `${name} : ${token} n’existe pas`)
})

test('chaque composant est donné par index.ts', () => {
  const index = readFileSync(join(here, '../index.ts'), 'utf8')
  for (const [name] of sources) if (name.endsWith('.svelte')) assert.ok(index.includes(`./lib/${name}`), name)
})
