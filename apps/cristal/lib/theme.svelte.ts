// Le thème d'une page 0.90 : celui de Windows, ou celui choisi. `data-theme` porte toujours une
// valeur : le bloc, les vignettes et les captures n'ont pas à relire la préférence du système.

export type Appearance = 'system' | 'light' | 'dark'
export type Theme = 'light' | 'dark'

export const theme = $state<{ appearance: Appearance; now: Theme }>({ appearance: 'system', now: 'dark' })

let system: MediaQueryList | null = null

function apply() {
  theme.now = theme.appearance === 'system' ? (system?.matches === false ? 'light' : 'dark') : theme.appearance
  document.documentElement.dataset.theme = theme.now
}

/** À appeler avant le montage ; puis à chaque changement du réglage. */
export function setAppearance(a: Appearance) {
  if (!system) {
    system = matchMedia('(prefers-color-scheme: dark)')
    system.addEventListener('change', apply)
  }
  theme.appearance = a
  apply()
}
