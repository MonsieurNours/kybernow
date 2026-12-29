// node server/web/tests/client.mjs [mot] : ce que le client web garantit, joué dans Chrome sur la page livrée
// (`npm run build --prefix server/web` d'abord), avec un faux Admin et le moteur factice de scripts/fake-kyber.
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import http from 'node:http'
import { extname, join } from 'node:path'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { ecrisPng, lisPng } from '../../../tests/maquettes/moteur/png.mjs'

const web = join(import.meta.dirname, '..')
const seul = process.argv[2]
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.png': 'image/png' }

// ── Le faux Admin ─────────────────────────────────────────────────────
/** Un bureau tout rouge : s'il reste quelque part, il se voit. */
const bureau = (() => {
  const [l, h] = [64, 36]
  const d = Buffer.alloc(l * h * 4)
  for (let i = 0; i < d.length; i += 4) d.set([255, 0, 0, 255], i)
  return ecrisPng({ l, h, d })
})()
let etat
const neuf = () => ({ authenticated: true, moteur: true, apercu: true, lend: { enabled: true, available: true, state: 'free', borrower: null, notice: null, requests: [], code: null }, log: [] })
const ROUTES = {
  'GET /api/session': () => ({ configured: true, authenticated: etat.authenticated, hostname: 'PC du bureau', platform: 'windows', version: '0.90.0' }),
  'GET /api/status': () => ({ activity: { live: null, last: null } }),
  'GET /api/stream/info': () => ({ os: 'Windows 11 Pro', virtual_display: { available: true }, share: { enabled: true }, lend: { enabled: true, available: true }, station: { version: '0.90.0' } }),
  'GET /api/web/ticket': () => ({ token: 'a.e30.b' }),
  'GET /api/lend': () => etat.lend,
  'POST /api/lend/take-back': () => etat.lend,
  'POST /api/logout': () => ((etat.authenticated = false), {}),
  'POST /api/stream/prepare': () => ({ virtual_display: true, kyber_port: 1, heartbeat_seconds: 5 }),
  'POST /api/stream/heartbeat': () => ({ active: true }),
  'POST /api/stream/end': () => ({ ok: true }),
}
const serveur = http.createServer((q, r) => {
  const p = new URL(q.url, 'http://x').pathname
  etat.log.push(`${q.method} ${p}`)
  if (p === '/api/stream/preview' && etat.apercu) return void r.writeHead(200, { 'content-type': 'image/png' }).end(bureau)
  if (p.startsWith('/api/')) {
    const f = ROUTES[`${q.method} ${p}`]
    return void r.writeHead(f ? 200 : 404, { 'content-type': 'application/json' }).end(JSON.stringify(f ? f() : { error: p }))
  }
  if (p === '/link/kyclient_wasm.js' && !etat.moteur) return void r.writeHead(503).end()
  const f = p === '/link/kyclient_wasm.js' ? join(web, 'scripts/fake-kyber/kyclient_wasm.js') : join(web, 'dist', p === '/link/' ? 'link/index.html' : p)
  if (!extname(f) || !existsSync(f)) return void r.writeHead(404).end()
  r.writeHead(200, { 'content-type': TYPES[extname(f)] ?? 'application/octet-stream', 'cross-origin-opener-policy': 'same-origin', 'cross-origin-embedder-policy': 'require-corp' }).end(readFileSync(f))
})
await new Promise((ok) => serveur.listen(0, '127.0.0.1', ok))
const url = `http://127.0.0.1:${serveur.address().port}/link/`
if (!existsSync(join(web, 'dist/link/index.html'))) throw new Error('la page n’est pas construite : npm run build --prefix server/web')

// ── La page ───────────────────────────────────────────────────────────
const chrome = await ouvreChrome()
let p
const pause = (ms) => new Promise((r) => setTimeout(r, ms))
const js = (f, ...a) => p.js(`(${f})(...${JSON.stringify(a)})`)
async function jusqua(f, quoi, ms = 10_000, ...a) {
  for (let i = 0; i < ms / 50; i++) {
    const v = await js(f, ...a).catch(() => null)
    if (v) return v
    await pause(50)
  }
  assert.fail(`${quoi} : jamais ; page : ${(await js(() => document.body.innerText)).slice(0, 300)}`)
}
const texte = (t) => jusqua((t) => document.body.innerText.replaceAll("'", '’').includes(t), t, 10_000, t)
const media = (features = []) => p.d('Emulation.setEmulatedMedia', { features })
/** Note chaque image de la pièce : percée, ouverte ou partie, et depuis quand la session a dessiné. */
const TEMOIN = `localStorage.setItem('kybernow.lang','fr');window.blobs=new Map();
const c=URL.createObjectURL,r=URL.revokeObjectURL;URL.createObjectURL=(b)=>{const u=c.call(URL,b);if(b.type.startsWith('image/'))blobs.set(u,true);return u};URL.revokeObjectURL=(u)=>{blobs.set(u,false);r.call(URL,u)};`
async function ouvre({ w = 1280, h = 800, ...plus } = {}) {
  etat = { ...neuf(), ...plus }
  p = await chrome.page()
  await p.d('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false })
  await p.d('Page.addScriptToEvaluateOnNewDocument', { source: TEMOIN })
  await media()
  await p.va(url)
}
async function clique(t) {
  const r = await jusqua((t) => {
    const b = [...document.querySelectorAll('button, a')].find((x) => x.textContent.trim().replaceAll("'", '’').startsWith(t) && x.getClientRects().length && !x.closest('[inert]'))
    if (!b) return null
    b.scrollIntoView({ block: 'nearest' })
    const r = b.getBoundingClientRect()
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
  }, `« ${t} »`, 10_000, t)
  for (const type of ['mousePressed', 'mouseReleased']) await p.d('Input.dispatchMouseEvent', { type, x: r.x, y: r.y, button: 'left', clickCount: 1 })
}
async function photo() {
  const { data } = await p.d('Page.captureScreenshot', { format: 'png' })
  const im = lisPng(Buffer.from(data, 'base64'))
  return (x, y) => [...im.d.subarray((y * im.l + x) * 4, (y * im.l + x) * 4 + 3)]
}
/** Le bureau de l'essai est derrière la page. */
const rougi = async () => {
  const px = await photo()
  return [[1200, 700], [900, 740], [60, 740]].some(([x, y]) => { const [r, g, b] = px(x, y); return r - Math.max(g, b) > 12 })
}
/** Se connecte et relève, image par image, comment la pièce laisse place à la session. Des durées lues, pas chronométrées. */
async function entre(plus, mouvement = []) {
  await ouvre(plus)
  await media(mouvement)
  await texte('Se connecter')
  await pause(1500)
  await js(() => {
    window.vu = []
    const tour = () => {
      const room = document.querySelector('.kn.room')
      const session = document.querySelector('.session')
      if (session) vu.push({ perce: room.style.clipPath.startsWith('polygon'), fondu: room.getAnimations()[0]?.effect.getTiming().duration ?? 0, visible: getComputedStyle(session).opacity === '1', partie: room.classList.contains('gone') })
      if (!vu.at(-1)?.partie) requestAnimationFrame(tour)
    }
    requestAnimationFrame(tour)
  })
  await clique('Se connecter')
  await jusqua(() => vu.at(-1)?.partie, 'session', 30_000)
  return js(() => vu)
}
const ouvertes = () => js(() => [...blobs.values()].filter(Boolean).length)

const essais = {
  'moteur arrêté : réglages, navigateur et reprise du prêt restent là': async () => {
    await ouvre({ moteur: false, lend: { ...neuf().lend, state: 'lent', borrower: { name: 'Léa', since: 0, app: 'link', via: 'lan', steam: null } } })
    await texte('Reprendre l’ordinateur')
    for (const t of ['Réglages', 'Ce que ce navigateur sait faire']) assert.ok(await js((t) => document.body.innerText.includes(t), t), t)
    await clique('Réglages')
    await texte('Télécharger le journal')
  },
  'déconnecté : la dernière image du bureau s’en va': async () => {
    await ouvre()
    await texte('Se connecter')
    for (let i = 0; i < 60 && !(await rougi()); i++) await pause(100)
    assert.ok(await rougi(), 'l’image de l’essai ne s’est jamais montrée')
    await clique('Réglages')
    await pause(500)
    await clique('Se déconnecter')
    await jusqua(() => document.querySelector('input[type=password]'), 'mot de passe')
    await pause(900)
    assert.equal(await rougi(), false, 'le bureau se voit encore derrière le mot de passe')
    assert.equal(await ouvertes(), 0, 'l’image reste en mémoire')
  },
  'petit écran : le bloc défile avec la page': async () => {
    await ouvre({ w: 320, h: 568 })
    await texte('Se connecter')
    await pause(1200)
    const [x, y] = [150, 120]
    const avant = (await photo())(x, y)
    await js(() => scrollTo(0, 80))
    await pause(200)
    const px = await photo()
    const ecart = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])))
    assert.equal(await js(() => scrollY), 80)
    assert.ok(ecart(avant, px(x, y - 80)) < 14, `le bloc est resté : ${avant} puis ${px(x, y - 80)}`)
  },
  'le bloc en images : une seule sorte de fichiers, lus après la page': async () => {
    await ouvre()
    await texte('Se connecter')
    await pause(800)
    const [page, lus] = await js(() => [performance.getEntriesByName('first-paint')[0].startTime, performance.getEntriesByType('resource').filter((e) => /\/(g|d|p|sol)-|texture|bloc/.test(e.name) && /webp|png|jpg/.test(e.name)).map((e) => [e.name.split('/').pop(), e.startTime])])
    assert.ok(lus.length > 0, 'aucune image du bloc')
    for (const [nom, debut] of lus) assert.ok(debut >= page, `${nom} avant la page : ${debut} < ${page}`)
    assert.deepEqual(lus.filter(([n]) => /cle|champ|relief|texture/.test(n)), [])
  },
  'ouverture : la vraie vidéo se voit déjà entre les deux moitiés': async () => {
    const vus = await entre({})
    const perces = vus.filter((v) => v.perce)
    assert.ok(perces.length >= 1, 'la pièce ne se perce jamais')
    assert.ok(perces.every((v) => v.visible), 'percée sur une session cachée')
    assert.ok(!vus.some((v) => v.fondu), 'un fondu en plus de l’ouverture')
    assert.equal(await js(() => document.querySelector('.kn.room').style.clipPath), '')
  },
  'sans dernière image, la vidéo vient en fondu': async () => {
    const vus = (await entre({ apercu: false })).filter((v) => v.fondu)
    assert.ok(vus.length >= 1 && vus.every((v) => v.visible && !v.perce), 'pas de fondu sur la session')
    assert.equal(vus[0].fondu, 420)
  },
  'arrêtée pendant le fondu, la session suivante revient comme la première': async () => {
    await ouvre({ apercu: false })
    await texte('Se connecter')
    await pause(1200)
    // Le moteur s'arrête à la première image du fondu.
    await js(() => {
      const tour = () => (document.querySelector('.session.through') ? __stub.cb('stopped', { reason: 'essai' }) : requestAnimationFrame(tour))
      requestAnimationFrame(tour)
    })
    await clique('Se connecter')
    await texte('Se reconnecter')
    await pause(100)
    assert.deepEqual(await js(() => [getComputedStyle(document.querySelector('.kn.room')).opacity, document.querySelector('.kn.room').getAnimations().length, !!document.querySelector('.session.through')]), ['1', 0, false])
    await js(() => {
      window.fondu = 0
      const tour = () => ((window.fondu ||= document.querySelector('.kn.room').getAnimations()[0]?.effect.getTiming().duration ?? 0), requestAnimationFrame(tour))
      requestAnimationFrame(tour)
    })
    await clique('Se reconnecter')
    await jusqua(() => document.querySelector('.kn.room.gone'), 'session', 30_000)
    assert.equal(await js(() => fondu), 420)
  },
  'déconnecté après une session : plus aucune image en mémoire': async () => {
    await entre({})
    assert.ok((await ouvertes()) > 0)
    await js(() => __stub.cb('stopped', { reason: 'essai' }))
    await clique('Revenir à l’accueil')
    await texte('Se connecter')
    await pause(1200)
    await clique('Réglages')
    await pause(500)
    await clique('Se déconnecter')
    await jusqua(() => document.querySelector('input[type=password]'), 'mot de passe')
    await pause(900)
    assert.equal(await ouvertes(), 0)
  },
  'mouvement réduit : l’image vient en 220 ms, sans ouverture': async () => {
    const vus = await entre({}, [{ name: 'prefers-reduced-motion', value: 'reduce' }])
    assert.ok(!vus.some((v) => v.perce), 'le bloc s’ouvre')
    const fondus = vus.filter((v) => v.fondu)
    assert.ok(fondus.length >= 1 && fondus.every((v) => v.visible))
    assert.equal(fondus[0].fondu, 220)
  },
}

let rate = 0
try {
  for (const [nom, f] of Object.entries(essais)) {
    if (seul && !nom.includes(seul)) continue
    try {
      await f()
      console.log(`ok   ${nom}`)
    } catch (e) {
      rate++
      console.log(`RATÉ ${nom}\n     ${e.message.split('\n').slice(0, 12).join('\n     ')}`)
    }
    await p?.ferme()
  }
} finally {
  await chrome.ferme()
  serveur.close()
}
process.exitCode = rate ? 1 : 0
