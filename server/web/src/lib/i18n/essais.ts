// Les essais lisent les deux langues d'avance (vite.config.ts, `test.setupFiles`).
import en from './en.json'
import fr from './fr.json'
import { provide } from './index.svelte'

provide({ fr, en })
