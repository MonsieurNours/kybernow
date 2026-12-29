// Langue de la console et du client web (/link) : celle du navigateur
// (`navigator.languages` : français si la première commence par « fr »,
// anglais sinon), ou le choix fait dans la console ou le client web
// (« Auto », « Français », « English »), gardé dans ce navigateur.
//
// Les textes vivent dans `fr.json` (la source) et `en.json`, mêmes clés,
// objets imbriqués par écran. Une clé absente en anglais retombe sur le
// français s'il est déjà lu ; `npm run check` compare les deux fichiers (scripts/i18n-check.mjs), aucune ne manque.
//
// La page ne lit que sa langue (`ready`, à attendre avant de monter l'app) ; l'autre vient quand on la choisit.

import { untrack } from 'svelte'
import { kept } from '../kept'

export type Lang = 'fr' | 'en'
export type LangChoice = 'auto' | Lang

export const LANGS: Lang[] = ['fr', 'en']
const KEY = 'kybernow.lang'
type Catalog = Record<string, unknown>
const files = import.meta.glob<Catalog>('./{fr,en}.json', { import: 'default' })
let catalogs = $state.raw<Partial<Record<Lang, Catalog>>>({})
/** Des catalogues déjà lus (essais). */
export function provide(given: Partial<Record<Lang, Catalog>>) {
  catalogs = { ...catalogs, ...given }
}
/** L'apostrophe droite des fichiers (docs/i18n.md) devient courbe à l'écran, comme dans les textes des maquettes. */
export function typeset<T>(tree: T): T {
  if (typeof tree === 'string') return tree.replace(/(?<=[\p{L}\d])'(?=[\p{L}\d«{])/gu, '’') as T
  if (tree && typeof tree === 'object') return Object.fromEntries(Object.entries(tree).map(([k, v]) => [k, typeset(v)])) as T
  return tree
}
async function read(lang: Lang) {
  if (!catalogs[lang]) provide({ [lang]: typeset(await files[`./${lang}.json`]()) })
}
let asked: Lang | null = null
/** Passe à `lang` une fois ses textes là : la page ne montre jamais une clé. Le dernier choix gagne. */
async function use(lang: Lang): Promise<void> {
  asked = lang
  const now = () => {
    i18n.lang = lang
    applyDocumentLang()
  }
  if (catalogs[lang]) return now()
  try {
    await read(lang)
    if (asked === lang) now()
  } catch (e) {
    console.error('langue :', e)
  }
}

/** Langue du navigateur : français si sa première langue l'est, anglais sinon. */
export function systemLang(): Lang {
  const first = (typeof navigator !== 'undefined' && (navigator.languages?.[0] ?? navigator.language)) || ''
  return first.toLowerCase().startsWith('fr') ? 'fr' : 'en'
}

function loadChoice(): LangChoice {
  try {
    const v = kept.getItem(KEY)
    if (v === 'fr' || v === 'en') return v
  } catch {
    // Stockage indisponible (navigation privée) : langue du navigateur.
  }
  return 'auto'
}

const initial = loadChoice()

/**
 * État réactif : `choice` (réglage), `lang` (langue en vigueur) et
 * `platform`, le système de la Station (`/api/session`) : sur une Station
 * Mac ou Linux, un texte propre à Windows est remplacé par sa version Mac ou
 * Linux, rangée sous la même clé dans `macos` ou `linux` (docs/i18n.md).
 */
export const i18n = $state({ choice: initial, lang: initial === 'auto' ? systemLang() : initial, platform: 'windows' as 'windows' | 'macos' | 'linux' })

/** Système de la Station, donné par `/api/session`. */
export function setPlatform(platform: string | null | undefined) {
  i18n.platform = platform === 'macos' || platform === 'linux' ? platform : 'windows'
}

/** Rend la main une fois la page dans cette langue. */
export function setLangChoice(choice: LangChoice): Promise<void> {
  i18n.choice = choice
  const done = use(choice === 'auto' ? systemLang() : choice)
  try {
    if (choice === 'auto') kept.removeItem(KEY)
    else kept.setItem(KEY, choice)
  } catch {
    // Sans stockage, le choix vaut pour cette visite.
  }
  return done
}

/** `<html lang>` suit la langue (lecteurs d'écran, césure). */
export function applyDocumentLang() {
  if (typeof document !== 'undefined') document.documentElement.lang = i18n.lang
}

// Un autre onglet (console ou client web) a changé la langue.
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (e) => {
    if (e.key === KEY || e.key === null) {
      const choice = loadChoice()
      i18n.choice = choice
      use(choice === 'auto' ? systemLang() : choice)
    }
  })
  window.addEventListener('languagechange', () => {
    if (i18n.choice === 'auto') use(systemLang())
  })
}

export type Params = Record<string, string | number | null | undefined>

function lookup(catalog: Record<string, unknown>, key: string): unknown {
  let node: unknown = catalog
  for (const part of key.split('.')) {
    if (node === null || typeof node !== 'object') return undefined
    node = (node as Record<string, unknown>)[part]
  }
  return node
}

function fill(text: string, params?: Params): string {
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name] ?? '') : whole))
}

/**
 * Texte de `key` (« overview.title ») dans la langue en vigueur, `{nom}`
 * remplacé par `params.nom`. Repli : le français, puis la clé elle-même.
 * Lu dans un gabarit ou un `$derived`, il suit les changements de langue.
 */
export function t(key: string, params?: Params): string {
  const p = i18n.platform
  const mine = catalogs[i18n.lang] ?? {}
  const text = (p !== 'windows' ? lookup(mine, `${p}.${key}`) : undefined) ?? lookup(mine, key) ?? lookup(catalogs.fr ?? {}, key)
  return typeof text === 'string' ? fill(text, params) : key
}

/**
 * Texte au singulier ou au pluriel : `key` est un objet `{ "one": …, "other": … }`
 * (`{n}` y est le nombre). Français : 0 et 1 au singulier ; anglais : 1 seulement.
 */
export function tn(key: string, n: number, params?: Params): string {
  const one = i18n.lang === 'fr' ? Math.abs(n) < 2 : Math.abs(n) === 1
  return t(`${key}.${one ? 'one' : 'other'}`, { n, ...params })
}

/** Locale des dates et nombres : « fr-FR », ou la variante anglaise du navigateur. */
export function locale(): string {
  if (i18n.lang === 'fr') return 'fr-FR'
  const nav = typeof navigator !== 'undefined' ? (navigator.languages ?? [navigator.language]) : []
  return nav.find((l) => l?.toLowerCase().startsWith('en')) ?? 'en-US'
}

/** « A », « A et B », « A, B et C » (« A, B and C »). */
export function list(items: string[]): string {
  if (items.length <= 1) return items[0] ?? ''
  return t('common.list', { rest: items.slice(0, -1).join(', '), last: items[items.length - 1] })
}

/** En-tête à joindre aux appels de l'API : la console répond dans cette langue. */
/** Lu sans être suivi (WEB-08) : un effet qui appelle l'API ne repart pas à chaque changement de langue. */
export function langHeaders(): Record<string, string> {
  return { 'accept-language': untrack(() => i18n.lang) }
}

applyDocumentLang()
/** Les textes de la langue de départ, à attendre avant de monter l'app. */
export const ready = read(initial === 'auto' ? systemLang() : initial)
