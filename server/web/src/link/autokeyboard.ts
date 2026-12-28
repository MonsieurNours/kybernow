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

/** De même, pour un ordinateur qui ne voit pas les clics (Linux). */
export const NEAR_MS = 1000

/** Ce que dit l'ordinateur (`HostEvent::TextField` du correctif Kyber 0093). */
export interface Said {
  field: Field
  /** L'écran de verrouillage est affiché. */
  locked: boolean
  /** L'ordinateur voit les clics : `clicked` fait foi, et il redit un champ cliqué. */
  clicks: boolean
  /** Le dernier clic, à l'instant, est dans ce champ. */
  clicked: boolean
}

const FIELDS: Field[] = ['elsewhere', 'text', 'password', 'number', 'search', 'pin']

export function parseField(word: unknown): Field {
  return FIELDS.find((f) => f === word) ?? 'unknown'
}

export class AutoKeyboard {
  private field: Field = 'unknown'
  private locked = false
  /** Le premier mot de l'ordinateur, et s'il a déjà dit autre chose que « ne sait pas ». */
  private begun: number | null = null
  private known = false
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

  /** La personne a ouvert ou replié le clavier elle-même ; pas après un ordre « close ». */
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

  hears({ field, locked, clicks, clicked }: Said, now: number): Order {
    // « Ne sait pas » d'abord, un instant, n'est pas encore une réponse.
    this.begun ??= now
    const first = !this.known && now - this.begun <= AIMED_MS
    if (field !== 'unknown') this.known = true
    const unlocked = this.locked && !locked
    const same = this.field === field && this.locked === locked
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
      const touched = this.aimedAt !== null && now - this.aimedAt <= (clicks ? AIMED_MS : NEAR_MS)
      const aimed = touched && (clicked || !clicks)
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
