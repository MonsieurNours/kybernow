import { mount } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import './app.css'
import '../../../../brand/v3/produits/web/polices.css'
import { startAppearance } from './lib/appearance.svelte'
import './lib/nomenu'
import Fond from './Fond.svelte'

startAppearance()
export default mount(Fond, { target: document.getElementById('app')! })
