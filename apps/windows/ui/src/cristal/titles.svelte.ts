// Les jeux et les apps d'un ordinateur, tels que l'app les garde (docs/titres.md) : la vue vient du cœur, textes
// compris, déjà dans l'ordre de l'accueil. Ici : l'ordinateur choisi, son rafraîchissement, les favoris.
import { invoke, listen } from '../lib/api'
import { i18n } from '../lib/i18n/index.svelte'

export type Title = {
  id: string
  name: string
  /** Un jeu (jaquette 2:3), sinon une app (icône au centre). */
  game: boolean
  source: string
  source_text: string
  /** Le nom de son image chez l'ordinateur ; nul : elle se dessine (`drawn`). */
  image: string | null
  favourite: boolean
  /** « Hier, 1 h 20 » ; « Pas encore ouvert d'ici ». */
  when: string
  drawn: { initials: string; tint: number; from: string; to: string }
}
export type TitlesView = {
  shelf: 'hidden' | 'reading' | 'empty' | 'ready'
  heading: string
  can_launch: boolean
  resume: string | null
  /** Trop de titres : à dire sous « Tout voir ». */
  note: string | null
  sources: { key: string; text: string }[]
  titles: Title[]
}

const HIDDEN: TitlesView = { shelf: 'hidden', heading: '', can_launch: false, resume: null, note: null, sources: [], titles: [] }
const offset = () => -new Date().getTimezoneOffset() * 60

class Titles {
  private views = $state.raw(new Map<string, TitlesView>())
  of = (id: string | undefined): TitlesView => (id && this.views.get(id)) || HIDDEN
  private set(id: string, v: TitlesView) {
    this.views = new Map(this.views).set(id, v)
  }
  async read(id: string) {
    const v = await invoke<TitlesView | null>('titles_view', { id, utcOffset: offset() }).catch(() => null)
    if (v) this.set(id, v)
  }
  /** Rend l'erreur, à montrer telle quelle. */
  async favourite(id: string, title: Title, on: boolean): Promise<string | null> {
    try {
      this.set(id, await invoke<TitlesView>('titles_favourite', { id, title: title.id, on, utcOffset: offset() }))
      return null
    } catch (e) {
      return String(e)
    }
  }
}
export const titles = new Titles()

/**
 * Vrai une demi-seconde après l'arrivée d'une liste ou un changement de [what] : un double clic sur « Tout voir » n'ouvre pas le
 * titre qui se pose dessous, et une jaquette qui change de place ne prend pas le clic d'une autre.
 */
export function steady(what: () => string): () => boolean {
  const now = $derived(what())
  let at = 0
  $effect(() => {
    void now
    at = performance.now()
  })
  return () => performance.now() - at < 500
}
export const order = (l: Title[]) => l.map((t) => t.id).join('\n')
export const listenTitles = () => listen<string>('titles-changed', (id) => void titles.read(id))

/** L'adresse de l'image d'un titre : l'app la sert, jamais une page du réseau. */
export const titleImage = (computer: string, t: Title) => (t.image ? (/^(https?:|data:|\/)/.test(t.image) ? t.image : `http://knimage.localhost/titre/${encodeURIComponent(computer)}/${t.image}`) : null)

/** Sans accent ni majuscule, pour chercher. */
export const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '')
export const count = (n: number) => n.toLocaleString(i18n.lang === 'en' ? 'en' : 'fr')
