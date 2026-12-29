// « Menu de session » (docs/link-ui.md, « Bouton flottant ») : « Barre en haut » (par défaut) ou « Bouton
// flottant », retenu pour chaque ordinateur (son nom) dans ce navigateur ; le client web n'a pas de réglages
// synchronisés avec le compte (clé `menu` des apps). La place du bouton est gardée pour chaque ordinateur, en
// fractions de l'image, jamais synchronisée : les écrans diffèrent.

import type { FloatPlace } from '$cristal/session'
import { kept } from '../lib/kept'

/** Les deux choix, comme la clé `menu` des apps. */
export type SessionMenu = 'bar' | 'button'

const MENU_KEY = 'kybernow.link.menu'
const PLACE_KEY = 'kybernow.link.menuButton'

function load<T>(key: string): Record<string, T> {
  try {
    const raw = kept.getItem(key)
    const v = raw ? JSON.parse(raw) : null
    if (v && typeof v === 'object') return v
  } catch {
    // Stockage indisponible (navigation privée) : la barre en haut, le bouton à sa place de départ.
  }
  return {}
}

function save(key: string, value: unknown) {
  try {
    kept.setItem(key, JSON.stringify(value))
  } catch {
    // Sans stockage, le choix vaut pour cette visite.
  }
}

const fraction = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v) && v >= 0 && v <= 1

export const floatMenu = $state({ menus: load<SessionMenu>(MENU_KEY), places: load<FloatPlace & { fx?: number; fy?: number }>(PLACE_KEY) })

/** Le menu de session de cet ordinateur (« Barre en haut » tant qu'on n'a rien choisi). */
export function sessionMenu(host: string): SessionMenu {
  return floatMenu.menus[host] === 'button' ? 'button' : 'bar'
}

/** Le changement vaut tout de suite, en session aussi. */
export function setSessionMenu(host: string, menu: SessionMenu) {
  floatMenu.menus[host] = menu
  save(MENU_KEY, floatMenu.menus)
}

/** La place gardée pour cet ordinateur, de 0 à 1 dans l'image ; en haut à gauche tant qu'on ne l'a pas déplacé. Avant la
 * 0.90, c'était le centre du bouton : la place la plus proche. */
export function buttonPlace(host: string): FloatPlace {
  const p = floatMenu.places[host]
  const near = (v: unknown) => (fraction(v) ? (v < 0.08 ? 0 : v > 0.92 ? 1 : v) : 0)
  return { x: near(p?.x ?? p?.fx), y: near(p?.y ?? p?.fy) }
}

export function saveButtonPlace(host: string, place: FloatPlace) {
  floatMenu.places[host] = place
  save(PLACE_KEY, floatMenu.places)
}
