// La barre trop large (overflow.ts) : barre étroite, puis menu « Plus » dans l'ordre de link-ui. `npm test`.

import { describe, expect, it } from 'vitest'
import { BAR_MARGIN, FULL_BAR, fitBar, MORE_ORDER, nextTight, TIGHTEST } from './overflow'

const items = { keys: 44, mouse: 44, micro: 44, clipboard: 44, fullscreen: 44 }

describe('barre de session trop large', () => {
  it('garde le texte des puces quand elle tient', () => {
    expect(fitBar(1400, 1200, 800, items, 44)).toBe(FULL_BAR)
  })

  it('passe en barre étroite avant tout menu « Plus »', () => {
    expect(fitBar(1000, 1200, 800, items, 44)).toEqual({ narrow: true, more: [] })
  })

  it('garde 8 points de marge de chaque côté', () => {
    expect(fitBar(800 + 2 * BAR_MARGIN, 1200, 800, items, 44).more).toEqual([])
    expect(fitBar(800 + 2 * BAR_MARGIN - 1, 1200, 800, items, 44).more).toEqual(['keys', 'mouse'])
  })

  it('les commandes passent une à une, dans l’ordre de link-ui', () => {
    // « Plus » prend la place de la première : retirer « Touches » seul ne fait rien gagner.
    expect(fitBar(700, 1200, 800, items, 44).more).toEqual(['keys', 'mouse', 'micro', 'clipboard'])
    expect(fitBar(100, 1200, 800, items, 44).more).toEqual([...MORE_ORDER])
  })

  it('une commande absente de la barre ne compte pas', () => {
    const noMic = { keys: 44, mouse: 44, clipboard: 44, fullscreen: 44 }
    expect(fitBar(700, 1200, 800, noMic, 44).more).toEqual(['keys', 'mouse', 'clipboard', 'fullscreen'])
  })
})

describe('barre serrée, « Plus » plein', () => {
  // Hôte avec tout dans une fenêtre de 768 points : 816 points, puis ce que gagne chaque cran.
  const widths = [816, 742, 700, 655, 590, 560, 560]
  const tighten = (available: number) => {
    let t = 0
    for (let n; (n = nextTight(t, widths[t], available)); ) t = n
    return t
  }

  it('ne se serre pas quand elle tient', () => expect(tighten(900)).toBe(0))
  it('se serre juste ce qu’il faut', () => {
    expect(tighten(768)).toBe(1)
    expect(tighten(640)).toBe(4)
  })
  it('s’arrête au dernier cran (elle passe alors à la ligne)', () => expect(tighten(360)).toBe(TIGHTEST))
})

// Ce que la mise en page de la session ne doit pas perdre (relevé dans un navigateur à 360 points).
const sources = import.meta.glob<string>('./*.svelte', { query: '?raw', import: 'default', eager: true })

describe('mise en page de la session', () => {
  it('une surface « frost » a son fond dans le même composant (styles propres à chacun)', () => {
    for (const [file, text] of Object.entries(sources)) {
      if (/class="[^"]*\bfrost\b/.test(text)) expect(text.includes('.frost {'), file).toBe(true)
    }
  })

  it('la barre du toucher passe à la ligne au lieu de sortir de l’écran', () => {
    const rule = /\.tbar \{[^}]*\}/.exec(sources['./TouchBar.svelte'])?.[0] ?? ''
    expect(rule).toContain('flex-wrap: wrap')
    expect(rule).toContain('width: max-content')
  })

  it('la demande d’emprunt ne couvre pas un panneau ouvert', () => {
    expect(sources['./Session.svelte']).toContain('!host.accepted && !bar.menu')
  })
})
