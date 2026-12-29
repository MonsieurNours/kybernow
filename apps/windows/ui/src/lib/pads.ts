// « Manette vue par les jeux » (docs/dualsense.md) : ce qui marche se lit dans la réponse du cœur (`PadChoice::ui_json`),
// jamais dans une liste écrite ici.
import type { Pad } from '$cristal/session'
import { tx } from '$cristal/texts'
import { t } from './i18n/index.svelte'

export type PadView = 'auto' | 'dualsense' | 'xbox'
export const VIEWS: PadView[] = ['auto', 'dualsense', 'xbox']
export type PadFeature = { key: 'gyroscope' | 'touchpad' | 'adaptiveTriggers' | 'lightbar' | 'hdRumble'; works: boolean; why: 'xbox' | 'computer' | null }
/** `seen` nul : une Station d'avant, qui ne le dit pas. Rien n'est alors promis. */
export type PadSeen = { id: number; seen: 'xbox' | 'dualshock4' | 'dualsense' | null; features: PadFeature[] }
export type PadChoice = { view: PadView; dualsense: boolean | null; pads: PadSeen[] }

/** Ce qu'on garde : le nouveau choix, et l'ancien réglage pour les versions d'avant la 0.90. */
export const kept = (v: PadView) => ({ pad_view: v, gamepad: v === 'dualsense' ? ('fidele' as const) : ('xbox360' as const) })
/** Le choix à cocher d'après les réglages : « Fidèle », d'avant, se coche comme « DualSense ». */
export const checked = (s: { pad_view?: string | null; gamepad: string }): PadView => {
  const v = s.pad_view ?? (s.gamepad === 'fidele' ? 'asis' : 'auto')
  return v === 'asis' ? 'dualsense' : VIEWS.includes(v as PadView) ? (v as PadView) : 'auto'
}

const s = (k: string, v = {}) => tx('session', k, v)
const HELP: Record<PadView, string> = { auto: 'theDualsenseForGamesThat', dualsense: 'gamesShowTheDualsenseButtons', xbox: 'forGamesThatOnlyKnow' }
/** Le nom de ce que voient les jeux ; `null` : ils ne le disent pas. */
export const seenName = (seen: PadSeen['seen']) => (seen === 'dualshock4' ? 'DualShock 4' : seen && s(`gamepadView.${seen}`))

/** Une manette du panneau de la session. `choice` nul : pas encore de réponse. */
export function padLine(p: { id: number; name: string }, n: number, view: PadView, choice: PadChoice | null, own: boolean, colon: string): Pad {
  const it = choice?.pads.find((x) => x.id === p.id)
  const name = (it && seenName(it.seen)) || (own ? s(`gamepadView.${view}`) : '')
  return {
    id: String(p.id),
    name: p.name || s('common.controller'),
    detail: [s('common.player', { n: n + 1 }), name && `${s('gamepadView.seenByGames')}${colon}${name}`].filter(Boolean).join(' · '),
    seen: own ? { options: VIEWS.map((value) => ({ value, label: s(`gamepadView.${value}`) })), value: view, help: `${s(`gamepadViewHelp.${HELP[view]}`)} ${s('gamepadView.theControllerReconnectsForA')}` } : undefined,
    works:
      own && it?.seen
        ? [
            ...it.features.map((f) => ({ label: f.key === 'lightbar' ? t('settings.pad_light') : s(`gamepadFeatures.${f.key}`), ok: f.works, note: f.works ? (f.key === 'hdRumble' ? s('gamepadFeatures.overUsb') : undefined) : f.why === 'xbox' ? s('gamepadFeatures.notAsXbox') : t('settings.pad_not_here') })),
            { label: s('gamepadFeatures.rumble'), ok: true },
          ]
        : undefined,
  }
}

/** Les lignes des réglages : `null` sans session, ou si l'ordinateur ne dit rien. */
export function padRows(choice: PadChoice | null): { row: number; works: boolean }[] | null {
  const it = choice?.pads.find((p) => p.seen && p.features.length) ?? choice?.pads.find((p) => p.seen)
  if (!it) return null
  const ROW = { gyroscope: 2, touchpad: 3, adaptiveTriggers: 4, hdRumble: 5 } as const
  return [{ row: 0, works: true }, { row: 1, works: true }, ...it.features.flatMap((f) => (f.key === 'lightbar' ? [] : [{ row: ROW[f.key], works: f.works }]))]
}
