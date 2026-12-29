// KYBERNOW_VITRINE : sert le panneau de la Station au banc (tests/maquettes), avec les vues que calcule le vrai code
// (examples/vitrine.rs). Pour regarder à la main : node server/tray/view/vitrine/serveur.mjs, puis l'adresse affichée.
import { execFileSync } from 'node:child_process'
import { createServer } from 'node:http'
import { existsSync, readFileSync } from 'node:fs'
import { extname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const HERE = fileURLToPath(new URL('.', import.meta.url))
const ROOT = join(HERE, '../../../..')
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.woff2': 'font/woff2', '.webp': 'image/webp', '.json': 'application/json' }
const FILES = {
  '/kybernow.css': 'brand/v3/produits/web/kybernow.css',
  '/symboles.js': 'brand/v3/produits/web/symboles.js',
  '/mouvement.js': 'brand/v3/produits/web/mouvement.js',
  '/fonts/archivo.woff2': 'brand/v3/fonts/web/Archivo-wdth-wght.woff2',
  '/fonts/martian.woff2': 'brand/v3/fonts/web/MartianMono-wdth-wght.woff2',
  '/vitrine.js': 'server/tray/view/vitrine/vitrine.js',
}

/** Toutes les vues, d'un seul lancement du code Rust. */
export function vues() {
  const env = { ...process.env, PATH: `/opt/homebrew/opt/rustup/bin:${process.env.HOME}/.cargo/bin:${process.env.PATH}` }
  return JSON.parse(execFileSync('cargo', ['run', '-q', '-j4', '--example', 'vitrine', '--features', 'vitrine', '--', join(ROOT, 'tests/maquettes/catalogue/barre.json')], { cwd: join(ROOT, 'server/tray/view'), env, maxBuffer: 1 << 28 }))
}

/** `all` : d'autres vues pour la même page, celles de Link (tests/maquettes/plateformes/panneau-link.mjs). */
export async function serveur(all = vues()) {
  const s = createServer((q, r) => {
    const path = new URL(q.url, 'http://x').pathname
    const file = path === '/' ? 'server/tray/panel/index.html' : FILES[path] ?? (path.startsWith('/maquette/') ? `docs/refonte-0.90/cristal/img/${path.slice(10)}` : `server/tray/panel${path}`)
    if (path === '/vues.json') return r.writeHead(200, { 'content-type': TYPES['.json'] }).end(JSON.stringify(all))
    if (path.includes('..') || !existsSync(join(ROOT, file))) return r.writeHead(404).end()
    let body = readFileSync(join(ROOT, file))
    if (path === '/') body = String(body).replace('<script type="module" src="/panel.js">', '<script type="module" src="/vitrine.js"></script>\n<script type="module" src="/panel.js">')
    r.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body)
  })
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok))
  return { url: `http://127.0.0.1:${s.address().port}/`, vues: all, ferme: () => new Promise((ok) => { s.closeAllConnections(); s.close(ok) }) }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { url } = await serveur()
  console.log(`${url}?vitrine=barre.win.station.repos&langue=fr&theme=sombre`)
}
