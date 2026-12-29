import { mount } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import './app.css'
import '$cristal/cristal.css'
import './lib/nomenu'
import { startAppearance } from './lib/appearance.svelte'
import { applyLang } from './lib/lang'

startAppearance()
await applyLang()
const { default: Connexion } = await import('./Connexion.svelte')
mount(Connexion, { target: document.getElementById('app')! })
