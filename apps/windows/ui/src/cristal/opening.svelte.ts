// L'ouverture de l'app (docs/mouvement.md, « Démarrage ») : la fenêtre reste cachée jusqu'à la première image du bloc,
// éteint et à sa place ; il s'allume, et l'accueil paraît en 640 ms. L'accueil accepte un clic ou une touche dès qu'il se
// voit, jamais avant. Lecture longue : rien avant deux secondes, puis ce que l'app fait.
import type { BlockView, Place } from '../../../../../brand/v3/produits/web/plongee.js'
import { STARTUP } from '../../../../../brand/v3/produits/web/bloc.js'
import { invoke } from '../lib/api'
import { demo } from './demo'

export type Start = 'normal' | 'first' | 'title'
const wait = (ms: number) => new Promise<void>((ok) => setTimeout(ok, ms))
/** Le bloc prêt, ou la fenêtre se montre sans l'attendre davantage. */
const PATIENCE = 1200

export class Opening {
  /** `reading` : rien encore ; `slow`, puis `long` : la lecture dure ; `done` : l'accueil est là. */
  phase = $state<'reading' | 'slow' | 'long' | Start | 'done'>('reading')
  /** L'accueil se voit : il répond. */
  awake = $state(false)
  private view!: (v: BlockView) => void
  private block = new Promise<BlockView>((ok) => (this.view = ok))
  /** Un écran de la vitrine est déjà ouvert. */
  constructor(open = false) {
    if (!open) {
      // Une touche ou un clic parti avant l'accueil ne lui est pas destiné ; ceux de Windows (Alt) passent.
      for (const kind of ['keydown', 'keyup', 'pointerdown', 'click'] as const) addEventListener(kind, this.deaf, { capture: true })
      return
    }
    this.awake = true
    this.phase = 'done'
    this.timers.forEach(clearTimeout)
    if (import.meta.env.DEV) demo.opening = this
  }
  private timers = [setTimeout(() => void this.slow(), 2000), setTimeout(() => this.phase === 'slow' && (this.phase = 'long'), 8000)]
  private deaf = (e: Event) => {
    if (this.awake || (e instanceof KeyboardEvent && (e.altKey || e.key === 'Tab'))) return
    // La barre de titre, et les boutons d'une lecture longue.
    if (e.target instanceof Element && e.target.closest('.reading, header')) return
    e.preventDefault()
    e.stopImmediatePropagation()
  }
  private wakes() {
    this.awake = true
    for (const kind of ['keydown', 'keyup', 'pointerdown', 'click'] as const) removeEventListener(kind, this.deaf, { capture: true })
  }
  private beam: ReturnType<typeof setInterval> | undefined

  ready = (v: BlockView) => {
    this.view(v)
    if (import.meta.env.DEV) demo.view = v
  }
  /** L'accueil n'est pas encore là. */
  get closed() {
    return this.phase === 'reading' || this.phase === 'slow' || this.phase === 'long'
  }
  get reading() {
    return this.phase === 'slow' || this.phase === 'long'
  }

  private async drawn(): Promise<BlockView | null> {
    const v = await Promise.race([this.block, wait(PATIENCE).then(() => null)])
    if (v) await Promise.race([v.ready, wait(PATIENCE)])
    return v
  }
  private async slow() {
    const v = await this.drawn()
    if (this.phase !== 'reading') return
    this.phase = 'slow'
    // Le trait passe et repasse dans la coupe : l'app travaille.
    const pass = () => (v?.block.beam(0, 0), v?.block.beam(1, 1800))
    pass()
    this.beam = setInterval(pass, 2400)
    await this.show()
  }
  /** La fenêtre se dévoile sur l'image qui vient d'être dessinée. */
  private async show() {
    await Promise.race([new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))), wait(80)])
    await invoke('home_ready').catch(() => {})
  }

  /** Tout est lu, ou la personne n'attend plus. `off` : l'ordinateur montré est éteint, le bloc le reste. */
  async begin(kind: Start, at: () => Place, off = false) {
    if (!this.closed) return
    this.timers.forEach(clearTimeout)
    const v = await this.drawn()
    if (!this.closed) return
    clearInterval(this.beam)
    const late = this.phase !== 'reading'
    if (v) {
      v.block.startup(kind, at(), at())
      if (off) v.block.setLife(0, 0)
    }
    this.phase = kind
    if (!late) await this.show()
    // À mi-chemin de son arrivée, l'accueil se lit.
    const [from, to] = kind === 'first' ? STARTUP.first.home : STARTUP.normal.home
    setTimeout(() => this.wakes(), (from + to) / 2)
    setTimeout(() => (this.phase = 'done'), STARTUP.normal.home[1] + 60)
  }
}
