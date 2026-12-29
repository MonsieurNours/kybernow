import { mount } from 'svelte'
import { isMac } from './mac/bridge'
import { i18n, t } from './lib/i18n/index.svelte'

const target = document.getElementById('app')!
document.documentElement.lang = i18n.lang

// Dans l'installateur, pas de menu contextuel ni de zoom du navigateur.
if ((window as { ipc?: unknown }).ipc) {
  window.addEventListener('contextmenu', (e) => e.preventDefault())
  window.addEventListener('wheel', (e) => e.ctrlKey && e.preventDefault(), { passive: false })
}

async function windows() {
  const [{ default: App }, { load, tx }, { setAppearance }] = await Promise.all([
    import('./win/App.svelte'),
    import('$cristal/texts'),
    import('$cristal'),
    import('../../../../brand/v3/produits/web/kybernow.css'),
    import('$cristal/cristal.css'),
    import('./win/win.css'),
  ])
  setAppearance('system')
  const query = new URLSearchParams(location.search)
  if (import.meta.env.DEV && query.has('vitrine')) {
    const { prepare } = await import('./win/vitrine')
    const ready = await prepare(query)
    mount(App, { target, props: { frozen: true } })
    return ready()
  }
  await load(['installer'], i18n.lang === 'en' ? 'en' : 'fr')
  document.title = tx('installer', 'windowTitle')
  mount(App, { target })
}

// Sur Mac (ou `?mac` dans un navigateur) : les fenêtres de la Station pour Mac, encore à l'ancien dessin.
async function mac() {
  document.title = t('documentTitle')
  const [{ default: MacApp }] = await Promise.all([import('./mac/MacApp.svelte'), import('./app.css')])
  mount(MacApp, { target })
}

void (isMac ? mac() : windows())
