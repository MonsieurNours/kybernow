import { resolve } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Cinq pages, servies par l'app Tauri : l'accueil (index.html), la barre de
// session (bar.html), le fond de la connexion des autres écrans (fond.html) et
// la connexion d'une session suivante, dans sa fenêtre (connexion.html,
// plusieurs ordinateurs), et le panneau de l'icône près de l'horloge (tray.html),
// dont la page est celle de la Station (server/tray/panel).
//
// Les composants de la 0.90 ($cristal, apps/cristal) sont communs aux pages de KyberNow : ils se
// servent du Svelte de cette app, et lisent brand/v3 et les textes du cœur là où ils sont.
// `planche.html` les montre tous ; elle n'est pas dans la liste : développement seulement.
const depot = resolve(import.meta.dirname, '../../..')
const web = resolve(depot, 'brand/v3/produits/web')
const panel = resolve(depot, 'server/tray/panel')
export default defineConfig({
  plugins: [
    svelte(),
    // Les polices viennent de brand/v3 (polices.css) ; la Station les sert à une autre adresse.
    { name: 'panneau', enforce: 'pre', transform: (code, id) => (id.startsWith(panel) && id.split('?')[0].endsWith('.css') ? code.replace(/@font-face \{[^}]*\}\n/g, '') : null) },
  ],
  base: './',
  resolve: { alias: { $cristal: resolve(depot, 'apps/cristal'), $panel: panel, '/mouvement.js': resolve(web, 'mouvement.js'), '/symboles.js': resolve(web, 'symboles.js') }, dedupe: ['svelte'] },
  server: { fs: { allow: [depot] } },
  build: {
    target: 'es2022',
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, 'index.html'),
        bar: resolve(import.meta.dirname, 'bar.html'),
        fond: resolve(import.meta.dirname, 'fond.html'),
        connexion: resolve(import.meta.dirname, 'connexion.html'),
        tray: resolve(import.meta.dirname, 'tray.html'),
      },
    },
  },
})
