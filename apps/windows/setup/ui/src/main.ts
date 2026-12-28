import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { isNative } from './lib/backend'
import { i18n, setLang } from './lib/i18n/index.svelte'

setLang(i18n.lang)

// Dans l'installateur, pas de menu contextuel ni de zoom du navigateur.
if (isNative) {
  window.addEventListener('contextmenu', (e) => e.preventDefault())
  window.addEventListener('wheel', (e) => e.ctrlKey && e.preventDefault(), { passive: false })
}

// Vitrine des maquettes 0.90 (tests/maquettes) : en développement seulement, jamais dans l'installateur livré.
let prete: (() => Promise<void>) | undefined
if (import.meta.env.DEV) {
  const q = new URLSearchParams(location.search)
  if (q.has('vitrine')) prete = await (await import('./lib/vitrine')).prepare(q)
}

export default mount(App, { target: document.getElementById('app')! })
if (import.meta.env.DEV) await prete?.()
