// La langue de la page : les textes propres à l'app (`i18n`) et ceux des écrans de la 0.90 (`$cristal`), ensemble.
import { load, type Domain } from '$cristal/texts'
import { i18n, setLang } from './i18n/index.svelte'

const DOMAINS: Domain[] = ['link', 'games', 'session']

/** Avant le montage, puis à chaque changement : la page garde l'ancienne langue le temps de lire la nouvelle. */
export async function applyLang(tag: string = i18n.lang) {
  await load(DOMAINS, tag.toLowerCase().startsWith('fr') ? 'fr' : 'en')
  setLang(tag)
}
