// Où vit chaque réglage : ses rubriques, dans l'ordre du rail. La recherche des réglages et celle de l'accueil les lisent.
import type { IconName } from '$cristal'
import { available } from '../cristal/available.svelte'
import { isMacStation, type Computer } from '../lib/api'
import type { Rights, Settings } from './station.svelte'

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

/** Les rubriques que sa Station ne connaît pas. */
const KNOWN: Record<string, (all: Settings) => unknown> = { ecrans: (a) => a.screen, invites: (a) => a.share, pret: (a) => a.lend?.available, videos: (a) => a.recordings }
export const hasRubric = (id: string, all: Settings | null) => !all || !(id in KNOWN) || !!KNOWN[id](all)

/**
 * Les lignes que cet ordinateur et ce PC n'ont pas : ni montrées par sa page, ni trouvées par les deux recherches.
 * `all`, `rights` : ce que sa Station a dit la dernière fois ; rien avant une première lecture, et tout se propose.
 */
export function missing(c: Computer, others: Computer[], all: Settings | null, rights: Rights | null, mic: boolean, mock = false): Set<string> {
  const no = new Set<string>()
  const drop = (on: unknown, ...ids: string[]) => on || ids.forEach((id) => no.add(id))
  for (const [id, f] of Object.entries(ABSENT)) drop(available[f], id)
  const os = c.info?.os || c.os
  drop(mic, 'micro')
  drop(mock || isMacStation(os), 'cmd')
  drop(/^windows/i.test(os), 'gamma')
  // Éteint, il ne dit plus s'il connaît la connexion directe.
  drop(mock || !c.info || c.info.direct, 'directe')
  drop(mock || others.length, 'reveilpar')
  drop(mock || (c.online !== false && others.some((o) => o.online === false && (o.wake?.length ?? 0) > 0)), 'essaireveil')
  drop(mock || !rights || rights.restart, 'relance')
  if (!all) return no
  drop(all.waking, 'reveilpar', 'reveille', 'essaireveil')
  drop(all.awake, 'eveille')
  drop(mock || all.idle, 'inactif')
  drop(all.startup, 'demarrer')
  drop(all.update?.channel, 'canal')
  drop(all.titles, 'titres', 'catalogue', 'titresinv', 'titrespret')
  drop(all.lend, 'titrespret')
  drop(all.lend && 'duration' in all.lend, 'duree')
  return no
}
