import { mount } from 'svelte'
import { setAppearance } from '$cristal'
import { load, type Lang } from '$cristal/texts'
import '../../../../../brand/v3/produits/web/kybernow.css'
import '$cristal/cristal.css'
import './setup.css'
import { s } from './texts'

const target = document.getElementById('app')!
const query = new URLSearchParams(location.search)
/** La langue de Windows, donnée par l'installateur ; dans un navigateur, la sienne ou `?lang`. */
const lang: Lang = /^fr/i.test(query.get('lang') ?? navigator.language) ? 'fr' : 'en'

// Dans l'installateur, pas de menu contextuel ni de zoom du navigateur.
if (window.ipc) {
  window.addEventListener('contextmenu', (e) => e.preventDefault())
  window.addEventListener('wheel', (e) => e.ctrlKey && e.preventDefault(), { passive: false })
}

async function start() {
  setAppearance('system')
  if (import.meta.env.DEV && query.has('vitrine')) {
    const { prepare } = await import('./vitrine')
    const ready = await prepare(query)
    const { default: App } = await import('./App.svelte')
    mount(App, { target, props: { frozen: true } })
    return ready()
  }
  document.documentElement.lang = lang
  await load(['system'], lang)
  document.title = s('common.kybernowLinkInstallation')
  const { default: App } = await import('./App.svelte')
  mount(App, { target })
}

void start()
