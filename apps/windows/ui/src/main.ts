import { mount } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import './app.css'
import '$cristal/cristal.css'
import './lib/nomenu'
import { startAppearance } from './lib/appearance.svelte'
import { applyLang } from './lib/lang'

const q = new URLSearchParams(location.search)
// La vitrine (KYBERNOW_VITRINE) : un écran précis des maquettes, pour le banc. Développement seulement.
const session = import.meta.env.DEV && q.has('vitrine') ? await import('./session/vitrine') : null
const settings = session ? await import('./settings/vitrine.svelte') : null
if (session?.isSession(q.get('vitrine')!)) {
  await session.showSession(q.get('vitrine')!, q, await (await fetch('/_vitrine/donnees.json')).json())
} else if (settings?.isSettings(q.get('vitrine')!)) {
  await settings.showSettings(q.get('vitrine')!, q, await (await fetch('/_vitrine/donnees.json')).json())
} else {
  const vitrine = import.meta.env.DEV && q.has('vitrine') ? await (await import('./lib/vitrine')).prepare(q) : null
  if (!vitrine) startAppearance()
  await applyLang()
  const { default: App } = await import('./App.svelte')
  const app = mount(App, { target: document.getElementById('app')! })
  vitrine?.(app)
}
