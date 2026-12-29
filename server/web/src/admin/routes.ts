// Les adresses d'Admin (`#/acces/ajouter/code`), et celles des versions d'avant, qui restent en favori ou dans un guide.

export type Space = 'home' | 'access' | 'network' | 'security' | 'help'
export const SPACES: { id: Space; path: string }[] = [
  { id: 'home', path: '' },
  { id: 'access', path: 'acces' },
  { id: 'network', path: 'reseau' },
  { id: 'security', path: 'securite' },
  { id: 'help', path: 'depannage' },
]

/** Chaque ancienne page et chacun de ses onglets : où ils sont passés, et l'endroit à montrer dans la page. */
export const LEGACY: Record<string, string | [path: string, section: string]> = {
  ensemble: '',
  dashboard: '',
  'image-son': 'depannage/image',
  'image-son/ecran': ['depannage/image', 'ecran'],
  'image-son/son': ['depannage/image', 'son'],
  'image-son/micro': ['depannage/avance', 'micro'],
  'image-son/commandes': ['depannage/image', 'commandes'],
  display: ['depannage/image', 'ecran'],
  audio: ['depannage/image', 'son'],
  enregistrements: 'depannage/videos',
  appareils: 'acces',
  devices: 'acces',
  'acces/appareils': 'acces',
  'appareils/appareils': 'acces',
  'appareils/invitations': 'acces',
  'appareils/partage': 'partage',
  'appareils/hors-de-chez-vous': ['reseau', 'relais'],
  'hors-de-chez-vous': ['reseau', 'relais'],
  // Pas une ancienne adresse : « Régler le réseau », depuis l'accueil.
  'reseau/relais': ['reseau', 'relais'],
  compte: 'acces/compte',
  pret: 'acces/pret',
  utilisateurs: 'acces/utilisateurs',
  users: 'acces/utilisateurs',
  'acces/comptes': 'acces/utilisateurs',
  systeme: 'depannage',
  'systeme/redemarrage': 'depannage/ordinateur',
  'systeme/maj': 'depannage/ordinateur',
  updates: 'depannage/ordinateur',
  'systeme/serveur': 'depannage/ordinateur',
  'systeme/journaux': 'depannage/journal',
  logs: 'depannage/journal',
  'systeme/avance': 'depannage/avance',
  advanced: 'depannage/avance',
  settings: 'depannage/avance',
}

/** L'adresse d'aujourd'hui, et l'endroit de la page à montrer. */
export function resolve(hash: string): { path: string; section: string } {
  const p = hash.replace(/^#?\/?/, '').replace(/\/$/, '')
  const to = Object.hasOwn(LEGACY, p) ? LEGACY[p] : p
  return typeof to === 'string' ? { path: to, section: '' } : { path: to[0], section: to[1] }
}

export type Page = 'home' | 'events' | 'share' | 'access' | 'add' | 'account' | 'users' | 'lend' | 'lendNow' | 'network' | 'security' | 'keys' | 'password' | 'help' | 'image' | 'videos' | 'station' | 'log' | 'advanced'
/** Les adresses des pages ; celles qui ont une suite (`acces/ajouter/code`) commencent par la leur. */
const PAGES: [path: string, page: Page, more?: true][] = [
  ['', 'home'],
  ['evenements', 'events'],
  ['partage', 'share'],
  ['acces', 'access'],
  ['acces/ajouter', 'add', true],
  ['acces/compte', 'account'],
  ['acces/utilisateurs', 'users', true],
  ['acces/pret/maintenant', 'lendNow'],
  ['acces/pret', 'lend', true],
  ['reseau', 'network'],
  ['securite', 'security'],
  ['securite/cles', 'keys'],
  ['securite/mot-de-passe', 'password'],
  ['depannage', 'help'],
  ['depannage/image', 'image'],
  ['depannage/videos', 'videos'],
  ['depannage/ordinateur', 'station'],
  ['depannage/journal', 'log'],
  ['depannage/avance', 'advanced'],
]
/** La page d'une adresse. Rien : une adresse inconnue, l'accueil la remplace. */
export const pageOf = (path: string): Page | undefined => PAGES.find(([p, , more]) => p === path || (more && path.startsWith(`${p}/`)))?.[1]

/** L'espace allumé dans la barre. Les événements et le partage sont des pages de l'accueil. */
export const spaceOf = (path: string): Space => (['events', 'share', undefined].includes(pageOf(path)) ? 'home' : (SPACES.find((s) => s.path === path.split('/')[0])?.id ?? 'home'))
