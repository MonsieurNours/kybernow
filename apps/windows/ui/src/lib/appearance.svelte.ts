// L'apparence choisie dans les réglages de l'app : celle de Windows, claire ou sombre. Gardée sur ce PC, pour toutes les pages.
import { setAppearance, type Appearance } from '$cristal'

const KEY = 'kybernow.appearance'
const read = (): Appearance => {
  try {
    const v = localStorage.getItem(KEY)
    return v === 'light' || v === 'dark' ? v : 'system'
  } catch {
    return 'system'
  }
}
export const appearance = $state({ now: read() })

/** Au lancement d'une page, et quand une autre page change ce choix. */
export function startAppearance() {
  setAppearance(appearance.now)
  addEventListener('storage', (e) => e.key === KEY && setAppearance((appearance.now = read())))
}
export function setAppAppearance(a: Appearance) {
  appearance.now = a
  setAppearance(a)
  try {
    localStorage.setItem(KEY, a)
  } catch {}
}
