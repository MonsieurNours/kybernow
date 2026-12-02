// « Menu de session » (docs/link-ui.md, « Bouton flottant ») : « Barre en haut » (par défaut) ou « Bouton
// flottant », retenu pour chaque ordinateur (son nom) dans ce navigateur ; le client web n'a pas de réglages
// synchronisés avec le compte (clé `menu` des apps). La place du bouton est gardée pour chaque ordinateur, en
// fractions de l'image (le centre du bouton), jamais synchronisée : les écrans diffèrent.

/** Les deux choix, comme la clé `menu` des apps. */
export type SessionMenu = 'bar' | 'button'

const MENU_KEY = 'kybernow.link.menu'
const PLACE_KEY = 'kybernow.link.menuButton'

/** Diamètre du bouton, en pixels. */
export const BUTTON_SIZE = 36
/** Place de départ : en haut à gauche, à 16 pixels des bords (comme Parsec). */
export const BUTTON_MARGIN = 16
/** Un appui suivi d'un déplacement de plus de 4 pixels déplace le bouton (sinon c'est un clic). */
export const DRAG_SLOP = 4

/** Centre du bouton, en fractions de la largeur et de la hauteur de l'image. */
export interface ButtonPlace {
  fx: number
  fy: number
}

function load<T>(key: string): Record<string, T> {
  try {
    const raw = localStorage.getItem(key)
    const v = raw ? JSON.parse(raw) : null
    if (v && typeof v === 'object') return v
  } catch {
    // Stockage indisponible (navigation privée) : la barre en haut, le bouton à sa place de départ.
  }
  return {}
}

function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Sans stockage, le choix vaut pour cette visite.
  }
}

const fraction = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v) && v >= 0 && v <= 1

export const floatMenu = $state({ menus: load<SessionMenu>(MENU_KEY), places: load<ButtonPlace>(PLACE_KEY) })

/** Le menu de session de cet ordinateur (« Barre en haut » tant qu'on n'a rien choisi). */
export function sessionMenu(host: string): SessionMenu {
  return floatMenu.menus[host] === 'button' ? 'button' : 'bar'
}

/** Le changement vaut tout de suite, en session aussi. */
export function setSessionMenu(host: string, menu: SessionMenu) {
  floatMenu.menus[host] = menu
  save(MENU_KEY, floatMenu.menus)
}

/** La place gardée pour cet ordinateur, ou null : la place de départ. */
export function buttonPlace(host: string): ButtonPlace | null {
  const p = floatMenu.places[host]
  return p && fraction(p.fx) && fraction(p.fy) ? p : null
}

export function saveButtonPlace(host: string, place: ButtonPlace) {
  floatMenu.places[host] = place
  save(PLACE_KEY, floatMenu.places)
}

/** Le coin haut gauche du bouton dans une image de `w` × `h`, ramené dans l'image (fenêtre rétrécie). */
export function buttonCorner(place: ButtonPlace | null, w: number, h: number): { left: number; top: number } {
  if (!place) return clampCorner(BUTTON_MARGIN, BUTTON_MARGIN, w, h)
  return clampCorner(place.fx * w - BUTTON_SIZE / 2, place.fy * h - BUTTON_SIZE / 2, w, h)
}

/** Un coin haut gauche ramené dans l'image. */
export function clampCorner(left: number, top: number, w: number, h: number): { left: number; top: number } {
  return {
    left: Math.max(0, Math.min(left, w - BUTTON_SIZE)),
    top: Math.max(0, Math.min(top, h - BUTTON_SIZE)),
  }
}

/** La place à garder pour un coin haut gauche (le centre, en fractions). */
export function placeOf(left: number, top: number, w: number, h: number): ButtonPlace {
  const f = (v: number, size: number) => (size > 0 ? Math.max(0, Math.min(1, v / size)) : 0)
  return { fx: f(left + BUTTON_SIZE / 2, w), fy: f(top + BUTTON_SIZE / 2, h) }
}
