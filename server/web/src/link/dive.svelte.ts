// La pièce du client web (docs/plongee.md) : le bloc, la dernière image derrière lui, et l'écran posé à côté. Elle
// reste sous la session le temps de la connexion ; la première image arrivée, le bloc s'ouvre et l'on entre dedans.
import { theme } from '$cristal'
import type { BlockView, Phase } from '../../../../brand/v3/produits/web/plongee.js'
import type { LiveSession } from './livesession.svelte'

type Scene = 'page' | 'connecting' | 'session'

export const room = $state({
  /** `page` : une page à côté du bloc ; `connecting` : la session se prépare ; `session` : elle couvre tout. */
  scene: 'page' as Scene,
  /** 1 : l'ordinateur répond ; 0 : son serveur d'image est arrêté. */
  life: 1,
  /** L'image recouvre la page : plus rien par-dessus. */
  covered: false,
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
let entered: (() => void) | null = null
export const attach = (v: BlockView | null) => (view = v)

export function connecting() {
  entered = null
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
  let late: ReturnType<typeof setTimeout>
  entered = () => {
    entered = null
    clearTimeout(late)
    room.scene = 'session'
    room.covered = true
    view?.block.videoReady()
  }
  late = setTimeout(() => entered?.(), 1200)
  if (!view || document.hidden) return entered()
  if (room.picture) room.behind = room.picture
  view.block.open()
}
export function phase(p: Phase) {
  if (p === 'opening' && room.scene === 'connecting') room.covered = true
  // Sans dernière image, rien où entrer : la vidéo vient tout de suite.
  if (p === 'inside' || p === 'waiting') entered?.()
}

/** La session finit : l'image rentre dans le bloc si elle a été vue, sinon le trait s'éteint. */
export function leave() {
  const shown = room.scene === 'session'
  entered = null
  if (shown) view?.block.pose(1, 1)
  const url = room.picture
  if (url && room.behind === url) void soften(url).then((soft) => room.scene === 'page' && room.picture === url && (room.behind = soft))
  room.scene = 'page'
  room.covered = false
  view?.block.close()
}

/** La dernière image de l'ordinateur, relue par l'accueil ; l'ancienne est rendue. */
export async function show(url: string) {
  const old = [room.picture, room.behind]
  room.picture = url
  const soft = await soften(url)
  if (room.picture !== url || room.scene !== 'page') return
  room.behind = soft
  for (const u of new Set(old)) if (u) URL.revokeObjectURL(u)
}
/** Le thème ou la fenêtre a changé : le fond se refait. */
export async function again() {
  const url = room.picture
  if (!url || room.scene !== 'page') return
  const old = room.behind
  const soft = await soften(url)
  if (room.picture !== url || room.scene !== 'page') return URL.revokeObjectURL(soft)
  room.behind = soft
  if (old && old !== url) URL.revokeObjectURL(old)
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
