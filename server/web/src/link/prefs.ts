// Réglages du client web, et dernière session, gardés dans ce navigateur.

import { kept } from '../lib/kept'
import type { Size, SizeChoice } from './device'

export type Profile = 'jeu' | 'bureau' | 'max'
export type Transport = 'auto' | 'fiable' | 'rapide'
export type Codec = 'auto' | 'h264' | 'hevc' | 'pyrowave'
export type TouchMode = 'trackpad' | 'direct'
export type MouseMode = 'auto' | 'bureau' | 'jeu'

export interface Prefs extends SizeChoice {
  profile: Profile
  /** L'ordinateur crée un écran à la taille de celui-ci. */
  virtualDisplay: boolean
  /** Débit réglé à la main (Mbit/s), ou null : celui du profil. */
  bitrate: number | null
  audio: boolean
  clipboard: boolean
  fullscreen: boolean
  transport: Transport
  codec: Codec
  touch: TouchMode
  /** « Ouvrir le clavier tout seul » : le bouton « Clavier » près d'un champ de texte touché. */
  autoKeyboard: boolean
  /** Souris : capturée en mode jeu (déplacements bruts), libre en mode bureau. */
  mouse: MouseMode
  /** « Ctrl agit comme ⌘ », face à une Station Mac seulement (allumé tant qu'on ne l'a pas éteint). */
  controlAsCommand: boolean
  /** Micro envoyé à l'ordinateur : `''` celui du système, sinon l'identifiant du navigateur
   * (gardé même débranché : il revient quand on le rebranche). Allumé ou coupé : par ordinateur
   * (micro.svelte.ts). */
  micDevice: string
  /** « Réduire l'écho et le bruit » : le traitement voix du navigateur. */
  micProcessing: boolean
}

// Clés d'origine (le client web s'appelait /ecran) : gardées telles quelles
// pour ne pas perdre les réglages déjà enregistrés dans le navigateur.
const KEY = 'kybernow.ecran.prefs'
const DEVICE_KEY = 'kybernow.ecran.device'
const LAST_KEY = 'kybernow.ecran.lastSession'

export const PROFILES: Profile[] = ['jeu', 'bureau', 'max']

const SIZES: (Size | null)[] = [null, 'match', 'max4k', 'custom']

export const defaults: Prefs = {
  profile: 'bureau',
  virtualDisplay: true,
  size: null,
  custom: null,
  bitrate: null,
  audio: true,
  clipboard: true,
  fullscreen: true,
  transport: 'auto',
  codec: 'auto',
  touch: 'trackpad',
  autoKeyboard: true,
  mouse: 'auto',
  controlAsCommand: true,
  micDevice: '',
  micProcessing: true,
}

export function loadPrefs(): Prefs {
  try {
    const raw = kept.getItem(KEY)
    if (raw) {
      const p = { ...defaults, ...JSON.parse(raw) }
      if (!PROFILES.includes(p.profile)) p.profile = defaults.profile
      if (!SIZES.includes(p.size)) p.size = null
      if (!(p.custom?.width > 0 && p.custom?.height > 0)) p.custom = null
      return p
    }
  } catch {
    // Stockage indisponible (navigation privée) : réglages par défaut.
  }
  return { ...defaults }
}

export function savePrefs(p: Prefs) {
  try {
    kept.setItem(KEY, JSON.stringify(p))
  } catch {
    // Sans stockage, les réglages valent pour cette visite.
  }
}

/** Réglages qui s'écartent du profil : format, débit ou transport choisis à la main. */
export function isCustom(p: Prefs): boolean {
  return p.bitrate !== null || p.codec !== 'auto' || p.transport !== 'auto'
}

/** Choisir un profil reprend toutes ses valeurs (plus de « Personnalisé »). */
export function pickProfile(p: Prefs, profile: Profile) {
  p.profile = profile
  p.bitrate = null
  p.codec = 'auto'
  p.transport = 'auto'
}

/** Nom du profil envoyé à la console (« Jeu », « Bureau », « Max »,
 * « Personnalisé ») : il ne se traduit pas, comme dans les apps. */
export function profileName(p: Prefs): string {
  if (isCustom(p)) return 'Personnalisé'
  return p.profile === 'jeu' ? 'Jeu' : p.profile === 'max' ? 'Max' : 'Bureau'
}

/** Identifiant stable de ce navigateur pour la liste des appareils de la console. */
export function deviceId(): string {
  try {
    let id = kept.getItem(DEVICE_KEY)
    if (!id) {
      id = crypto.randomUUID()
      kept.setItem(DEVICE_KEY, id)
    }
    return id
  } catch {
    return 'navigateur'
  }
}

/** Dernière session de ce navigateur sur cet ordinateur (rubrique Statistiques). */
export interface LastSession {
  /** Médiane de bout en bout, en ms. */
  median: number
  /** 95e centile, en ms. */
  p95: number | null
  /** Durée de l'image, en secondes. */
  duration: number
  /** Fin de la session (secondes depuis 1970). */
  endedAt: number
  width: number
  height: number
  refresh: number
  /** « HEVC », « H.264 », suivi de « 4:4:4 » s'il y était. */
  codec: string
  mbps: number
}

/** Session gardée à partir de 3 s d'image. */
export const MIN_SESSION_SECONDS = 3

export function loadLastSession(): LastSession | null {
  try {
    const raw = kept.getItem(LAST_KEY)
    if (!raw) return null
    const s = JSON.parse(raw)
    return typeof s?.median === 'number' && Number.isFinite(s.median) ? (s as LastSession) : null
  } catch {
    return null
  }
}

export function saveLastSession(s: LastSession) {
  try {
    kept.setItem(LAST_KEY, JSON.stringify(s))
  } catch {
    // Sans stockage, rien n'est gardé.
  }
}
