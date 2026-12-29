/** Ce qui vient d'apparaître ne reçoit pas le clic visé ailleurs : une page neuve ou une liste qui change ne répond
 *  qu'une demi-seconde plus tard. Le banc des maquettes n'attend pas. */
const WAIT = import.meta.env.DEV && new URLSearchParams(location.search).has('vitrine') ? 0 : 500

export class Settled {
  private key: string | null = null
  private at = performance.now()
  /** À chaque dessin, avec ce que la liste montre. */
  watch(key: string) {
    if (this.key !== null && key !== this.key) this.at = performance.now()
    this.key = key
  }
  pick(run: () => void) {
    return () => void (performance.now() - this.at >= WAIT && run())
  }
}
