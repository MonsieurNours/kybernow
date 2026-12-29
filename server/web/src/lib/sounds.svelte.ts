// Les sons de l'interface (docs/sons.md) dans le navigateur : famille « Atelier », allumés d'office. Une sortie à part,
// jamais celle de la session. Le navigateur retient le son jusqu'au premier clic : avant, on se tait ; ensuite, rien
// n'attend un son, et une sortie absente ne se dit pas.

import passUrl from '../../../../brand/v3/produits/sons/pass.flac?url'
import backUrl from '../../../../brand/v3/produits/sons/back.flac?url'
import knockUrl from '../../../../brand/v3/produits/sons/knock.flac?url'
import keyUrl from '../../../../brand/v3/produits/sons/key.flac?url'
import clapUrl from '../../../../brand/v3/produits/sons/clap.flac?url'
import snagUrl from '../../../../brand/v3/produits/sons/snag.flac?url'
import { kept } from './kept'

/** Passage, Retour, Toc toc, Clé, Clap, Accroc. Ni Cran ni Lampe : pas de manette hors session ici, ni de réveil. */
export type Sound = 'pass' | 'back' | 'knock' | 'key' | 'clap' | 'snag'
const FILES: Record<Sound, string> = { pass: passUrl, back: backUrl, knock: knockUrl, key: keyUrl, clap: clapUrl, snag: snagUrl }

const KEY = 'kybernow.sounds'
/** Pendant une session, 12 dB plus bas, et ces deux-là seulement. */
const QUIET = 10 ** (-12 / 20)
const IN_SESSION: Sound[] = ['knock', 'clap']
/** Un son qui en coupe un autre l'efface en 8 ms. */
const FADE = 0.008
/** Deux « Toc toc » : trois secondes d'écart au moins. */
const KNOCK_APART = 3000
/** Au-delà (sortie longue à revenir), le son n'accompagne plus rien. */
const TOO_LATE = 150
/** Sans son pendant ce temps, la sortie est rendue. */
const REST = 5000

function stored(): boolean {
  try {
    return kept.getItem(KEY) !== 'off'
  } catch {
    return true
  }
}

/** « Sons de l'interface », pour ce navigateur (le temps de l'onglet, ouvert depuis le relais). */
export const sounds = $state({ on: stored() })

export function setSounds(on: boolean) {
  sounds.on = on
  try {
    if (on) kept.removeItem(KEY)
    else kept.setItem(KEY, 'off')
  } catch {
    // Sans stockage, le choix vaut pour cette visite.
  }
  if (on) wake()
  else {
    hush()
    rest()
  }
}

let wanted: Sound[] = []
let context: AudioContext | null = null
const ready = new Map<Sound, AudioBuffer>()
let playing: { source: AudioBufferSourceNode; gain: GainNode } | null = null
let resting: ReturnType<typeof setTimeout> | undefined
/** La session couvre l'écran ; `mic` : le micro part vers l'ordinateur. */
let session: { mic: () => boolean } | null = null

/** La page dit les sons dont elle se sert ; ils se lisent au premier clic, réglage allumé. */
export function useSounds(names: Sound[]): () => void {
  wanted = names
  const first = () => wake()
  // Un clic, ou une touche : ce que les navigateurs prennent pour un accord. Chaque fois, tant que la sortie n'est pas là.
  addEventListener('click', first, true)
  addEventListener('keydown', first, true)
  return () => {
    removeEventListener('click', first, true)
    removeEventListener('keydown', first, true)
  }
}

function wake() {
  if (context || !sounds.on || typeof AudioContext === 'undefined') return
  try {
    context = new AudioContext({ latencyHint: 'interactive' })
  } catch {
    return
  }
  const c = context
  for (const name of wanted)
    fetch(FILES[name])
      .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(String(r.status)))))
      .then((b) => c.decodeAudioData(b))
      .then((b) => void ready.set(name, b))
      .catch(() => {})
  later()
}

const rest = () => void context?.suspend().catch(() => {})
function later() {
  clearTimeout(resting)
  resting = setTimeout(rest, REST)
}

/** La session prend l'écran, ou le rend (`null`). */
export function inSession(s: { mic: () => boolean } | null) {
  session = s
}

/** Coupe en 8 ms le son en cours : un autre part, ou le micro s'allume (docs/sons.md, règles 3 et 4). */
export function hush() {
  if (!playing || !context) return
  const { source, gain } = playing
  playing = null
  const now = context.currentTime
  gain.gain.setValueAtTime(gain.gain.value, now)
  gain.gain.linearRampToValueAtTime(0, now + FADE)
  source.stop(now + FADE)
}

/** Joue ce son maintenant, ou se tait : coupé, pas encore de clic, page cachée, micro allumé, session en cours. */
export function play(name: Sound) {
  const c = context
  const buffer = ready.get(name)
  if (!sounds.on || !c || !buffer) return
  if (session && (session.mic() || !IN_SESSION.includes(name))) return
  const asked = performance.now()
  const start = () => {
    if (!sounds.on || performance.now() - asked > TOO_LATE) return
    hush()
    const source = c.createBufferSource()
    const gain = c.createGain()
    source.buffer = buffer
    gain.gain.value = session ? QUIET : 1
    source.connect(gain).connect(c.destination)
    const mine = { source, gain }
    source.onended = () => playing === mine && (playing = null)
    playing = mine
    source.start()
    later()
  }
  if (c.state === 'running') start()
  else c.resume().then(start, () => {})
}

/** « Toc toc » : une fois par demande, trois secondes d'écart au moins. Rend la fonction à qui donner les demandes en cours. */
export function knocker(): (ids: string[], silent?: boolean) => void {
  let known = new Set<string>()
  let last = -Infinity
  return (ids, silent = false) => {
    const fresh = ids.some((id) => !known.has(id))
    known = new Set(ids)
    if (!fresh || silent || performance.now() - last < KNOCK_APART) return
    last = performance.now()
    play('knock')
  }
}
