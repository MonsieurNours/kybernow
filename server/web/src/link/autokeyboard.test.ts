// Le clavier automatique (docs/clavier-automatique.md) : les scénarios du cœur
// (apps/core/rules/src/keyboard.json), rejoués ici. `npm test`.

import { describe, expect, it } from 'vitest'

import scenarios from '../../../../apps/core/rules/src/keyboard.json'
import { applyKeys, AutoKeyboard, parseField, type Order } from './autokeyboard'

type Step = { at: number; do: string; field?: string; locked?: boolean; clicks?: boolean; clicked?: boolean; then?: string; through?: boolean }

describe('clavier automatique', () => {
  for (const { name, enabled, steps } of scenarios as { name: string; enabled?: boolean; steps: Step[] }[]) {
    it(name, () => {
      const k = new AutoKeyboard(enabled ?? true)
      steps.forEach((step, i) => {
        let order: Order = null
        if (step.do === 'aim') k.aimed(step.at)
        else if (step.do === 'open') k.byHand(true)
        else if (step.do === 'fold') k.byHand(false)
        else if (step.do === 'on' || step.do === 'off') k.setEnabled(step.do === 'on')
        else if (step.do === 'letters') order = k.letters()
        else order = k.hears({ field: parseField(step.field), locked: step.locked ?? false, clicks: step.clicks ?? true, clicked: step.clicked ?? false }, step.at)
        expect(order, `étape ${i}`).toBe(step.then ?? null)
        if (step.through !== undefined) expect(k.tapGoesThrough, `étape ${i} : toucher`).toBe(step.through)
      })
    })
  }

  it('lit un mot inconnu, ou rien, comme « ne sait pas »', () => {
    expect(parseField('date')).toBe('unknown')
    expect(parseField(undefined)).toBe('unknown')
  })

  it('demande au navigateur le clavier du champ', () => {
    const input = { inputMode: '', enterKeyHint: '' } as HTMLTextAreaElement
    applyKeys(input, 'pin')
    expect(input.inputMode).toBe('numeric')
    applyKeys(input, 'search')
    expect([input.inputMode, input.enterKeyHint]).toEqual(['search', 'search'])
    applyKeys(input, 'text')
    expect([input.inputMode, input.enterKeyHint]).toEqual(['', ''])
  })
})
