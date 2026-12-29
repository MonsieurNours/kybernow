// Le menu « Touches » (keysmenu.ts) : les entrées d'un PC et d'une Station Mac, dans l'ordre de link-ui ; leurs noms
// existent dans les deux langues. `npm test`.
import { describe, expect, it, vi } from 'vitest'

// `touch.ts` passe par `inputs.ts` et `pointer.ts`, qui lisent le navigateur au chargement.
vi.mock('./touch', () => ({ sendKey: () => {} }))

import en from '../../../../apps/core/src/i18n/ecrans/session.en.json'
import fr from '../../../../apps/core/src/i18n/ecrans/session.fr.json'
import { MAC_KEYS, PC_KEYS } from './keysmenu'

const names = (list: { name: string }[]) => list.map((k) => (fr.keys as Record<string, string>)[k.name])

describe('menu « Touches »', () => {
  it('dix entrées d’un PC, dans l’ordre', () => {
    expect(names(PC_KEYS)).toEqual(['Ctrl + Alt + Suppr', '⊞ seule', 'Alt + Tab', 'Impr. écran', '⊞ + D', '⊞ + L', 'Alt + F4', 'Échap', 'Ctrl + Maj + Échap', 'F11'])
    expect(PC_KEYS[8]).toMatchObject({ mods: ['Control', 'Shift'], code: 'Escape', does: 'taskManager' })
  })

  it('les équivalents face à une Station Mac', () => {
    expect(names(MAC_KEYS)).toEqual(['⌘ ⇥', '⌘ Espace', '⌃ ⌘ Q', '⇧ ⌘ 5', '⌥ ⌘ Échap', 'Échap'])
  })

  it('chaque nom et chaque effet existent en français et en anglais', () => {
    for (const k of [...PC_KEYS, ...MAC_KEYS]) for (const keys of [fr.keys, en.keys] as Record<string, string>[]) expect([keys[k.name], keys[k.does]]).not.toContain(undefined)
  })
})
