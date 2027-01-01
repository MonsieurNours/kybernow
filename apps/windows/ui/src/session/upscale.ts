// L'agrandissement dans le panneau Image d'une session (docs/agrandissement.md).
import type { DisplaysInfo, Settings, Stats } from '../lib/api'

type Shown = { on: boolean; sharpness: number; help: string; warn: boolean }

/** Le choix de la personne, sinon ce que fait la session (`stats` : batterie et coupure comprises), sinon ce que prévoient
 *  les réglages (`plan`). Coupé tout seul, l'interrupteur est éteint : le choix, lui, reste gardé. Rien si la carte
 *  graphique ne sait pas agrandir. Avant la première mesure, l'aide des réglages (`help`). */
export function upscaleShown(settings: Settings, plan: DisplaysInfo, stats: Stats | null, help: string): Shown | undefined {
  const now = stats?.upscale
  if (stats && !now) return undefined
  const said = now ?? plan.upscale_held
  return { on: (settings.upscale ?? now?.on ?? plan.upscale ?? false) && !now?.cut, sharpness: settings.sharpness ?? 40, help: said?.help ?? help, warn: !!said?.cut }
}
