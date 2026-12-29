// Le menu « Touches » de la barre de session (docs/link-ui.md, « Barre de session ») : les dix
// combinaisons d'un PC, chacune avec son indication en petit dessous, et face à une Station Mac
// (« Face à une Station Mac ») ses équivalents, envoyés tels quels (⊞ est ⌘ sur le Mac, sans
// l'échange de « Ctrl agit comme ⌘ »). « ⌥ ⌘ Échap » sert aussi au-dessus du clavier à l'écran.

import { sendKey } from './touch'

/** Combinaison envoyée d'un coup : les modificateurs (`key` : « Meta », « Control », « Alt », « Shift »), puis la touche. */
export interface Combo {
  mods: string[]
  key: string
  code: string
}

/** Une entrée du menu : sa combinaison (ou Ctrl + Alt + Suppr, que le moteur envoie lui-même), et les clés de son nom et de
 * son effet dans `ecrans/session` (« keys »). */
export type KeyEntry = (Combo | { cad: true }) & { name: string; does: string }

const entry = (mods: string[], key: string, code: string, name: string, does: string): KeyEntry => ({ mods, key, code, name, does })

/** Les dix entrées d'un PC, dans l'ordre de link-ui. */
export const PC_KEYS: KeyEntry[] = [
  { cad: true, name: 'ctrlAltDel', does: 'lockSwitchUser' },
  entry([], 'Meta', 'MetaLeft', 'alone', 'startMenu'),
  entry(['Alt'], 'Tab', 'Tab', 'altTab', 'switchApps'),
  entry([], 'PrintScreen', 'PrintScreen', 'printScreen', 'screenshot'),
  entry(['Meta'], 'd', 'KeyD', 'd', 'desktop'),
  entry(['Meta'], 'l', 'KeyL', 'l', 'lock'),
  entry(['Alt'], 'F4', 'F4', 'altF4', 'closeTheWindow'),
  entry([], 'Escape', 'Escape', 'esc', 'cancel'),
  entry(['Control', 'Shift'], 'Escape', 'Escape', 'ctrlShiftEsc', 'taskManager'),
  entry([], 'F11', 'F11', 'f11', 'fullScreen'),
]

/** « ⌥ ⌘ Échap » (forcer à quitter), au menu et à la place de « Ctrl+Alt+Suppr » au-dessus du clavier à l'écran, face à une
 * Station Mac. */
export const MAC_FORCE_QUIT: Combo = { mods: ['Alt', 'Meta'], key: 'Escape', code: 'Escape' }

/** Face à une Station Mac. */
export const MAC_KEYS: KeyEntry[] = [
  entry(['Meta'], 'Tab', 'Tab', 'm1', 'switchApp'),
  entry(['Meta'], ' ', 'Space', 'space', 'spotlight'),
  entry(['Control', 'Meta'], 'q', 'KeyQ', 'q', 'lock'),
  entry(['Shift', 'Meta'], '5', 'Digit5', 'n5', 'screenshot'),
  { ...MAC_FORCE_QUIT, name: 'esc2', does: 'forceQuit' },
  entry([], 'Escape', 'Escape', 'esc', 'cancel'),
]

/** Envoie une combinaison à la toile du moteur, telle quelle. */
export function sendCombo(target: HTMLElement | null, c: Combo) {
  sendKey(target, c.key, c.code, new Set(c.mods))
}
