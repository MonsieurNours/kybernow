// Les textes lus au fur et à mesure, sans page : essayé sans navigateur.

type Shelf<D extends string, L, T> = { lang: L; trees: Partial<Record<D, T>> }

/** Lit des domaines dans une langue et les ajoute à ceux déjà là, appels simultanés compris. Deux langues de suite : la dernière gagne. */
export function shelf<D extends string, L, T>(read: (domain: D, lang: L) => Promise<T>, now: () => Shelf<D, L, T>, put: (next: Shelf<D, L, T>) => void) {
  const asked = new Set<D>()
  let target: L | undefined
  return async function load(domains: D[], lang: L): Promise<void> {
    domains.forEach((d) => asked.add(d))
    target = lang
    const need = [...asked].filter((d) => now().lang !== lang || !now().trees[d])
    const results = await Promise.allSettled(need.map((d) => read(d, lang)))
    if (target !== lang) return
    const got: Partial<Record<D, T>> = {}
    let error: PromiseRejectedResult | undefined
    results.forEach((r, i) => {
      if (r.status === 'fulfilled') got[need[i]] = r.value
      else {
        error ??= r
        // Un domaine illisible ne retient pas les suivants ; un domaine déjà affiché reste demandé.
        if (!now().trees[need[i]]) asked.delete(need[i])
      }
    })
    const last = now()
    if (last.lang === lang) put({ lang, trees: { ...last.trees, ...got } })
    else if (!error) put({ lang, trees: got })
    else target = last.lang // jamais une page à moitié dans une autre langue
    if (error) throw error.reason
  }
}
