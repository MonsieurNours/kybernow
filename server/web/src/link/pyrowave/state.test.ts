// Pourquoi « PyroWave » n'est pas offert, dit à la personne (docs/pyrowave-client-web.md). `npm test`.
import { beforeEach, expect, it, vi } from 'vitest'

let engine = true
let loaded = true
vi.mock('../engine', () => ({ engineKnowsPyroWave: () => engine, engineLoaded: () => loaded }))

import { i18n } from '../../lib/i18n/index.svelte'
import type { Info } from '../backend'
import { offer, pyrowave, whyText } from './state.svelte'

const info = (p: object) => ({ pyrowave: p }) as unknown as Info
beforeEach(() => {
  i18n.lang = 'fr'
  engine = loaded = true
  pyrowave.probe = { ok: true }
})

it('l’ordinateur d’abord : coupé dans Admin, carte graphique, sans raison connue', () => {
  expect(whyText(info({ available: false, reason: 'off' }), 'PC')).toMatch(/coupé sur PC/)
  expect(whyText(info({ available: false, reason: 'vulkan' }), 'PC')).toMatch(/carte graphique de PC/)
  expect(whyText(info({ available: false, reason: 'metal' }), 'PC')).toMatch(/carte graphique de PC/)
  expect(whyText(info({ available: false, reason: 'demain' }), 'PC')).toBe('PC ne propose pas PyroWave.')
})

it('puis le navigateur : WebGPU, carte graphique refusée, moteur ancien', () => {
  const yes = info({ available: true })
  pyrowave.probe = { ok: false, reason: 'webgpu' }
  expect(whyText(yes, 'PC')).toMatch(/WebGPU/)
  pyrowave.probe = { ok: false, reason: 'adapter' }
  expect(whyText(yes, 'PC')).toMatch(/accélération matérielle/)
  pyrowave.probe = { ok: false, reason: 'decode' }
  expect(whyText(yes, 'PC')).toBe('Ce navigateur ne sait pas décoder PyroWave.')
  pyrowave.probe = { ok: true }
  engine = false
  expect(whyText(yes, 'PC')).toMatch(/Mettez la Station à jour/)
})

it('la Station n’a rien pu vérifier : sa carte graphique n’est pas en cause', () => {
  const said = whyText(info({ available: false, reason: 'tool' }), 'PC')
  expect(said).toMatch(/Réinstallez ou mettez à jour/)
  expect(said).not.toMatch(/ne convient pas/)
})

it('sonde en cours, moteur pas encore chargé, fichier introuvable : dits tels quels', () => {
  const yes = info({ available: true })
  pyrowave.probe = null
  expect(whyText(yes, 'PC')).toMatch(/^Vérification/)
  pyrowave.probe = { ok: true }
  engine = loaded = false
  expect(whyText(yes, 'PC')).toMatch(/^Vérification/)
  pyrowave.probe = { ok: false, reason: 'file' }
  expect(whyText(yes, 'PC')).toMatch(/Rechargez la page/)
})

it('offert : rien à dire, et le plafond de la Station', () => {
  const yes = info({ available: true, max_mbps: 800 })
  expect(whyText(yes, 'PC')).toBeNull()
  expect(offer(yes)).toEqual({ usable: true, stationMax: 800 })
})
