// Ce que la page garde dans le navigateur, d'une fois à l'autre (`kept`) ou le temps de l'onglet (`keptTab`).
//
// Ouverte depuis le relais, au nom d'un compte (`/link/?ecran`, docs/ouvrir-dans-le-navigateur.md), elle ne lit et
// n'écrit rien ici : l'ordinateur partagé d'où l'on se connecte ne garde pas de trace. Tout tient alors en mémoire,
// jusqu'à la fermeture de l'onglet. Décidé avant la première lecture, d'après l'adresse.
export type Store = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>

/** Le mode « écran » : l'adresse que donne la Station, et elle seule. */
export const asScreen = typeof location !== 'undefined' && new URLSearchParams(location.search ?? '').has('ecran')

export function inMemory(): Store {
  const all = new Map<string, string>()
  return { getItem: (k) => all.get(k) ?? null, setItem: (k, v) => void all.set(k, String(v)), removeItem: (k) => void all.delete(k) }
}

/** Le stockage du navigateur, relu à chaque appel : il peut manquer (navigation privée), et lève alors. */
const through = (which: 'localStorage' | 'sessionStorage'): Store => ({
  getItem: (k) => globalThis[which].getItem(k),
  setItem: (k, v) => globalThis[which].setItem(k, v),
  removeItem: (k) => globalThis[which].removeItem(k),
})

export const kept: Store = asScreen ? inMemory() : through('localStorage')
export const keptTab: Store = asScreen ? inMemory() : through('sessionStorage')
