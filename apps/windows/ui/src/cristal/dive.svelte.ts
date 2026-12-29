// De l'accueil à la session, et retour. La session est une autre fenêtre (Direct3D) : cette page ne montre
// jamais la vidéo. Elle entre dans la dernière image de l'ordinateur ; l'app dévoile alors la fenêtre de la
// session, au même endroit, avec sa première image déjà affichée. À la fin, dans l'autre sens.
//
//   connect()      l'écran des étapes
//   picture()      la première image est prête, voilée : le bloc s'ouvre
//   (dedans)       `onenter` : l'app dévoile la session
//   entered()      la session est à l'écran, cette page est cachée
//   leave(image)   la session finit : l'image pleine d'abord, puis elle rentre dans le bloc

import { Steps, type Route, type Stage } from '../../../../../brand/v3/produits/web/etapes.js'
import type { BlockView, Phase } from '../../../../../brand/v3/produits/web/plongee.js'

export type Scene = 'home' | 'connecting' | 'session' | 'end'

/** Le fondu vers l'image en mouvement réduit (docs/mouvement.md), en millisecondes. */
const FADE = 220
const calm = matchMedia('(prefers-reduced-motion: reduce)')

export class Dive {
  scene = $state<Scene>('home')
  /** L'image recouvre la page : plus rien par-dessus. */
  covered = $state(false)
  steps = $state.raw(new Steps())
  view: BlockView | null = null
  onenter: () => void = () => {}
  wake: () => void = () => {}

  connect(route: Route) {
    this.steps = new Steps(route, calm.matches)
    // La connexion reprend en pleine session (écrans changés) : le bloc revient avec ses étapes.
    if (this.covered) this.view?.block.close()
    this.covered = false
    this.scene = 'connecting'
  }

  at(stage: Stage) {
    this.steps.at(stage)
    this.wake()
  }

  step(n: number, of: number) {
    if (this.scene === 'connecting' && !this.covered) this.view?.block.step(n, of)
  }

  picture() {
    this.steps.picture()
    this.wake()
    // Pas de bloc (page à peine chargée) : la session n'attend pas le dessin.
    if (this.view) this.view.block.open()
    else this.onenter()
  }

  phase(p: Phase) {
    if (p === 'opening' && this.scene === 'connecting') this.covered = true
    // Sans dernière image (toute première connexion), rien où entrer : le bloc allumé attend la vidéo, elle vient aussitôt.
    // Mouvement réduit : le bloc ne s'ouvre pas, l'image vient en fondu, et la vidéo la remplace une fois le fondu fini.
    if ((p === 'inside' || p === 'waiting') && this.scene === 'connecting') {
      if (p === 'inside' && calm.matches) setTimeout(() => this.scene === 'connecting' && this.onenter(), FADE)
      else this.onenter()
    }
  }

  entered() {
    this.scene = 'session'
    this.covered = true
    this.view?.block.videoReady()
  }

  /** Annulée ou échouée avant l'image. */
  cancel() {
    this.scene = 'home'
    this.covered = false
    this.view?.block.close()
  }

  /** `shown` : l'image a été vue ; sinon le trait s'éteint seulement. */
  async leave(scene: Scene, image: string | null, shown: boolean) {
    const v = this.view
    const leaving = this.steps
    if (v && shown) {
      if (image) await v.picture(image)
      v.block.pose(1, 1)
      // L'image pleine est peinte avant que la fenêtre de la session parte.
      await new Promise<void>((ok) => {
        const late = setTimeout(ok, 160)
        requestAnimationFrame(() => requestAnimationFrame(() => (clearTimeout(late), ok())))
      })
    }
    return () => {
      // Une connexion est repartie entre-temps : la page est à elle.
      if (this.steps !== leaving) return
      this.scene = scene
      this.covered = false
      v?.block.close()
    }
  }

  /** L'accueil est rappelé pendant une session : il se montre tel quel, sans rejouer la fermeture. */
  home() {
    this.scene = 'home'
    this.covered = false
    this.view?.block.pose(0, 0)
  }
}
