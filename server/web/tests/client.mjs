// node server/web/tests/client.mjs [mot] : ce que le client web garantit, joué dans Chrome sur la page livrée
// (`npm run build --prefix server/web` d'abord), avec un faux Admin et le moteur factice de scripts/fake-kyber.
import assert from 'node:assert/strict'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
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
const neuf = () => ({ authenticated: true, moteur: true, apercu: true, lend: { enabled: true, available: true, state: 'free', borrower: null, notice: null, requests: [], code: null }, log: [], recus: [], droits: ['session'], occupant: null, partage: false, inactif: 1800, depuis: 0, fini: null })
const ROUTES = {
  'GET /api/session': () => ({ configured: true, authenticated: etat.authenticated, hostname: 'PC du bureau', platform: 'windows', version: '0.90.0' }),
  'GET /api/status': () => ({ activity: { live: null, last: null } }),
  'GET /api/stream/info': () => ({ os: 'Windows 11 Pro', virtual_display: { available: true }, share: { enabled: true }, lend: { enabled: true, available: true }, station: { version: '0.90.0', update: { available: false, version: null, installable: false, requires_setup: false, installing: false } } }),
  'GET /api/web/ticket': () => ({ token: 'a.e30.b' }),
  'GET /api/lend': () => etat.lend,
  'POST /api/lend/take-back': () => etat.lend,
  'POST /api/logout': () => ((etat.authenticated = false), {}),
  'POST /api/stream/prepare': () => ({ virtual_display: true, kyber_port: 1, heartbeat_seconds: 5 }),
  'POST /api/stream/heartbeat': () => ({ active: true }),
  'POST /api/stream/end': () => ({ ok: true }),
  // Ouvert depuis le relais, au nom d'un compte (`/link/?ecran`).
  'GET /api/ecran/session': () => ecran(() => ({ computer: 'PC du bureau', person: 'Camille', device: 'x', rights: etat.droits, occupant: etat.occupant, share_open: etat.partage, left: 28000, idle_after: 1800, idle: etat.depuis })),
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
      if (p.startsWith('/api/ecran/') || p === '/api/stream/prepare') etat.recus.push([p, corps])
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
const c=URL.createObjectURL,r=URL.revokeObjectURL;URL.createObjectURL=(b)=>{const u=c.call(URL,b);if(b.type.startsWith('image/'))blobs.set(u,true);return u};URL.revokeObjectURL=(u)=>{blobs.set(u,false);r.call(URL,u)};
// Une manette d'essai : presse(4, 5) tient ces touches.
window.manette=null;Navigator.prototype.getGamepads=()=>[manette,null,null,null];window.presse=(...b)=>{manette={index:0,id:'Manette d’essai',connected:true,mapping:'standard',timestamp:1,axes:[0,0,0,0],buttons:Array.from({length:17},(_,i)=>({pressed:b.includes(i),touched:false,value:+b.includes(i)}))}}`
async function ouvre({ w = 1280, h = 800, ratio = 1, doigt = false, adresse = url, temoin = TEMOIN, ...plus } = {}) {
  etat = { ...neuf(), ...plus }
  p = await chrome.page()
  await p.d('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: ratio, mobile: doigt })
  if (doigt) await p.d('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 })
  await p.d('Page.addScriptToEvaluateOnNewDocument', { source: temoin })
  await media(doigt ? ['pointer', 'any-pointer'].map((name) => ({ name, value: 'coarse' })).concat({ name: 'hover', value: 'none' }) : [])
  await p.va(adresse)
}
/** Une commande qui glisse encore (un panneau, une question) se clique une fois posée. */
async function clique(t) {
  const r = await jusqua((t) => {
    const b = [...document.querySelectorAll('button, a')].find((x) => x.textContent.trim().replaceAll("'", '’').startsWith(t) && x.getClientRects().length && !x.closest('[inert]'))
    if (!b) return null
    b.scrollIntoView({ block: 'nearest' })
    const r = b.getBoundingClientRect()
    const avant = window.__pose
    window.__pose = { b, x: r.x, y: r.y, t: avant?.b === b && avant.x === r.x && avant.y === r.y ? avant.t : performance.now() }
    return performance.now() - window.__pose.t > 150 ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : null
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
/** En session, l'image à l'écran. */
async function session(plus = {}) {
  await ouvre(plus)
  if (plus.doigt) {
    await texte('Se connecter')
    await touche_('button.primary')
  } else await clique('Se connecter')
  await jusqua(() => document.querySelector('.kn.room.gone'), 'session', 30_000)
  await jusqua(() => window.__stub?.log.some((x) => x.kind === 'start-streaming'), 'moteur')
  await pause(700)
}
/** Combien de fois le moteur a reçu cela. */
const recu = (kind) => js((kind) => __stub.log.filter((x) => x.kind === kind).length, kind)
async function clicA(x, y) {
  await p.d('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
  for (const type of ['mousePressed', 'mouseReleased']) await p.d('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 })
  await pause(250)
}
async function doigt(x, y) {
  await p.d('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
  await pause(60)
  await p.d('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  await pause(200)
}
async function touche_(sel, dx = 0, dy = 0) {
  const r = await jusqua((sel) => { const r = document.querySelector(sel)?.getBoundingClientRect(); return r?.width ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : null }, sel, 10_000, sel)
  await doigt(r.x + dx, r.y + dy)
}
const CODES = { Escape: 27, Tab: 9 }
async function touche(key, code, modifiers = 0) {
  for (const type of ['keyDown', 'keyUp']) await p.d('Input.dispatchKeyEvent', { type, key, code, modifiers, windowsVirtualKeyCode: CODES[key] ?? key.toUpperCase().charCodeAt(0) })
  await pause(80)
}
/** Ctrl + Alt + Maj + cette touche. */
async function accord(key, code) {
  const mods = [['Control', 'ControlLeft', 2], ['Alt', 'AltLeft', 1], ['Shift', 'ShiftLeft', 8]]
  let m = 0
  for (const [k, c, v] of mods) await p.d('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code: c, modifiers: (m |= v) })
  await touche(key, code, m)
  for (const [k, c, v] of mods.reverse()) await p.d('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: c, modifiers: (m &= ~v) })
  await pause(80)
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
  'depuis le relais : un prêt ne s’ouvre ni ne se regarde, et la page le dit': async () => {
    await relais({ occupant: { ...LEA, lent: true, until: Date.now() / 1000 + 3600 } })
    await texte('Prêté à Léa jusqu’à')
    await texte('Annuler')
    assert.equal(await js(() => [...document.querySelectorAll('button')].some((b) => b.textContent.includes('quand même'))), false)
    assert.equal(await js(() => [...document.querySelectorAll('.acts button')].map((b) => b.textContent.trim()).join()), 'Annuler')
    // À l'accueil non plus, aucune commande : la page dit pourquoi, et les rend quand l'ordinateur l'est.
    await clique('Annuler')
    await texte('ne s’ouvre pas d’ici')
    assert.equal(await js(() => document.querySelectorAll('.acts button').length), 0)
    etat.occupant = null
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
      assert.ok(await js(() => document.querySelector('.steps-col .state')?.textContent.includes('PC du bureau')), 'quel ordinateur')
      const liens = await js(() => [...document.querySelectorAll('.acts a')].map((a) => [a.textContent.trim(), a.getAttribute('href')]))
      assert.deepEqual(liens, [...(cle ? [['Utiliser ma clé', '/api/login/ecran/start?lang=fr']] : []), ['Vos ordinateurs', 'https://relais.exemple.org/compte/ordinateurs']], code)
      // Rechargée, la page le dit encore.
      await p.va(`${url}?ecran`)
      await texte(error)
    }
  },
  'depuis le relais : recharger n’est pas un geste, toucher si': async () => {
    await relais({ depuis: 1500 })
    await image()
    await tant(() => recus('/api/ecran/beat').some((c) => c.idle), 'inactivité')
    const dits = () => recus('/api/ecran/beat').flatMap((c) => (c.idle ? [c.idle.ms] : []))
    assert.ok(dits().every((ms) => ms >= 1_500_000), `${dits()}`)
    // Hors de l'image, de même.
    await relais({ depuis: 1500, occupant: LEA })
    await texte('Léa s’en sert')
    await tant(() => dits().length >= 2, 'inactivité')
    assert.ok(dits().every((ms) => ms >= 1_500_000), `${dits()}`)
    await clique('Annuler')
    await tant(() => dits().at(-1) < 60_000, 'un clic', 15_000)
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
  'depuis le relais : connexion coupée, « Réessayer » rouvre sans la clé': async () => {
    await relais()
    await image()
    await jusqua(() => window.__stub?.log.some((x) => x.kind === 'start-streaming'), 'moteur')
    await js(() => __stub.cb('reconnecting', { attempt: 1, maxAttempts: 5 }))
    await texte('La connexion est coupée')
    // La question se pose en glissant, et ne prend rien pendant une demi-seconde.
    await pause(700)
    await clique('Réessayer')
    await tant(() => recus('/api/ecran/prepare').length === 2, 'écran préparé de nouveau')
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
  'définition : celle de l’écran, puis la moitié, gardée après rechargement et reçue par l’ordinateur': async () => {
    const mesure = (b) => [b.width, b.height]
    // Un iPad à l'horizontale : 2360 × 1640 pixels réels.
    const ipad = { w: 1180, h: 820, ratio: 2, doigt: true }
    await session(ipad)
    await tant(() => recus('/api/stream/prepare').length === 1, 'écran demandé')
    assert.deepEqual(mesure(recus('/api/stream/prepare')[0]), [2360, 1640])
    await ouvre(ipad)
    await texte('Se connecter')
    await clique('Réglages')
    await clique('Tous les réglages')
    await clique('Sur mesure')
    await clique('50 % de cet écran')
    await texte('1180 × 820')
    assert.ok(await js(() => document.documentElement.scrollWidth <= innerWidth), 'la page déborde')
    await js(() => document.querySelector('.kn .custom').scrollIntoView({ block: 'center' }))
    const places = await js(() => [...document.querySelectorAll('.kn .custom :is(input, button)')].map((x) => { const r = x.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom] }))
    places.forEach((a, i) => places.slice(i + 1).forEach((b) => assert.ok(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], 'deux commandes se couvrent')))
    if (process.env.KN_VUES) writeFileSync(join(process.env.KN_VUES, 'definition-ipad.png'), Buffer.from((await p.d('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
    await p.va(url)
    await texte('Se connecter')
    await touche_('button.primary')
    await tant(() => recus('/api/stream/prepare').length === 1, 'écran demandé, rechargé')
    assert.deepEqual(mesure(recus('/api/stream/prepare')[0]), [1180, 820])
  },
  'définition changée en session : l’image repart à la nouvelle taille': async () => {
    await session()
    await tant(() => recus('/api/stream/prepare').length === 1, 'écran demandé')
    const avant = recus('/api/stream/prepare')[0]
    await accord('b', 'KeyB')
    await jusqua(() => document.querySelector('.ks-barre'), 'barre')
    await pause(400)
    await clique('Image')
    await pause(500)
    await clique('Tous les réglages')
    const dans = (t) => jusqua((t) => { const b = [...document.querySelectorAll('.sheets :is(button, [role=radio])')].find((x) => x.textContent.trim().startsWith(t)); return b && (b.click(), true) }, t, 8000, t)
    await dans('Tous les réglages')
    await dans('Sur mesure')
    await dans('50 % de cet écran')
    await pause(200)
    assert.equal(recus('/api/stream/prepare').length, 1, 'rien ne repart avant la fermeture')
    await js(() => document.querySelector('.sheets .shut').click())
    await tant(() => recus('/api/stream/prepare').length === 2, 'nouvelle image demandée')
    const apres = recus('/api/stream/prepare')[1]
    const moitie = (n, min) => Math.max(min, Math.round(n / 2)) & ~1
    assert.deepEqual([apres.width, apres.height], [moitie(avant.width, 640), moitie(avant.height, 480)])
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
    const [x, y] = [150, 120]
    const ecart = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])))
    // Le bloc est posé quand il ne change plus d'une photo à l'autre : sur un Mac chargé, ses images viennent tard.
    let avant = (await photo())(x, y)
    for (let calme = 0, i = 0; calme < 4 && i < 40; i++) {
      await pause(300)
      const la = (await photo())(x, y)
      calme = ecart(avant, la) <= 2 ? calme + 1 : 0
      avant = la
    }
    await js(() => scrollTo(0, 80))
    await pause(200)
    const px = await photo()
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
  'dernière image prête pendant le fondu : un seul Passage, et la pièce reste entière': async () => {
    // La dernière image se lit trop lentement : elle n'est rendue qu'une fois le fondu commencé.
    const lente = `;window.tenues=0;{const d=HTMLImageElement.prototype.decode;HTMLImageElement.prototype.decode=async function(){await d.call(this);if(!this.src.startsWith('blob:'))return;tenues++;while(!document.querySelector('.session.through'))await new Promise((r)=>requestAnimationFrame(r))}}`
    await ouvre({ temoin: TEMOIN + lente })
    await texte('Se connecter')
    await jusqua(() => tenues > 0, 'dernière image retenue')
    await js(() => {
      window.releve = { fondu: 0, passages: 0, perce: false }
      const start = AudioBufferSourceNode.prototype.start
      AudioBufferSourceNode.prototype.start = function (...a) { if (Math.round(this.buffer.duration * 1000) === 1040) releve.passages++; return start.apply(this, a) }
      const tour = () => {
        const room = document.querySelector('.kn.room')
        releve.fondu ||= room.getAnimations()[0]?.effect.getTiming().duration ?? 0
        releve.perce ||= room.style.clipPath.startsWith('polygon')
        if (!room.classList.contains('gone')) requestAnimationFrame(tour)
      }
      requestAnimationFrame(tour)
    })
    await clique('Se connecter')
    await jusqua(() => document.querySelector('.kn.room.gone'), 'session', 30_000)
    await pause(700)
    assert.deepEqual(await js(() => releve), { fondu: 420, passages: 1, perce: false })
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
  'au doigt : fermer le tiroir en touchant à côté n’envoie aucun clic': async () => {
    await session({ w: 390, h: 844, doigt: true })
    await touche_('.ks-poignee button', 0, -30)
    await jusqua(() => document.querySelector('.ks-fond'), 'tiroir')
    await pause(500)
    const avant = await recu('input-mousedown')
    await doigt(30, 30)
    await jusqua(() => !document.querySelector('.ks-barre'), 'tiroir fermé')
    await pause(400)
    assert.equal(await recu('input-mousedown'), avant)
    // L'image, elle, reçoit toujours les doigts.
    await doigt(30, 60)
    await pause(400)
    assert.equal(await recu('input-mousedown'), avant + 1)
  },
  'à la souris aussi : le clic à côté d’un panneau reste à la page': async () => {
    await session()
    await accord('s', 'KeyS')
    await jusqua(() => document.querySelector('.ks-pan'), 'statistiques')
    await pause(500)
    const avant = [await recu('input-mousedown'), await recu('input-mouseup')]
    await clicA(200, 700)
    await jusqua(() => !document.querySelector('.ks-pan'), 'fermé')
    assert.deepEqual([await recu('input-mousedown'), await recu('input-mouseup')], avant)
  },
  'barre ouverte par le bord haut : Échap la ferme, l’ordinateur ne le voit pas': async () => {
    await session()
    await p.d('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 640, y: 300 })
    await p.d('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 640, y: 1 })
    await jusqua(() => document.querySelector('.ks-barre'), 'barre')
    await pause(300)
    const avant = await recu('input-key')
    await touche('Escape', 'Escape')
    await jusqua(() => !document.querySelector('.ks-barre:not([inert])'), 'fermée')
    assert.equal(await recu('input-key'), avant)
    await pause(500)
    await touche('Escape', 'Escape')
    assert.equal(await recu('input-key'), avant + 1)
  },
  'barre ouverte au clavier : elle prend le focus, Tab reste à la page': async () => {
    await session()
    await accord('b', 'KeyB')
    await jusqua(() => document.querySelector('.ks-barre'), 'barre')
    await pause(300)
    assert.ok(await js(() => document.querySelector('.ks-barre').contains(document.activeElement) && getComputedStyle(document.activeElement).outlineStyle === 'solid'))
    const avant = await recu('input-key')
    await touche('Tab', 'Tab')
    assert.equal(await recu('input-key'), avant)
    assert.ok(await js(() => !!document.activeElement.closest('.ks')))
  },
  'liste des raccourcis : Ctrl, Alt et Maj remontent chez l’ordinateur, la suite reste à la page': async () => {
    await session()
    await js(() => { window.recues = []; for (const t of ['keydown', 'keyup']) document.addEventListener(t, (e) => recues.push([t, e.code])) })
    for (const [k, c, v] of [['Control', 'ControlLeft', 2], ['Alt', 'AltLeft', 3], ['Shift', 'ShiftLeft', 11]]) await p.d('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code: c, modifiers: v })
    await touche('/', 'Slash', 11)
    await jusqua(() => document.querySelector('.ks-racc'), 'raccourcis')
    await pause(300)
    // Le focus quitte la fenêtre : les touches se lèvent sans elle.
    await js(() => document.activeElement.blur())
    for (const [k, c] of [['Shift', 'ShiftLeft'], ['Alt', 'AltLeft'], ['Control', 'ControlLeft']]) await p.d('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: c })
    await touche('a', 'KeyA')
    const tenues = await js(() => { const t = new Set(); for (const [k, c] of recues) k === 'keydown' ? t.add(c) : t.delete(c); return [...t] })
    assert.deepEqual(tenues, [])
    assert.ok(!(await js(() => recues.some(([, c]) => c === 'KeyA'))))
  },
  'connexion coupée : « Réessayer » a le focus, rien ne part à l’ordinateur': async () => {
    await session()
    await js(() => __stub.cb('reconnecting', { attempt: 1, maxAttempts: 5 }))
    await texte('La connexion est coupée')
    await pause(400)
    assert.equal(await js(() => document.activeElement.textContent.trim()), 'Réessayer')
    const avant = await recu('input-key')
    await touche('a', 'KeyA')
    await js(() => document.activeElement.blur())
    await touche('b', 'KeyB')
    await touche('Tab', 'Tab')
    assert.equal(await recu('input-key'), avant)
    assert.ok(await js(() => !!document.activeElement.closest('.ks-carte')))
    const relances = etat.log.filter((x) => x === 'POST /api/stream/prepare').length
    await clique('Réessayer')
    for (let i = 0; i < 100 && etat.log.filter((x) => x === 'POST /api/stream/prepare').length === relances; i++) await pause(100)
    assert.equal(etat.log.filter((x) => x === 'POST /api/stream/prepare').length, relances + 1)
  },
  'connexion coupée : l’appui déjà parti ne choisit rien': async () => {
    await session()
    const avant = etat.log.filter((x) => x === 'POST /api/stream/prepare').length
    // Dans la même page, sans aller-retour : l'appui tombe à coup sûr dans la première demi-seconde.
    const tot = await js(async () => {
      __stub.cb('reconnecting', { attempt: 1, maxAttempts: 5 })
      const debut = performance.now()
      while (!document.querySelector('.ks-carte .ks-bt.pr')) await new Promise((r) => requestAnimationFrame(r))
      document.querySelector('.ks-carte .ks-bt.pr').click()
      return performance.now() - debut
    })
    await pause(700)
    assert.ok(await js(() => !!document.querySelector('.ks-carte')), `fermée par un appui à ${tot} ms`)
    assert.equal(etat.log.filter((x) => x === 'POST /api/stream/prepare').length, avant)
    await clique('Réessayer')
    for (let i = 0; i < 100 && etat.log.filter((x) => x === 'POST /api/stream/prepare').length === avant; i++) await pause(100)
    assert.equal(etat.log.filter((x) => x === 'POST /api/stream/prepare').length, avant + 1)
  },
  'depuis le relais : « Quitter » pendant qu’une place se demande n’ouvre rien': async () => {
    await relais({ droits: ['share'] })
    await texte('Aucun partage n’est ouvert')
    etat.partage = true
    await jusqua(() => [...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Rejoindre' && !b.disabled), 'Rejoindre', 15_000)
    // La place arrive une seconde après le départ.
    await js(() => { const f = window.fetch; window.fetch = async (u, o) => { const r = await f(u, o); if (String(u?.url ?? u).includes('/api/ecran/join')) await new Promise((ok) => setTimeout(ok, 1500)); return r } })
    await clique('Rejoindre')
    await tant(() => recus('/api/ecran/join').length === 1, 'place demandée')
    await clique('Quitter')
    await texte('Session terminée')
    await pause(2200)
    await texte('Session terminée')
    assert.equal(await js(() => !!document.querySelector('.kn.room.gone')), false)
    await tant(() => etat.log.includes('POST /api/share/leave'), 'place rendue')
  },
  'manette : elle ouvre, parcourt et ferme la barre ; le jeu la voit au repos': async () => {
    await session()
    const jeu = () => js(() => navigator.getGamepads()[0].buttons.map((b, i) => (b.pressed ? i : -1)).filter((i) => i >= 0))
    const tient = (ms, ...b) => js((b) => presse(...b), b).then(() => pause(ms))
    await tient(100, 0)
    assert.deepEqual(await jeu(), [0])
    await tient(100)
    await tient(450, 4, 5, 8, 9)
    await jusqua(() => document.querySelector('.ks-barre'), 'barre')
    assert.deepEqual(await jeu(), [])
    await tient(100)
    const ou = () => js(() => document.activeElement.closest('.ks-barre') ? document.activeElement.textContent.trim() || document.activeElement.ariaLabel : null)
    const premier = await ou()
    assert.ok(premier, 'aucune commande choisie')
    assert.equal(await js(() => getComputedStyle(document.activeElement).outlineStyle), 'solid')
    await tient(80, 15)
    await tient(80)
    assert.notEqual(await ou(), premier)
    assert.deepEqual(await jeu(), [])
    await tient(400, 4, 5, 8, 9)
    await jusqua(() => !document.querySelector('.ks-barre:not([inert])'), 'fermée')
    // Encore tenues : le jeu ne les voit pas.
    assert.deepEqual(await jeu(), [])
    await tient(100)
    await tient(100, 2)
    assert.deepEqual(await jeu(), [2])
  },
  'stylet : il sert de souris': async () => {
    await session()
    const avant = await recu('input-mousedown')
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await p.d('Input.dispatchMouseEvent', { type, x: 600, y: 400, pointerType: 'pen', force: 0.5, ...(type === 'mouseMoved' ? {} : { button: 'left', clickCount: 1 }) })
    assert.equal(await recu('input-mousedown'), avant + 1)
    for (const y of [300, 1]) await p.d('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 640, y, pointerType: 'pen' })
    await jusqua(() => document.querySelector('.ks-barre'), 'barre au survol du stylet')
  },
  'sons : Passage à l’ouverture, Retour à la fin, Accroc pour une panne ; coupés, rien ne part': async () => {
    // Reconnus à leur durée (docs/sons.md) : le navigateur les a vraiment décodés.
    const joues = () => js(() => window.joues)
    const ecoute = () => js(() => { window.joues = []; const start = AudioBufferSourceNode.prototype.start; AudioBufferSourceNode.prototype.start = function (...a) { joues.push({ 1040: 'pass', 920: 'back', 380: 'knock', 660: 'key', 300: 'clap', 520: 'snag' }[Math.round(this.buffer.duration * 1000)] ?? this.buffer.duration); return start.apply(this, a) } })
    const entre_ = async () => {
      await clique('Se connecter')
      await jusqua(() => document.querySelector('.kn.room.gone'), 'session', 30_000)
      await pause(700)
    }
    await ouvre()
    await texte('Se connecter')
    await ecoute()
    await entre_()
    assert.deepEqual(await joues(), ['pass'])
    await accord('d', 'KeyD')
    await texte('Se connecter')
    assert.deepEqual(await joues(), ['pass', 'back'])
    await entre_()
    await js(() => __stub.cb('stopped', { reason: 'essai' }))
    await texte('Session terminée')
    assert.deepEqual(await joues(), ['pass', 'back', 'pass', 'snag'])
    // Coupés dans les réglages, puis gardés d'une visite à l'autre.
    await clique('Revenir à l’accueil')
    await pause(1200)
    await clique('Réglages')
    // Le panneau glisse encore : un clic trop tôt tombe à côté.
    await pause(900)
    await clique('Tous les réglages')
    await jusqua(() => { const b = [...document.querySelectorAll('[role=switch]')].find((x) => x.ariaLabel?.replaceAll("'", '’') === 'Sons de l’interface'); return b && b.ariaChecked === 'true' && (b.click(), true) }, 'réglage allumé d’office')
    await jusqua(() => localStorage.getItem('kybernow.sounds') === 'off', 'choix gardé')
    await p.va(url)
    await texte('Se connecter')
    await ecoute()
    await entre_()
    assert.deepEqual(await joues(), [])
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
      // Une page figée ne répond plus à rien : l'essai tombe, au lieu de tenir la file.
      let fin
      await Promise.race([f(), new Promise((_, non) => (fin = setTimeout(() => non(new Error('page figée')), 120_000)))]).finally(() => clearTimeout(fin))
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
