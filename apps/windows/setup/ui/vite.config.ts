import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Version affichée : celle de l'installateur (Cargo.toml), une seule source.
const cargo = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8')
const version = /^version\s*=\s*"([^"]+)"/m.exec(cargo)?.[1] ?? '0.0.0'

// Les polices de l'identité (brand/v3), une seule copie.
const brand = fileURLToPath(new URL('../../../../brand/v3', import.meta.url))

export default defineConfig({
  plugins: [svelte()],
  define: { __APP_VERSION__: JSON.stringify(version) },
  resolve: { alias: { $brand: brand } },
  server: { fs: { allow: ['.', brand] } },
})
