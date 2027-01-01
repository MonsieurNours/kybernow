// L'écran suit la fenêtre (docs/ecran-fenetre.md) : ce que le cœur propose, demande ou annonce, textes et boutons compris.
import type { NoticeFacts } from '$cristal/session'

export type Follow = { kind: 'offer' | 'question' | 'cleared' | 'failed'; title: string | null; text: string | null; buttons: string[]; /** Le nom de la commande, dans le panneau Image. */ command: string }

/** L'avis posé sur l'image. Il s'efface seul, et s'effacer n'est pas répondre : la commande reste dans le panneau Image. */
export function followNotice(f: Follow, answer: (yes: boolean) => void): NoticeFacts {
  const yes = () => answer(true)
  return {
    title: f.title ?? undefined,
    text: f.text ?? '',
    icon: 'image',
    tone: f.kind === 'failed' ? 'averti' : '',
    ms: f.kind === 'question' ? 10_000 : 8000,
    buttons: f.kind === 'question' ? [{ label: f.buttons[0], run: () => answer(false) }, { label: f.buttons[1], run: yes, primary: true }] : f.buttons.map((label) => ({ label, run: yes })),
  }
}
