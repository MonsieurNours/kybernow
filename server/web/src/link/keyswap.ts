// Face à une Station Mac (docs/link-ui.md, « Face à une Station Mac ») : la
// touche ⊞ d'un PC y arrive en ⌘. « Ctrl agit comme ⌘ », allumé par défaut,
// échange Ctrl et ⊞ (à gauche comme à droite) sur les touches tapées. Le
// client web n'a pas le cœur des apps : mêmes règles que `keymap.rs`
// (`station_is_mac`, `control_as_command`, `swap_control_command`) et
// `InputPipeline::outgoing_scancode`, sur les `code` du navigateur que lit le
// moteur de Kyber.

/** La Station est un Mac : son système (`os` de `/api/stream/info`,
 * « macOS 26.1 ») commence par « macOS » (casse et espaces de tête ignorés). */
export function stationIsMac(os: string | null | undefined): boolean {
  return /^\s*macos/i.test(os ?? '')
}

const SWAP: Record<string, string> = {
  ControlLeft: 'MetaLeft',
  MetaLeft: 'ControlLeft',
  ControlRight: 'MetaRight',
  MetaRight: 'ControlRight',
}

/** Ctrl ↔ ⊞, à gauche comme à droite ; les autres touches inchangées. */
function swapControlCommand(code: string): string {
  return SWAP[code] ?? code
}

/** Le `key` qui va avec un code échangé. */
export function keyOfCode(code: string): string {
  return code.startsWith('Meta') ? 'Meta' : code.startsWith('Control') ? 'Control' : code
}

/**
 * Le code à envoyer pour une touche tapée : Ctrl et ⊞ échangés quand `on`.
 * Un relâchement suit l'appui : la touche se relâche telle qu'elle est partie,
 * même si le réglage a changé entre-temps (`isHeld` : ce que l'ordinateur
 * tient déjà, par code envoyé). Les combinaisons d'un menu (« ⌘ ⇥ ») et les
 * touches à l'écran partent telles quelles, sans passer par ici.
 */
export function outgoingCode(code: string, pressed: boolean, on: boolean, isHeld: (code: string) => boolean): string {
  const swapped = swapControlCommand(code)
  if (swapped === code) return code
  if (!pressed) {
    const self = isHeld(code)
    const other = isHeld(swapped)
    if (self && !other) return code
    if (!self && other) return swapped
  }
  return on ? swapped : code
}

/** La même touche de modification de l'autre côté du clavier ; les autres touches inchangées. */
export function otherSide(code: string): string {
  if (!/^(Control|Shift|Alt|Meta)(Left|Right)$/.test(code)) return code
  return code.endsWith('Left') ? code.replace('Left', 'Right') : code.replace('Right', 'Left')
}

/** Ctrl, Maj et Alt tenus avec un clic (`e`) que l'ordinateur n'a pas, ni d'un
 * côté ni de l'autre : les codes à envoyer avant lui (la gauche, le navigateur
 * ne dit pas le côté). AltGr s'annonce aussi comme Ctrl et Alt : laissés. */
export function missingModifiers(
  e: { ctrlKey: boolean; shiftKey: boolean; altKey: boolean },
  altGr: boolean,
  isHeld: (code: string) => boolean,
  swap: boolean,
): string[] {
  const down = [e.ctrlKey && !altGr && 'ControlLeft', e.shiftKey && 'ShiftLeft', e.altKey && !altGr && 'AltLeft']
  return down
    .filter((c): c is string => !!c)
    .map((c) => outgoingCode(c, true, swap, isHeld))
    .filter((c) => !isHeld(c) && !isHeld(otherSide(c)))
}
