// Le clavier de l'appareil d'après le champ de texte de l'ordinateur
// (docs/clavier-automatique.md). La même machine que `rules::keyboard` du cœur
// (apps/core/rules/src/keyboard.rs), que le client web n'a pas ; les deux
// rejouent apps/core/rules/src/keyboard.json (autokeyboard.test.ts).
//
// Un navigateur n'ouvre son clavier que pendant un toucher : la page montre un
// bouton « Clavier » près du champ au lieu de l'ouvrir (Session.svelte).

/** Ce que dit l'ordinateur ; un mot inconnu vaut `unknown`. */
export type Field = 'unknown' | 'elsewhere' | Keys
export type Keys = 'text' | 'password' | 'number' | 'search' | 'pin'
export type Order = Keys | 'close' | null

/** Un champ visé depuis moins longtemps est celui que la personne voulait. */
export const AIMED_MS = 3000

/** Le temps laissé à l'ordinateur pour dire qu'un toucher a quitté le champ. */
export const STILL_MS = 600

const FIELDS: Field[] = ['elsewhere', 'text', 'password', 'number', 'search', 'pin']

export function parseField(word: unknown): Field {
  return FIELDS.find((f) => f === word) ?? 'unknown'
}

export class AutoKeyboard {
  private field: Field = 'unknown'
  private locked = false
  /** L'ordinateur voit les clics, et redit le champ qui en reçoit un (pas Linux). */
  private clicks = false
  private heard = false
  /** Ouvert par ces règles (avec ces touches), par la personne, ou fermé. */
  private up: { keys: Keys } | 'hand' | null = null
  private aimedAt: number | null = null

  constructor(private enabled: boolean) {}

  /** Coupé par le réglage, ou par un clavier physique ; un clavier ouvert le reste. */
  setEnabled(on: boolean) {
    this.enabled = on
    if (!on && this.up) this.up = 'hand'
  }

  /** La personne vient de cliquer sur l'ordinateur. */
  aimed(now: number) {
    this.aimedAt = now
  }

  /** `STILL_MS` après un clic : le clavier de l'ordinateur est-il resté dans un champ ? */
  still(now: number): Order {
    const field = this.field
    const since = this.aimedAt === null ? 0 : now - this.aimedAt
    if (since < STILL_MS || since > AIMED_MS || !this.enabled || this.clicks || this.up) return null
    if (field === 'unknown' || field === 'elsewhere') return null
    this.up = { keys: field }
    return field
  }

  /** La personne a ouvert ou replié le clavier elle-même. */
  byHand(open: boolean) {
    this.up = open ? 'hand' : null
    if (!open) this.aimedAt = null
  }

  /** « ABC » sur le pavé du code PIN. */
  letters(): Order {
    if (!this.up || this.up === 'hand' || this.up.keys !== 'pin') return null
    this.up = { keys: 'password' }
    return 'password'
  }

  /** Un toucher sur l'image va à l'ordinateur au lieu de replier le clavier. */
  get tapGoesThrough(): boolean {
    return this.enabled && !!this.up && this.up !== 'hand' && this.field !== 'unknown'
  }

  hears(field: Field, locked: boolean, clicks: boolean, now: number): Order {
    this.clicks = clicks
    const first = !this.heard
    const unlocked = this.locked && !locked
    const same = this.field === field && this.locked === locked
    this.heard = true
    this.field = field
    this.locked = locked
    if (!this.enabled) return null
    if (unlocked) {
      // Le champ qui retrouve le clavier derrière n'a pas été visé.
      this.aimedAt = null
      return this.close()
    }
    if (this.up === 'hand') return null
    if (field === 'elsewhere') return this.close()
    if (field === 'unknown') return null
    if (this.up && (same || this.up.keys === field)) return null
    if (!this.up) {
      const aimed = this.aimedAt !== null && now - this.aimedAt <= AIMED_MS
      if (!aimed && !(locked && first)) return null
    }
    this.up = { keys: field }
    return field
  }

  private close(): Order {
    if (!this.up || this.up === 'hand') return null
    this.up = null
    return 'close'
  }
}

/** Le clavier du navigateur pour ces touches ; `text` : celui de toujours. */
export function applyKeys(input: HTMLTextAreaElement, keys: Keys) {
  input.inputMode = { text: '', password: 'text', number: 'decimal', search: 'search', pin: 'numeric' }[keys]
  input.enterKeyHint = keys === 'search' ? 'search' : ''
}
