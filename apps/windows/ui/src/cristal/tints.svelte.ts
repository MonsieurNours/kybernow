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
// Une autre page de l'app (l'accueil, la barre de session) a changé une teinte.
addEventListener('storage', (e) => {
  if (e.key !== KEY) return
  const now = read()
  for (const id of Object.keys(kept)) if (!(id in now)) delete kept[id]
  Object.assign(kept, now)
})
export function setTint(id: string, tint: Tint) {
  kept[id] = tint
  try {
    localStorage.setItem(KEY, JSON.stringify(kept))
  } catch {}
}
