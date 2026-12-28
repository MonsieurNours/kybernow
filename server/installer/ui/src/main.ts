import { mount } from 'svelte'
import { setAppearance } from '$cristal'
import { load, type Lang } from '$cristal/texts'
import '../../../../brand/v3/produits/web/kybernow.css'
import '$cristal/cristal.css'
import { tx } from './station/texts'
import './station/station.css'

const target = document.getElementById('app')!
const query = new URLSearchParams(location.search)

/** La langue du système, donnée par l'installateur ; dans un navigateur, la sienne ou `?lang`. */
const lang: Lang = /^fr/i.test(window.__knLang ?? query.get('lang') ?? navigator.language) ? 'fr' : 'en'

// Dans l'installateur, pas de menu contextuel ni de zoom du navigateur.
if (window.ipc) {
  window.addEventListener('contextmenu', (e) => e.preventDefault())
  window.addEventListener('wheel', (e) => e.ctrlKey && e.preventDefault(), { passive: false })
}

async function start() {
  setAppearance('system')
  if (import.meta.env.DEV && query.has('vitrine')) {
    const { prepare } = await import('./station/vitrine')
    const ready = await prepare(query)
    const { default: App } = await import('./station/App.svelte')
    mount(App, { target, props: { frozen: true } })
    return ready()
  }
  document.documentElement.lang = lang
  await load(['installer'], lang)
  document.title = tx('installer', 'windowTitle')
  const { default: App } = await import('./station/App.svelte')
  mount(App, { target })
}

void start()
