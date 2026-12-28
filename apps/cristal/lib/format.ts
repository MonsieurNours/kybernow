// Mettre une valeur dans un texte des catalogues, sans dépendre d'une page : essayé sans navigateur.

export type Params = Record<string, string | number>

/** Suit une étoile venue d'un nom, invisible : `strong` ne la prend pas pour du gras. */
const KEEP = '\u2060'

/** Un nom qui commence par une voyelle (accents compris) ou un h : « d’Atelier », « d’Hugo-PC ». */
export const elides = (name: string) => /^[aeiouyhàâäéèêëîïôöùûüÿæœ]/i.test(name.trim())

/** `{nom}` remplacé par sa valeur ; en français, « de {nom} » et « que {nom} » s'élident devant une voyelle. */
export function fill(text: string, params: Params, french: boolean): string {
  if (french)
    text = text.replace(/\b(d|D|qu|Qu)e \{(\w+)\}/g, (all, head: string, name: string) => (name in params && elides(String(params[name])) ? `${head}’{${name}}` : all))
  return text.replace(/\{(\w+)\}/g, (all, name: string) => (name in params ? String(params[name]).replaceAll('*', `*${KEEP}`) : all))
}

/** « Un *mot* en gras » : des morceaux, un sur deux en gras. Une étoile d'un nom reste une étoile. */
export const strong = (text: string) =>
  text
    .split(new RegExp(`\\*(?!${KEEP})`))
    .map((part, i) => ({ part: part.replaceAll(`*${KEEP}`, '*'), bold: i % 2 === 1 }))
    .filter((x) => x.part !== '')

export type Tree = { [key: string]: string | Tree }

export function lookup(tree: Tree | undefined, key: string): string | undefined {
  let node: string | Tree | undefined = tree
  for (const part of key.split('.')) {
    if (typeof node !== 'object') return undefined
    node = node[part]
  }
  return typeof node === 'string' ? node : undefined
}

/** Les valeurs d'un groupe numéroté (`d.0`, `d.1`…), dans l'ordre. */
export function listAt(tree: Tree | undefined, key: string): string[] {
  let node: string | Tree | undefined = tree
  for (const part of key.split('.')) node = typeof node === 'object' ? node[part] : undefined
  return typeof node === 'object' ? Object.values(node).filter((v): v is string => typeof v === 'string') : []
}
