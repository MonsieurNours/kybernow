import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Version affichée : celle de l'installateur (Cargo.toml), une seule source.
const cargo = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8')
const version = /^version\s*=\s*"([^"]+)"/m.exec(cargo)?.[1] ?? '0.0.0'

// Composants, couleurs et textes communs de la 0.90 (apps/cristal/README.md), lus là où ils sont.
const depot = resolve(import.meta.dirname, '../../../..')

export default defineConfig({
  plugins: [svelte()],
  define: { __APP_VERSION__: JSON.stringify(process.env.KYBERNOW_ESSAI ? `${version} essai` : version) },
  resolve: { alias: { $cristal: resolve(depot, 'apps/cristal') }, dedupe: ['svelte'] },
  server: { fs: { allow: [depot] } },
  build: { target: 'es2022' },
})
