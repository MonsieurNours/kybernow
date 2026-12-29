// Ce que le bloc raconte pendant un parcours : éteint et sans image tant que l'ordinateur est inconnu, il s'éclaire à
// mesure qu'on avance, et prend la dernière image dès que vous êtes acceptés. La page dit, l'accueil dessine (App.svelte).
export type Look = {
  /** Sa place : grand à côté du texte, petit, ou à côté d'un prêt. */
  at: 'journey' | 'near' | 'loan'
  /** Le cristal : 1 vivant, 0 éteint. */
  life: number
  /** La dernière image derrière lui. */
  picture: string | null
  /** Le trait de la coupe, de 0 à 1. */
  beam?: number
  /** Entrouvert, de 0 à 1. */
  ajar?: number
}
export const DARK: Look = { at: 'journey', life: 0, picture: null }

class Current {
  now = $state.raw<Look | null>(null)
  /** La vitrine seulement : l'image des maquettes, là où l'app n'en a pas. */
  fake = $state.raw<string | null>(null)
}
export const look = new Current()

/** Une page donne son bloc tant qu'elle est là : `$effect(() => show({...}))`. */
export function show(l: Look) {
  look.now = l
  return () => {
    // La page suivante a déjà donné le sien.
    if (look.now === l) look.now = null
  }
}
