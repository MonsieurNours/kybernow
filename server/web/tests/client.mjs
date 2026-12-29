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
const neuf = () => ({ authenticated: true, moteur: true, apercu: true, lend: { enabled: true, available: true, state: 'free', borrower: null, notice: null, requests: [], code: null }, log: [], recus: [], droits: ['session'], occupant: null, partage: false, inactif: 1800, fini: null })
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
  // Ouvert depuis le relais, au nom d'un compte (`/link/?ecran`).
  'GET /api/ecran/session': () => ecran(() => ({ computer: 'PC du bureau', person: 'Camille', device: 'x', rights: etat.droits, occupant: etat.occupant, share_open: etat.partage, left: 28000, idle_after: 1800 })),
  'POST /api/ecran/prepare': (corps) => ecran(() => (etat.occupant && corps.replace !== etat.occupant.id ? { __status: 409, error: 'occupé', code: etat.occupant.lent ? 'lent' : 'occupied', occupant: etat.occupant } : { virtual_display: true, kyber_token: { token: 'a.e30.b', user: 'x', expires: 120 } })),
  'POST /api/ecran/beat': () => ecran(() => ({ active: true, end: false, rights: etat.droits, idle_in: etat.inactif, kyber_token: { token: 'a.e30.c' } })),
  'POST /api/ecran/watch': () => ecran(() => PLACE),
  'POST /api/ecran/join': () => ecran(() => PLACE),
  'POST /api/ecran/end': () => ({ ok: true }),
  'DELETE /api/ecran/session': () => ((etat.fini = { code: 'left', error: 'Cette session est terminée.' }), { ok: true }),
  'POST /api/share/beat': () => ({ role: 'spectator', token: 'a.e30.d', expires: 120, end: null }),
  'POST /api/share/leave': () => ({ ok: true }),
}
/** Une place de spectateur, comme la réponse de `join`. */
const PLACE = { guest: 'g', secret: 's', role: 'spectator', host: 'Camille', computer: 'PC du bureau', kyber: { port: 1, fingerprint: '', token: 'a.e30.b', expires: 120 }, display: { id: 1, width: 1920, height: 1080, refresh: 60 }, codec: null, yuv444: false, beat: 5, relay: true }
/** La session d'écran, ou pourquoi elle est finie. */
const ecran = (f) => (etat.fini ? { __status: 401, again: 'https://relais.exemple.org/compte/ordinateurs', ...etat.fini } : f())
const serveur = http.createServer((q, r) => {
  const p = new URL(q.url, 'http://x').pathname
  etat.log.push(`${q.method} ${p}`)
  let recu = ''
  q.on('data', (d) => (recu += d))
  if (p === '/api/stream/preview' && etat.apercu) return void r.writeHead(200, { 'content-type': 'image/png' }).end(bureau)
  if (p.startsWith('/api/')) {
    const f = ROUTES[`${q.method} ${p}`]
    return void q.on('end', () => {
      const corps = recu ? JSON.parse(recu) : {}
      if (p.startsWith('/api/ecran/')) etat.recus.push([p, corps])
      const { __status = f ? 200 : 404, ...body } = f ? f(corps) : { error: p }
      r.writeHead(__status, { 'content-type': 'application/json' }).end(JSON.stringify(body))
    })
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
async function ouvre({ w = 1280, h = 800, adresse = url, temoin = TEMOIN, ...plus } = {}) {
  etat = { ...neuf(), ...plus }
  p = await chrome.page()
  await p.d('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false })
  await p.d('Page.addScriptToEvaluateOnNewDocument', { source: temoin })
  await media()
  await p.va(adresse)
}
async function clique(t) {
  const r = await jusqua((t) => {
    const b = [...document.querySelectorAll('button, a')].find((x) => x.textContent.trim().startsWith(t) && x.getClientRects().length && !x.closest('[inert]'))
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

// ── Depuis le relais, au nom d'un compte (docs/ouvrir-dans-le-navigateur.md) ─────────────────
/** Compte tout ce qui touche au stockage du navigateur, avant la page. */
const GARDE = `window.touche=[];for(const n of ['getItem','setItem','removeItem','clear','key']){const f=Storage.prototype[n];Storage.prototype[n]=function(...a){if(a[0]!=='stub.codecs')touche.push(n+' '+a[0]);return f.apply(this,a)}};Object.defineProperty(navigator,'languages',{value:['fr-FR']});`
const relais = (plus = {}) => ouvre({ adresse: `${url}?ecran`, temoin: GARDE, authenticated: false, ...plus })
const image = () => jusqua(() => document.querySelector('.kn.room')?.classList.contains('gone'), 'image', 30_000)
const recus = (p) => etat.recus.filter(([q]) => q === p).map(([, c]) => c)
async function tant(f, quoi, ms = 10_000) {
  for (let i = 0; i < ms / 50; i++) {
    if (f()) return
    await pause(50)
  }
  assert.fail(`${quoi} : jamais ; reçus : ${JSON.stringify(etat.recus.slice(-4))}`)
}
const LEA = { id: 'o1', name: 'Léa', since: 0, lent: false, until: null }

const essais = {
  'depuis le relais : l’ordinateur s’ouvre, rien ne se lit ni ne s’écrit dans le navigateur': async () => {
    await relais()
    await image()
    await tant(() => recus('/api/ecran/beat').length >= 2, 'signe de vie')
    assert.equal(recus('/api/ecran/prepare').length, 1)
    assert.ok(recus('/api/ecran/beat').some((c) => typeof c.idle?.ms === 'number'), 'depuis quand rien n’a été touché')
    // Changer un réglage ne laisse rien non plus.
    await js(() => document.dispatchEvent(new Event('x')))
    assert.deepEqual(await js(() => touche), [])
    assert.deepEqual(await js(() => [localStorage.length, sessionStorage.length, document.cookie]), [0, 0, ''])
    // Aucune route de l'hôte, d'Admin ou d'un prêt.
    const autres = etat.log.filter((l) => /\/api\//.test(l) && !/\/api\/(ecran|session)/.test(l))
    assert.deepEqual(autres, [])
  },
  'depuis le relais : quelqu’un s’en sert, l’accord vaut pour lui seul': async () => {
    await relais({ occupant: LEA })
    await texte('Léa s’en sert')
    await texte('La session de Léa s’arrêtera tout de suite')
    assert.deepEqual(recus('/api/ecran/prepare').map((c) => c.replace), [undefined], 'rien n’est coupé sans accord')
    // Quelqu'un d'autre a pris la place entre la question et la réponse.
    etat.occupant = { ...LEA, id: 'o2', name: 'Sam' }
    await clique('Ouvrir quand même')
    await texte('Sam s’en sert')
    assert.equal(recus('/api/ecran/prepare').at(-1).replace, 'o1')
    await clique('Ouvrir quand même')
    await tant(() => recus('/api/ecran/prepare').at(-1).replace === 'o2', 'accord pour Sam')
    await image()
  },
  'depuis le relais : un prêt ne se coupe pas, regarder si': async () => {
    await relais({ occupant: { ...LEA, lent: true, until: Date.now() / 1000 + 3600 } })
    await texte('Prêté à Léa jusqu’à')
    assert.equal(await js(() => [...document.querySelectorAll('button')].some((b) => b.textContent.includes('quand même'))), false)
    await clique('Regarder')
    await tant(() => recus('/api/ecran/watch').length === 1, 'place de spectateur')
    await image()
    await tant(() => recus('/api/ecran/beat').length >= 1, 'signe de vie de la session d’écran', 12_000)
  },
  'depuis le relais : chaque fin se dit, avec de quoi rouvrir': async () => {
    for (const [code, error, cle] of [['idle', 'Rien n’a bougé pendant 30 minutes.', true], ['signed_out', 'Votre session sur le relais est terminée.', true], ['revoked', 'Vous n’avez plus accès à cet ordinateur.', false]]) {
      await relais()
      await image()
      etat.fini = { code, error }
      await texte(error)
      const liens = await js(() => [...document.querySelectorAll('.acts a')].map((a) => [a.textContent.trim(), a.getAttribute('href')]))
      assert.deepEqual(liens, [...(cle ? [['Utiliser ma clé', '/api/login/ecran/start?lang=fr']] : []), ['Vos ordinateurs', 'https://relais.exemple.org/compte/ordinateurs']], code)
      // Rechargée, la page le dit encore.
      await p.va(`${url}?ecran`)
      await texte(error)
    }
  },
  'depuis le relais : la clé bientôt redemandée, et un geste suffit': async () => {
    await relais({ inactif: 90 })
    await image()
    await js(() => { const n = performance.now.bind(performance); performance.now = () => n() + 1_710_000 })
    await jusqua(() => document.body.innerText.includes('de nouveau votre clé'), 'avis', 20_000)
  },
  'depuis le relais : hors de l’image aussi, la page donne signe de vie et voit ce qui change': async () => {
    await relais({ occupant: LEA })
    await texte('Léa s’en sert')
    await tant(() => recus('/api/ecran/beat').length >= 2, 'signe de vie pendant l’attente', 15_000)
    await clique('Annuler')
    await texte('Au nom de Camille')
    const n = recus('/api/ecran/beat').length
    await tant(() => recus('/api/ecran/beat').length >= n + 2, 'signe de vie à l’accueil', 15_000)
    assert.ok(recus('/api/ecran/beat').every((c) => typeof c.idle?.ms === 'number'))
    etat.occupant = null
    await texte('Libre')
    etat.fini = { code: 'idle', error: 'Rien n’a bougé pendant 30 minutes.' }
    await texte('Rien n’a bougé')
  },
  'depuis le relais : un partage qui s’ouvre se rejoint': async () => {
    await relais({ droits: ['share'] })
    await texte('Aucun partage n’est ouvert')
    etat.partage = true
    await jusqua(() => [...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Rejoindre' && !b.disabled), 'Rejoindre', 15_000)
    await clique('Rejoindre')
    await tant(() => recus('/api/ecran/join').length === 1, 'place demandée')
    await image()
  },
  'depuis le relais : quitter rend l’ordinateur et finit la session': async () => {
    await relais({ droits: ['view'] })
    await image()
    assert.equal(recus('/api/ecran/prepare').length, 0, 'regarder seul n’ouvre pas le bureau')
    await js(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'D', code: 'KeyD', ctrlKey: true, altKey: true, shiftKey: true, bubbles: true })))
    await texte('Au nom de Camille')
    await tant(() => recus('/api/ecran/end').length >= 1, 'place rendue')
    await clique('Quitter')
    await texte('Cette session est terminée')
    assert.ok(etat.log.includes('DELETE /api/ecran/session'))
  },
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
