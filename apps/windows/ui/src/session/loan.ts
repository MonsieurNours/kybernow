// Les avis du prêt posés sur l'image : une demande, un créneau qui commence, l'hôte qui reprend l'ordinateur (docs/pret.md).
// Chacun a son heure ; la page des commandes les dessine (`$cristal/session`, Ask.svelte).
import { tx } from '$cristal/texts'
import type { NoticeFacts } from '$cristal/session'

const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)

/** `app` : d'où vient la demande ; `ends` en millisecondes. `slot` : elle vient d'un créneau, l'ami passe devant. */
export type Asked = { name: string; app: string; away: boolean; slot: boolean; ends: number }

/**
 * On veut emprunter l'ordinateur. L'avis reste vingt secondes sur l'image ; ensuite la barre garde la demande jusqu'au bout, pour
 * que rien ne se dessine devant l'image pendant qu'on joue.
 */
export function asked(q: Asked, answer: (yes: boolean) => void, after: (n: NoticeFacts) => void): NoticeFacts {
  const accept = { label: L('accept'), run: () => answer(true), primary: true }
  const decline = { label: L('decline'), run: () => answer(false) }
  return {
    title: L(q.slot ? 'theComputerIsLentTo' : 'wantsToBorrowTheComputer', { a: q.name, t: '{t}' }),
    text: L(q.slot ? 'yourSessionWillCloseNot' : 'ifYouAcceptYourSession'),
    ms: 20000,
    ask: { who: q.slot ? L('sTimeSlot', { a: q.name }) : q.away && q.app ? L('awayFromHome', { d: q.app }) : q.app, strong: q.slot, ends: q.ends, of: 120 },
    buttons: q.slot
      ? [
          { label: L('gotIt'), run: () => {}, primary: true },
          { label: L('notThisTime'), run: () => (answer(false), after(cancelled())) },
        ]
      : [accept, decline],
  }
}
/** « Pas cette fois » : ce créneau-là seulement. */
export const cancelled = (): NoticeFacts => ({ title: L('timeSlotCancelled'), text: '', ms: 6000, ask: {}, buttons: [{ label: L('gotIt'), run: () => {} }] })
/** L'hôte reprend l'ordinateur : en grand, le temps de le lire ; le compte reste ensuite dans la barre. */
export const takenBack = (host: string, ends: number): NoticeFacts => ({ title: L('isTakingTheComputerBack', { h: host, t: '{t}' }), text: L('saveYourGame'), ms: 9000, ask: { brief: true, ends, of: 120 } })
