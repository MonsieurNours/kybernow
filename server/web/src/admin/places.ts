// Une liste relue sans cesse, où l'on clique : une ligne garde sa place tant qu'elle vit, une nouvelle vient après,
// et un clic ne compte pas juste après qu'une ligne est arrivée ou a pris la place d'une autre.
export function places<T extends { id: string }>(age: (x: T) => number) {
  let order: string[] = []
  let moved = -Infinity
  return {
    /** La liste, dans l'ordre des places ; les nouvelles, la plus ancienne d'abord. */
    of(list: T[] = []): T[] {
      const kept = order.flatMap((id) => list.find((x) => x.id === id) ?? [])
      const fresh = list.filter((x) => !order.includes(x.id)).sort((a, b) => age(a) - age(b))
      const all = [...kept, ...fresh]
      // Une ligne arrivée sous le pointeur, ou une ligne partie : celles d'après montent d'un cran.
      if (fresh.length || order.some((id, i) => all[i] && all[i].id !== id)) moved = performance.now()
      order = all.map((x) => x.id)
      return all
    },
    /** Autre chose, au-dessus de la liste, l'a déplacée. */
    shift: () => void (moved = performance.now()),
    /** Faux juste après une arrivée ou un déplacement : le clic visait ce qui était là avant. */
    steady: () => performance.now() - moved > 700,
  }
}
