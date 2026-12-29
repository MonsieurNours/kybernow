import { mount } from 'svelte'
import '../../../../brand/v3/produits/web/kybernow.css'
import '$cristal/cristal.css'
import './link.css'
import './old.css'
import { setAppearance } from '$cristal'
import { ready as textsReady } from '../lib/i18n/index.svelte'
import App from './App.svelte'
import { keepConsole } from './journal'
import { loadTexts } from './text'

// « Télécharger le journal » : les messages de la page, gardés dès son ouverture.
keepConsole()

// PyroWave : la sonde (WebGPU, décodage d'une image de test) attend qu'une Station le propose
// (`probeAtLoad`, accueil et session de l'hôte).

// La vitrine (KYBERNOW_VITRINE) : un écran précis des maquettes, pour le banc. Développement seulement.
const q = new URLSearchParams(location.search)
const ready = import.meta.env.DEV && q.has('vitrine') ? await (await import('./vitrine')).prepare(q) : null
if (!ready) setAppearance('system')
await Promise.all([textsReady, loadTexts()])
mount(App, { target: document.getElementById('app')! })
ready?.()
