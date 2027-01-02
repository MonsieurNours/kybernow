// La pièce du client web (docs/plongee.md) : le bloc, la dernière image derrière lui, et l'écran posé à côté. Elle
// reste sous la session le temps de la connexion ; la première image arrivée, le bloc s'ouvre et l'on entre dedans.
import { theme } from '$cristal'
import type { BlockView, Phase } from '../../../../brand/v3/produits/web/plongee.js'
import { V } from '../../../../brand/v3/produits/web/mouvement.js'
import { inSession, play } from '../lib/sounds.svelte'
import { hole } from './hole'
import type { LiveSession } from './livesession.svelte'

type Scene = 'page' | 'connecting' | 'session'

export const room = $state({
  /** `page` : une page à côté du bloc ; `connecting` : la session se prépare ; `session` : elle couvre tout. */
  scene: 'page' as Scene,
  /** 1 : l'ordinateur répond ; 0 : son serveur d'image est arrêté. */
  life: 1,
  /** L'image recouvre la page : plus rien par-dessus. */
  covered: false,
  /** La session se voit déjà, dans l'ouverture du bloc ou sous le fondu. */
  through: false,
  /** La dernière image de l'ordinateur (adresse), ou rien. */
  picture: null as string | null,
  /** Ce que montre le fond : cette image floutée ; nette dès que le bloc s'ouvre dessus. */
  behind: null as string | null,
})

/** La session en cours : la pièce montre ses étapes et sa fin. */
let session = $state.raw<LiveSession | null>(null)
export const live = () => session
export const setLive = (s: LiveSession | null) => (session = s)

let view: BlockView | null = null
/** La pièce : elle s'ouvre sur la session, posée dessous. */
let wall: HTMLElement | null = null
const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches
let entered: (() => void) | null = null
let late: ReturnType<typeof setTimeout> | undefined
let fading: Animation | null = null
export function attach(v: BlockView | null, el: HTMLElement | null) {
  view = v
  wall = el
}

export function connecting() {
  shut()
  room.scene = 'connecting'
  if (room.covered) view?.block.close()
  room.covered = false
}
/** Une étape franchie : un tiers du trait. */
export function step(n: number, of: number) {
  if (room.scene === 'connecting' && !room.covered) view?.block.step(n, of)
}

/**
 * La première image de la session est là, déjà dessinée dessous : le bloc s'ouvre et la dévoile. L'image n'attend jamais
 * le dessin : sans bloc, ou s'il tarde, elle vient aussitôt.
 */
export function dive() {
  if (room.scene === 'session' || entered) return
  entered = () => {
    shut()
    room.scene = 'session'
    room.covered = true
    inSession({ mic: () => !!session?.mic.shown && session.mic.lit })
    view?.block.videoReady()
  }
  late = setTimeout(() => entered?.(), 1200)
  if (!view || document.hidden) return entered()
  if (calm()) return fade(V.block.reducedOpen)
  const soft = room.behind
  if (room.picture) room.behind = room.picture
  if (soft && soft !== room.behind) URL.revokeObjectURL(soft)
  view.block.open()
}
/** Rien où entrer (mouvement réduit, ou pas encore de dernière image) : la vidéo vient en fondu (docs/mouvement.md). */
function fade(duration: number) {
  if (!entered || room.through) return
  room.covered = room.through = true
  play('pass')
  fading = wall?.animate({ opacity: [1, 0] }, { duration, easing: 'ease-out', fill: 'forwards' }) ?? null
  if (fading) fading.finished.then(() => entered?.(), () => {})
  else entered()
}
/**
 * L'ouverture laisse voir la session elle-même, et non sa dernière image : la pièce est percée là où les moitiés
 * s'écartent (docs/plongee.md, « Niveau 2 », étape 3). La vidéo n'est ni recopiée, ni retardée.
 */
function pierce() {
  if (!wall || !view) return
  const [v, w] = [view, wall]
  let first = v.onframe
  // Avec chaque dessin du bloc, dans la même image que lui.
  const cut: typeof v.onframe = (f) => {
    first?.(f)
    first = undefined
    v.onframe = entered ? cut : undefined
    if (!entered) return
    w.style.clipPath = hole(v.block.opening, v.block.place, { width: innerWidth, height: innerHeight, top: scrollY, end: w.offsetHeight })
  }
  v.onframe = cut
}
/** Le passage est fait, ou abandonné en route : la pièce est de nouveau entière. */
function shut() {
  entered = null
  clearTimeout(late)
  room.through = false
  fading?.cancel()
  fading = null
  wall?.style.removeProperty('clip-path')
}

export function phase(p: Phase) {
  // La dernière image est prête trop tard, le fondu est parti : il mène seul à la session.
  if (p === 'opening' && room.scene === 'connecting' && !room.through) {
    room.covered = room.through = true
    play('pass')
    pierce()
  }
  if (p === 'waiting') fade(V.block.crossfade)
  if (p === 'inside') entered?.()
}

/** La session finit : l'image rentre dans le bloc si elle a été vue, sinon le trait s'éteint. */
export function leave(failed = false) {
  const shown = room.scene === 'session'
  // Une panne dit Accroc à la place de Retour ; une connexion abandonnée ne dit rien.
  inSession(null)
  if (failed) play('snag')
  else if (shown) play('back')
  shut()
  if (shown) view?.block.pose(1, 1)
  const url = room.picture
  room.scene = 'page'
  if (url && room.behind === url) void lay(url)
  room.covered = false
  view?.block.close()
}

/** Plus personne ici n'a le droit de voir l'ordinateur : sa dernière image s'en va. */
export function forget() {
  const old = new Set([room.picture, room.behind])
  room.picture = room.behind = null
  for (const u of old) if (u) URL.revokeObjectURL(u)
}

/** Pose le fond flouté de l'image `url`. Partie entre-temps (déconnexion) ou remplacée, rien n'en reste. */
async function lay(url: string) {
  const soft = await soften(url)
  if (room.picture !== url || room.scene !== 'page') return void (soft !== url && URL.revokeObjectURL(soft))
  const old = room.behind
  room.behind = soft
  if (old && old !== soft && old !== url) URL.revokeObjectURL(old)
}
/** La dernière image de l'ordinateur, relue par l'accueil ; l'ancienne est rendue une fois la nouvelle posée. */
export async function show(url: string) {
  const old = room.picture
  room.picture = url
  await lay(url)
  if (old && old !== room.picture && old !== room.behind) URL.revokeObjectURL(old)
}
/** Le thème ou la fenêtre a changé : le fond se refait. */
export async function again() {
  if (room.picture && room.scene === 'page') await lay(room.picture)
}
/** L'image de fond : cadrée comme la fenêtre et floutée une fois pour toutes, au lieu d'un flou à chaque dessin. */
async function soften(url: string): Promise<string> {
  try {
    const img = new Image()
    img.src = url
    await img.decode()
    const c = document.createElement('canvas')
    const [w, h, over] = [(c.width = innerWidth), (c.height = innerHeight), 24]
    const g = c.getContext('2d')!
    const k = Math.max((w + 2 * over) / img.width, (h + 2 * over) / img.height)
    const [dw, dh] = [img.width * k, img.height * k]
    const at: [number, number, number, number] = [(w - dw) / 2, (h - dh) / 2, dw, dh]
    if ('filter' in g) {
      g.filter = `blur(12px) saturate(0.8)${theme.now === 'dark' ? ' brightness(1.13)' : ''}`
      g.drawImage(img, ...at)
      if (theme.now === 'dark') {
        // Le bloc pose l'image sous un voile un peu plus épais que celui des maquettes : ce que l'encre y ajoute est
        // retiré d'avance.
        g.filter = 'none'
        g.globalCompositeOperation = 'difference'
        g.fillStyle = 'rgb(9 13 18)'
        g.fillRect(0, 0, w, h)
      }
    } else {
      // Safari : pas de filtre sur une toile ; réduite puis agrandie en deux fois.
      const s = document.createElement('canvas')
      s.width = Math.ceil(w / 16)
      s.height = Math.ceil(h / 16)
      const sg = s.getContext('2d')!
      sg.imageSmoothingQuality = 'high'
      sg.drawImage(img, at[0] / 16, at[1] / 16, dw / 16, dh / 16)
      const ctx = g as CanvasRenderingContext2D
      ctx.imageSmoothingQuality = 'high'
      ctx.drawImage(s, 0, 0, w, h)
    }
    const blob = await new Promise<Blob | null>((r) => c.toBlob(r, 'image/webp', 0.9))
    return blob ? URL.createObjectURL(blob) : url
  } catch {
    return url
  }
}
