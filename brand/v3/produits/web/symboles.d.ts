// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
export type Product = 'station' | 'link' | 'share' | 'admin' | 'kybernow'
export type Tint = 'spectre' | 'glacier'
export type IconName = 'displays' | 'ecran' | 'sound' | 'power' | 'apps' | 'guests' | 'lend' | 'recordings' | 'update' | 'home' | 'access' | 'network' | 'security' | 'help' | 'devices' | 'accounts' | 'teams' | 'sso' | 'version' | 'tv' | 'tablet' | 'phone' | 'laptop' | 'pad' | 'plus' | 'code' | 'reglages' | 'ok' | 'non' | 'suite' | 'bas' | 'retour' | 'fleche' | 'biais' | 'lire' | 'scan' | 'route' | 'horloge' | 'telecharger' | 'corbeille' | 'stylet' | 'micro' | 'texte' | 'cadenas' | 'menu' | 'pi' | 'navigateur' | 'disque' | 'carnet' | 'etoile' | 'oeil' | 'oeilnon' | 'clavier' | 'curseur' | 'loupe' | 'image' | 'info' | 'nuage' | 'ecranplus' | 'clavier2' | 'souris2' | 'sticks' | 'vibre' | 'oeil2' | 'passkey' | 'lettre' | 'chercher' | 'alerte' | 'lien' | 'stop' | 'rec' | 'partage' | 'stats' | 'menuClavier' | 'fin' | 'grille' | 'plein' | 'muet' | 'microno' | 'cam' | 'camno' | 'commandes' | 'sessionPartage' | 'sessionClavier' | 'sessionFin' | 'max' | 'auto' | 'globe' | 'sessionStats' | 'aide' | 'vite' | 'rond' | 'haut' | 'sessionTv' | 'sessionTablet' | 'sessionPhone' | 'effacer' | 'envoi'
export function mark(product?: Product, tint?: Tint, options?: { size?: string | number; label?: string }): string
export function productName(product: Product): string
export const ICONS: Record<IconName, string>
export function icon(name: IconName, size?: string | number): string
