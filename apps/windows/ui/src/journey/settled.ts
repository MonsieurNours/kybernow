/** Ce qui vient d'apparaître ne reçoit pas le clic visé ailleurs : une liste qui change ne répond qu'une demi-seconde plus tard. */
const WAIT = 500

export class Settled {
  private key: string | null = null
  private at = -WAIT
  /** À chaque dessin, avec ce que la liste montre. */
  watch(key: string) {
    if (this.key !== null && key !== this.key) this.at = performance.now()
    this.key = key
  }
  pick(run: () => void) {
    return () => void (performance.now() - this.at >= WAIT && run())
  }
}
