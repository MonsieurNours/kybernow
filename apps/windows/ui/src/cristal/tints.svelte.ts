// La teinte de chaque ordinateur, choisie sur cet appareil : Spectre ou Glacier, jamais Rubis.
import type { Tint } from '$cristal'

const KEY = 'kybernow.tints'
const read = (): Record<string, Tint> => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}')
  } catch {
    return {}
  }
}
const kept = $state(read())

export const tintOf = (id: string | null | undefined): Tint => (id && kept[id] === 'glacier' ? 'glacier' : 'spectre')
export function setTint(id: string, tint: Tint) {
  kept[id] = tint
  try {
    localStorage.setItem(KEY, JSON.stringify(kept))
  } catch {}
}
