// Les écrans de session du banc : les commandes communes, telles que l'app Windows les montre (même démonstration, mêmes
// gestes), et le bouton « son » que seul un navigateur demande. Développement seulement.
import { mount } from 'svelte'
import '$cristal/session/touch.css'
import type { Data } from '../../../../apps/windows/ui/src/session/demo.svelte'
import { showSession } from '../../../../apps/windows/ui/src/session/vitrine'
import SoundButton from './SoundButton.svelte'

export async function show(q: URLSearchParams, data: unknown) {
  const web = q.get('vitrine') === 'web.session'
  await showSession(web ? 'session.bureau.image' : q.get('vitrine')!, q, data as { fr: Data; en: Data })
  if (web) mount(SoundButton, { target: document.querySelector('.sc-app')!, props: { onclick: () => {} } })
}
