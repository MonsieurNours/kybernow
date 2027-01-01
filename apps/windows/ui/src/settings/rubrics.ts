// Où vit chaque réglage : ses rubriques, dans l'ordre du rail. La recherche des réglages et celle de l'accueil les lisent.
import type { IconName } from '$cristal'

export type Place = { id: string; icon: IconName; rows: string[] }
/** Pour ce PC seulement. */
export const MINE: Place[] = [
  { id: 'image', icon: 'image', rows: ['codec', 'debit', 'couleurs', 'transport', 'adaptatif', 'def', 'agrandir', 'nettete', 'hz', 'sync', 'vus', 'garder'] },
  { id: 'son', icon: 'sound', rows: ['voies', 'micro', 'camera'] },
  { id: 'commandes', icon: 'pad', rows: ['menu', 'souris', 'stylet', 'immersif', 'cmd', 'manette', 'presse'] },
  { id: 'connexion', icon: 'route', rows: ['chemin', 'directe', 'invrelais', 'reconnexion'] },
]
/** Sur l'ordinateur : pour tous les appareils. */
export const THEIRS: Place[] = [
  { id: 'ecrans', icon: 'ecran', rows: ['virtuel', 'jeudef', 'hdrpc', 'gamma', 'sonpc', 'qualite', 'essai'] },
  { id: 'veille', icon: 'power', rows: ['reveil', 'reveilpar', 'reveille', 'essaireveil', 'eveille', 'demarrer', 'inactif'] },
  { id: 'apps', icon: 'apps', rows: ['ouvrir', 'fermer', 'saufbureau', 'titres', 'catalogue', 'titresinv', 'titrespret'] },
  { id: 'invites', icon: 'guests', rows: ['partage', 'parler'] },
  { id: 'pret', icon: 'lend', rows: ['pretok', 'duree', 'steam', 'permises', 'prenom'] },
  { id: 'videos', icon: 'recordings', rows: ['enreg', 'gardervid', 'dossier'] },
  { id: 'maj', icon: 'update', rows: ['version', 'canal', 'relance'] },
]
export const APP: Place[] = [
  { id: 'comptes', icon: 'accounts', rows: [] },
  { id: 'general', icon: 'reglages', rows: ['langue', 'apparence', 'sons', 'ouverture', 'accueil'] },
  { id: 'appareil', icon: 'laptop', rows: ['hdrcal', 'quelmicro', 'echo', 'batterie'] },
  { id: 'manettes', icon: 'sticks', rows: [] },
  { id: 'raccourcis', icon: 'clavier', rows: ['rappel'] },
  { id: 'playstation', icon: 'pad', rows: ['psn', 'consoles'] },
  { id: 'majapp', icon: 'update', rows: ['versionapp', 'canalapp'] },
  { id: 'apropos', icon: 'info', rows: ['journal', 'licences'] },
]
/** Ce que l'app n'a pas encore (`available`) : ces lignes n'existent pas. */
export const ABSENT = { agrandir: 'sharpUpscale', nettete: 'sharpUpscale', hz: 'frameRate', directe: 'directPath', sons: 'sounds', hdrcal: 'hdrSetup', licences: 'licences' } as const
