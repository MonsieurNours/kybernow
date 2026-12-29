// Où se tient chaque chose. Les maquettes sont dessinées sur 1280 × 800 : une fenêtre plus grande
// grandit tout ensemble (`unit`, le `zoom` de la page : les lettres restent nettes), et la place qui
// reste se partage autour du bloc et de son texte ; l'en-tête et la rangée du bas restent contre
// leurs bords. Même règle que sur Mac (HomeLayout.swift).

export type Kind = 'titles' | 'alone' | 'journey' | 'near' | 'console' | 'loan'

export const REFERENCE = { width: 1280, height: 800 }

/** Centre et côté du bloc, dans les 1280 × 800 des maquettes. */
const BLOCK: Record<Kind, { x: number; y: number; side: number }> = {
  titles: { x: 232, y: 250, side: 318 },
  alone: { x: 296, y: 334, side: 430 },
  journey: { x: 296, y: 404, side: 400 },
  // Une page pleine de choses : le bloc se fait petit.
  near: { x: 232, y: 404, side: 300 },
  // Une console : une stèle, debout ; son côté est sa hauteur.
  console: { x: 300, y: 340, side: 430 },
  // Un ordinateur prêté ou emprunté.
  loan: { x: 296, y: 330, side: 420 },
}

export type Layout = {
  /** Combien de points de la fenêtre vaut un point des maquettes. */
  unit: number
  /** Ce qui reste autour des 1280 × 800, en points des maquettes : la moitié de chaque côté. */
  left: number
  top: number
}

export function layoutOf(width: number, height: number): Layout {
  if (width <= 0 || height <= 0) return { unit: 1, left: 0, top: 0 }
  const unit = Math.min(1.6, Math.max(0.7, Math.min(width / REFERENCE.width, height / REFERENCE.height)))
  return { unit, left: Math.round((width / unit - REFERENCE.width) / 2), top: Math.round((height / unit - REFERENCE.height) / 2) }
}

/** La place du bloc dans la fenêtre. */
export function blockAt(l: Layout, kind: Kind) {
  const b = BLOCK[kind]
  return { x: (l.left + b.x) * l.unit, y: (l.top + b.y) * l.unit, side: b.side * l.unit }
}
