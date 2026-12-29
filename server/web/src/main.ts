import { mount } from 'svelte'
import '../../../brand/v3/produits/web/kybernow.css'
import '$cristal/cristal.css'
import './admin/admin.css'
import { setAppearance } from '$cristal'
import App from './admin/App.svelte'
import { loadTexts } from './admin/text'
import { ready as textsReady } from './lib/i18n/index.svelte'

// La vitrine (KYBERNOW_VITRINE) : un écran précis des maquettes, pour le banc. Développement seulement.
const q = new URLSearchParams(location.search)
const ready = import.meta.env.DEV && q.has('vitrine') ? await (await import('./admin/vitrine')).prepare(q) : null
if (!ready) setAppearance('system')
await Promise.all([textsReady, loadTexts()])
mount(App, { target: document.getElementById('app')! })
ready?.()
