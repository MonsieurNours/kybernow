import { mount } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import './lib/nomenu'
import { load } from '$cristal/texts'
import { i18n } from './lib/i18n/index.svelte'
import Session from './session/Session.svelte'

// Les polices avant la première ouverture : sans elles, la barre s'ouvre avec une police de secours, puis se resserre.
await Promise.all([load(['session', 'settings'], i18n.lang === 'en' ? 'en' : 'fr'), ...[...document.fonts].map((f) => f.load().catch(() => {}))])
export default mount(Session, { target: document.getElementById('app')! })
