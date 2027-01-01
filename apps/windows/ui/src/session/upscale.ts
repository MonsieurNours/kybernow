// L'agrandissement dans le panneau Image d'une session (docs/agrandissement.md).
import type { DisplaysInfo, Settings, Stats } from '../lib/api'

type Shown = { on: boolean; sharpness: number; help: string; warn: boolean }

/** Coupé tout seul, l'interrupteur est éteint : le choix de la personne, lui, reste gardé. Rien si la carte graphique
 *  ne sait pas agrandir. Avant la première mesure, l'aide des réglages (`help`). */
export function upscaleShown(settings: Settings, plan: DisplaysInfo, stats: Stats | null, help: string): Shown | undefined {
  const now = stats?.upscale
  if (stats && !now) return undefined
  return { on: (settings.upscale ?? plan.upscale ?? false) && !now?.cut, sharpness: settings.sharpness ?? 40, help: now?.help ?? help, warn: !!now?.cut }
}
