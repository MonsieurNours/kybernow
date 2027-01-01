// node server/web/tests/comportement.mjs [mot] : ce que les pages d'Admin garantissent, joué dans Chrome avec de vrais
// clics, sur les fausses réponses de la vitrine. Demande `npm ci --prefix server/web`.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'
import { LEGACY } from '../src/admin/routes.ts'

const depot = resolve(import.meta.dirname, '../../..')
const seul = process.argv[2]
const donnees = readFileSync(join(depot, 'tests/maquettes/vitrine/donnees.json')).toString('base64')
const serveur = await vite('server/web')
const chrome = await ouvreChrome()
const p = await chrome.page()
await p.d('Fetch.enable', { patterns: [{ urlPattern: '*/_vitrine/*' }] })
p.sur('Fetch.requestPaused', (e) => p.d('Fetch.fulfillRequest', { requestId: e.requestId, responseCode: 200, responseHeaders: [{ name: 'content-type', value: 'application/json' }], body: donnees }))

const pause = (ms) => new Promise((r) => setTimeout(r, ms))
const js = (f, ...a) => p.js(`(${f})(...${JSON.stringify(a)})`)
async function jusqua(f, quoi, ms = 6000, ...a) {
  for (let i = 0; i < ms / 50; i++) {
    const v = await js(f, ...a)
    if (v) return v
    await pause(50)
  }
  assert.fail(`${quoi} : jamais ; page : ${(await js(() => document.body.innerText)).slice(0, 300)}`)
}
const taille = (width, height = 800) => p.d('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
async function ouvre(ecran, langue = 'fr') {
  await p.va('about:blank')
  await p.va(`${serveur.url}?vitrine=${ecran}&langue=${langue}&theme=sombre`)
  await jusqua(() => document.documentElement.dataset.vitrine === 'prete', `écran ${ecran}`)
  await js(() => document.fonts.ready.then(() => 1))
}
const va = (path) => js((path) => { location.hash = `/${path}` }, path)
/** Un vrai clic au milieu du bouton qui porte ce texte, dans `scope`. */
async function clique(texte, scope = 'body') {
  const r = await jusqua((texte, scope) => {
    const b = [...document.querySelectorAll(`${scope} :is(button, a)`)].find((x) => x.textContent.trim().startsWith(texte) && !x.disabled && x.getClientRects().length)
    if (!b) return null
    b.scrollIntoView({ block: 'center' })
    const r = b.getBoundingClientRect()
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
  }, `bouton « ${texte} »`, 6000, texte, scope)
  await souris(r.x, r.y)
}
async function souris(x, y) {
  for (const type of ['mousePressed', 'mouseReleased']) await p.d('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 })
  await pause(40)
}
const envoye = () => js(() => vitrine.sent.map((x) => JSON.stringify(x)))
/** Les demandes telles que la Station les donne, la plus récente d'abord. */
const demandes = (...l) => js((l) => { const s = vitrine.table['/api/status']; s.pair_requests = l.map(([id, code, name, reste]) => ({ id, code, name, kind: 'tablet', os: 'iPadOS 26', app: null, address: '192.168.1.42', expires_at: Date.now() / 1000 + reste })) }, l)
const cartes = () => js(() => [...document.querySelectorAll('.a-dem h2, .w-dems h2')].map((h) => h.textContent))
const nombre = (n) => jusqua((n) => document.querySelectorAll('.a-dem, .w-dems section').length === n, `${n} cartes`, 8000, n)
const h1 = () => js(() => document.querySelector('main h1')?.textContent ?? '')
const accepte = { username: 'x', restarted: false, restart_pending: false, pending_access: [], pair_requests: [], devices: [] }
/** Ce qui sort de la fenêtre, ou se couvre, parmi ces éléments. */
const heurts = (...sel) => js((sel) => {
  const l = sel.flatMap((s) => [...document.querySelectorAll(s)].filter((e) => e.getClientRects().length).map((e) => ({ s, r: e.getBoundingClientRect() })))
  const out = l.filter(({ r }) => r.right > innerWidth + 0.5 || r.left < -0.5).map(({ s }) => `${s} sort`)
  l.forEach((a, i) => l.slice(i + 1).forEach((b) => { if (Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left) > 1 && Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top) > 1) out.push(`${a.s} couvre ${b.s}`) }))
  return out
}, sel)

const essais = {
  'ami : les quatre groupes à lui lire, sur sa fiche et avec son lien': async () => {
    for (const path of ['acces/pret/sam', 'acces/pret/sam/lien']) {
      await ouvre('admin2.ami.fiche')
      await js(() => document.getElementById('sans-groupes').remove())
      await va(path)
      const lu = await jusqua(() => { const e = [...document.querySelectorAll('.prints')].find((x) => x.getClientRects().length); return e?.innerText }, `groupes, ${path}`)
      assert.match(lu, /924F 0C7A 1EB3 58D0/)
      assert.match(lu, /Sam/)
      assert.ok(await js(() => document.documentElement.scrollWidth <= innerWidth), 'la page déborde')
    }
  },
  'clés : le mot de passe d’abord, puis la clé attend ici, avec la personne et le même code': async () => {
    await ouvre('cles.motdepasse')
    const saisit = (v) => js((v) => { const i = document.querySelector('.w-cote input[type=password]'); i.value = v; i.dispatchEvent(new Event('input', { bubbles: true })) }, v)
    await js(() => { vitrine.table['/api/relay/keys'] = { __status: 403, error: 'Mot de passe d’Admin incorrect.', code: 'wrong_password' } })
    await saisit('faux')
    await clique('Continuer', '.w-cote')
    await jusqua(() => document.querySelector('.w-cote .kn-error')?.textContent.includes('incorrect'), 'refus sous le champ')
    assert.equal(await js(() => document.querySelector('.w-cote input').value + document.querySelectorAll('.qr').length), '0', 'ni mot de passe gardé, ni QR code')
    await js(() => { vitrine.table['/api/relay/keys'] = { url: 'https://pc.exemple.org/api/login/key/add#code=x', expires: Date.now() / 1000 + 600 } })
    await saisit('cheval agrafe')
    await clique('Continuer', '.w-cote')
    await jusqua(() => document.querySelector('.w-cote .qr'), 'QR code')
    assert.deepEqual(await envoye(), ['["POST","/api/relay/keys",{"password":"faux"}]', '["POST","/api/relay/keys",{"password":"cheval agrafe"}]'])
    // Le téléphone l'a ajoutée : le QR code s'en va, la clé attend.
    await js(() => {
      const r = vitrine.table['/api/relay']
      vitrine.table['/api/relay'] = { ...r, screen: { keys: [{ id: 'k9', name: 'iPhone', added: Date.now() / 1000, usage: 'admin', confirmed: false, person: 'Léa', code: '482 916' }] } }
      vitrine.table['/api/relay/keys/k9/confirm'] = { ...r, remote_keys: [...r.remote_keys, { id: 'k9', name: 'iPhone', added: Date.now() / 1000, used: null, current: true }], screen: { keys: [] } }
    })
    await jusqua(() => !document.querySelector('.w-cote') && document.body.innerText.includes('482 916'), 'clé à confirmer')
    const texte = await js(() => document.querySelector('.w-col').innerText)
    for (const mot of ['À confirmer', 'Pour Léa', 'le même code']) assert.ok(texte.includes(mot), `${mot} : ${texte}`)
    assert.ok(!texte.includes('est ajoutée'), 'pas annoncée avant d’être confirmée')
    await pause(900)
    await clique('Confirmer', '.w-col')
    await jusqua(() => document.querySelector('.w-info')?.textContent.includes('iPhone'), 'annoncée')
    assert.equal((await envoye()).at(-1), '["POST","/api/relay/keys/k9/confirm",null]')
  },
  'clés : chacune garde sa place, et celle qui monte à la place d’une autre ne prend pas le clic': async () => {
    await ouvre('cles.confirmer')
    const cles = (...l) => js((l) => { const r = vitrine.table['/api/relay']; vitrine.table['/api/relay'] = { ...r, screen: { ...r.screen, keys: l.map(([id, name, code, il_y_a]) => ({ id, name, code, person: 'Léa', added: Date.now() / 1000 - il_y_a, usage: 'admin', confirmed: false })) } } }, l)
    const lignes = () => js(() => [...document.querySelectorAll('.w-att b')].map((b) => b.textContent))
    const nombre = (n) => jusqua((n) => document.querySelectorAll('.w-att').length === n, `${n} clés`, 8000, n)
    // Une nouvelle, donnée en tête par la Station, vient après les deux autres.
    await cles(['k5', 'Mac', '111 111', 1], ['k4', 'Android', '007 310', 60], ['k3', 'iPhone', '482 916', 60])
    await nombre(3)
    assert.deepEqual(await lignes(), ['iPhone · Code 482 916', 'Android · Code 007 310', 'Mac · Code 111 111'])
    // La première s'en va ; la suivante est cliquée à l'image même où elle prend sa place.
    await js(() => { window.vu = new Promise((ok) => new MutationObserver(() => { if (document.querySelectorAll('.w-att').length === 2) { document.querySelectorAll('.w-att')[0].querySelectorAll('button').forEach((b) => b.click()); ok(1) } }).observe(document.querySelector('.w-col'), { childList: true, subtree: true })) })
    await cles(['k5', 'Mac', '111 111', 1], ['k4', 'Android', '007 310', 60])
    await js(() => window.vu)
    assert.deepEqual(await envoye(), [])
    await js(() => { vitrine.table['/api/relay/keys/k4/confirm'] = vitrine.table['/api/relay'] })
    await pause(900)
    await clique('Confirmer', '.w-att')
    assert.deepEqual(await envoye(), ['["POST","/api/relay/keys/k4/confirm",null]'])
  },
  'clés : reprendre ne vaut que pour les certificats montrés': async () => {
    await ouvre('cles.suspendue')
    const [un, deux] = ['04a1b2c3d4e5f60718293a4b5c6d7e8f9012', '03ffee0011223344556677889900aabbccdd']
    const vus = () => js(() => [...document.querySelectorAll('.w-alerte .w-num')].map((x) => x.textContent))
    assert.deepEqual(await vus(), [un, deux])
    await clique('Reprendre', '.w-alerte')
    // Un autre arrive pendant la saisie : il ne se glisse pas dans la réponse.
    await js(() => {
      const r = vitrine.table['/api/relay']
      vitrine.table['/api/relay'] = { ...r, screen: { ...r.screen, certificates: [...r.screen.certificates, '05aa'] } }
      vitrine.table['/api/relay/screen/resume'] = { __status: 409, error: 'Un autre certificat a été trouvé entre-temps.', code: 'changed' }
      const i = document.querySelector('.w-cote input[type=password]'); i.value = 'cheval agrafe'; i.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await pause(3500)
    assert.deepEqual(await vus(), [un, deux])
    await clique('Reprendre', '.w-cote')
    await jusqua(() => !document.querySelector('.w-cote'), 'la question se referme')
    assert.deepEqual(await envoye(), [JSON.stringify(['POST', '/api/relay/screen/resume', { password: 'cheval agrafe', certificates: [un, deux] }])])
    assert.deepEqual(await vus(), [un, deux, '05aa'], 'et montre maintenant l’autre')
  },
  'clés : une clé est celle d’une personne ; pour l’écran, elle attend le certificat sans redemander': async () => {
    await ouvre('cles.ecran.ajout')
    await jusqua(() => document.querySelector('#pour-qui'), 'liste des personnes')
    const saisit = (v) => js((v) => { const i = document.querySelector('.w-cote input[type=password]'); i.value = v; i.dispatchEvent(new Event('input', { bubbles: true })) }, v)
    const choix = () => js(() => [...document.querySelectorAll('#pour-qui option')].map((o) => o.value))
    assert.deepEqual(await choix(), ['c1', 'c2', ''])
    // Pour l'écran, toujours quelqu'un.
    await js(() => { const l = document.querySelector('#pour-qui'); l.value = ''; l.dispatchEvent(new Event('change', { bubbles: true })) })
    await js(() => [...document.querySelectorAll('.w-cote [role=radio], .w-cote label, .w-cote button')].find((x) => x.textContent.trim() === 'L’écran').click())
    await jusqua(() => document.querySelectorAll('#pour-qui option').length === 2 && document.querySelector('#pour-qui').value === 'c1', 'une personne choisie')
    await js(() => { vitrine.table['/api/relay/keys'] = { __status: 409, error: 'Pas encore possible.', code: 'not_ready' }; vitrine.table['/api/relay'] = { ...vitrine.table['/api/relay'], remote_tls: { state: 'pending' } } })
    await pause(3500)
    await saisit('cheval agrafe')
    await clique('Continuer', '.w-cote')
    await jusqua(() => document.querySelector('.w-cote .w-info')?.textContent.includes('demande son certificat'), 'attente du certificat')
    assert.ok(await js(() => document.querySelector('.w-cote [type=submit]').disabled))
    await js(() => { vitrine.table['/api/relay'] = { ...vitrine.table['/api/relay'], remote_tls: { state: 'ready' } }; vitrine.table['/api/relay/keys'] = { url: 'https://pc.exemple.org/api/login/key/add#code=x', expires: Date.now() / 1000 + 600 } })
    await jusqua(() => !document.querySelector('.w-cote [type=submit]').disabled, 'prêt')
    await clique('Continuer', '.w-cote')
    await jusqua(() => document.querySelector('.w-cote .qr'), 'QR code')
    assert.equal((await envoye()).at(-1), '["POST","/api/relay/keys",{"password":"cheval agrafe","account":"c1","usage":"screen"}]')
  },
  'clés : donner une clé à une personne, bloquer un navigateur ou tout son compte': async () => {
    await ouvre('cles.ecran')
    await js(() => { const r = vitrine.table['/api/relay']; for (const p of ['/api/relay/keys/k2/account', '/api/relay/screen/block']) vitrine.table[p] = r })
    await clique('Donner à une personne', '.w-col')
    await jusqua(() => document.querySelector('#pour-qui'), 'liste des personnes')
    await js(() => { const l = document.querySelector('#pour-qui'); l.value = 'c2'; l.dispatchEvent(new Event('change', { bubbles: true })); const i = document.querySelector('.w-cote input[type=password]'); i.value = 'cheval agrafe'; i.dispatchEvent(new Event('input', { bubbles: true })) })
    await pause(100)
    await clique('Donner à une personne', '.w-cote')
    await jusqua(() => !document.querySelector('.w-cote'), 'la question se referme')
    assert.equal((await envoye()).at(-1), '["PUT","/api/relay/keys/k2/account",{"password":"cheval agrafe","account":"c2"}]')
    const bloque = async (n, mot) => {
      await js((n) => [...document.querySelectorAll('.w-liste button')].filter((b) => b.textContent.startsWith('Bloquer'))[n].click(), n)
      await pause(400)
      await clique(mot, '.w-dl')
      await pause(400)
      return (await envoye()).at(-1)
    }
    const compte = await js(() => vitrine.table['/api/relay'].screen.browsers.map((b) => b.account))
    assert.equal(await bloque(0, 'Ce navigateur'), JSON.stringify(['POST', '/api/relay/screen/block', { account: compte[0], browser: 'n1', blocked: true, whole: false }]))
    assert.equal(await bloque(1, 'Bloquer le compte'), JSON.stringify(['POST', '/api/relay/screen/block', { account: compte[1], browser: 'n2', blocked: true, whole: true }]))
  },
  'demandes : une carte chacune, la première garde sa place, « Accepter » vise celle-là': async () => {
    await ouvre('admin.accueil')
    await demandes(['un', '111111', 'iPad du salon', 280])
    await jusqua(() => document.querySelector('.a-dem h2')?.textContent.includes('iPad du salon'), 'première demande')
    // Une autre arrive : la Station la donne en tête.
    await demandes(['deux', '222222', 'iPad inconnu', 299], ['un', '111111', 'iPad du salon', 270])
    await nombre(2)
    assert.deepEqual(await cartes(), ['iPad du salon demande l’accès', 'iPad inconnu demande l’accès'])
    const texte = await js(() => document.querySelector('.a-zone').innerText.replace(/\s/g, ' '))
    for (const mot of ['2 appareils demandent l’accès', 'iPadOS 26', '192.168.1.42', 'encore 4 min']) assert.ok(texte.includes(mot), `${mot} : ${texte}`)
    assert.deepEqual(await heurts('.a-etat', '.a-zone', '.a-trois', '.a-jour'), [])
    await js((r) => { vitrine.table['/api/pair/accept/un'] = r }, accepte)
    // Une demande qui vient d'arriver n'écoute pas tout de suite.
    await pause(900)
    await clique('Accepter cet appareil', '.a-dem')
    assert.deepEqual(await envoye(), ['["POST","/api/pair/accept/un",null]'])
  },
  'demandes : celle qui monte à la place d’une autre ne prend pas le clic en route': async () => {
    await ouvre('admin.accueil')
    await demandes(['deux', '222222', 'iPad inconnu', 299], ['un', '111111', 'iPad du salon', 270])
    await nombre(2)
    // La première s'en va ; la seconde est cliquée à l'image même où elle prend sa place.
    await js(() => { window.vu = new Promise((ok) => new MutationObserver(() => { if (document.querySelectorAll('.a-dem').length === 1) { document.querySelector('.a-dem .primary').click(); ok(1) } }).observe(document.querySelector('.a-zone'), { childList: true, subtree: true })) })
    await demandes(['deux', '222222', 'iPad inconnu', 299])
    await js(() => window.vu)
    assert.deepEqual(await envoye(), [])
    await pause(900)
    await clique('Accepter cet appareil', '.a-dem')
    assert.deepEqual(await envoye(), ['["POST","/api/pair/accept/deux",null]'])
  },
  'ajouter : pas d’étape suivante sans code comparé, et c’est l’appareil comparé qui entre': async () => {
    await ouvre('admin2.ajouter.code')
    await va('acces/ajouter/role')
    await jusqua(() => location.hash === '#/acces/ajouter/code', 'retour au code')
    await demandes(['un', '111111', 'iPad du salon', 280])
    await jusqua(() => document.querySelector('.w-dems h2')?.textContent.includes('iPad du salon'), 'première demande')
    await demandes(['deux', '222222', 'iPad inconnu', 299], ['un', '111111', 'iPad du salon', 270])
    await nombre(2)
    await pause(800)
    await clique('Les codes sont identiques', '.w-dems section')
    await jusqua(() => document.querySelector('.w-cartes'), 'étape des droits')
    assert.match(await h1(), /iPad du salon/)
    await js((r) => { vitrine.table['/api/pair/accept/un'] = r }, accepte)
    await clique('Ajouter l’appareil', 'form')
    await jusqua(() => vitrine.sent.length, 'envoi')
    assert.deepEqual(await envoye(), ['["POST","/api/pair/accept/un",{"trust":false}]'])
    // Revenir en avant ne redonne pas l'étape.
    await jusqua(() => location.hash === '#/acces', 'accès')
    await va('acces/ajouter/role')
    await jusqua(() => location.hash === '#/acces/ajouter/code', 'retour au code')
  },
  'adresses d’avant : chacune ouvre sa page, onglets compris': async () => {
const TITRES = { '': 'Tout va bien', partage: 'Montrer un écran', acces: 'Accès', 'acces/compte': 'Compte KyberNow', 'acces/pret': 'Prêt', 'acces/utilisateurs': 'Utilisateurs', reseau: 'Réseau', depannage: 'Dépannage', 'depannage/image': 'Image et son', 'depannage/videos': 'Enregistrements', 'depannage/ordinateur': 'Station et mises à jour', 'depannage/journal': 'Journal', 'depannage/avance': 'Réglages avancés' }
    await ouvre('admin.accueil.session')
    for (const [adresse, to] of Object.entries(LEGACY)) {
      const [path, endroit] = typeof to === 'string' ? [to] : to
      assert.ok(path in TITRES, `${adresse} : page inconnue, ${path}`)
      await va('acces/ajouter/invite')
      const titre = (t) => { const l = [...document.querySelectorAll('main h1')]; return l.length === 1 && l[0].textContent.includes(t) && !document.getAnimations().some((a) => a.effect.getTiming().iterations === 1 && a.playState === 'running') }
      await jusqua(titre, 'page de départ', 6000, 'Inviter')
      await va(adresse)
      await jusqua(titre, `#/${adresse}`, 6000, TITRES[path])
      // Le micro n'a sa place que si la Station en a un.
      if (endroit && endroit !== 'micro') await jusqua((id) => { const y = document.getElementById(id)?.getBoundingClientRect().top; return y !== undefined && y > -20 && y < innerHeight }, `#/${adresse}, endroit`, 3000, endroit)
    }
  },
  'langue et comptes KyberNow acceptés se règlent une fois connecté': async () => {
    await ouvre('admin.accueil.session')
    await va('securite')
    await jusqua(() => document.querySelector('main [role=switch][aria-label*=ompte]'), 'comptes acceptés')
    await js(() => { vitrine.table['/api/account'] = { ...vitrine.table['/api/account'], accept: false }; document.querySelector('main [role=switch][aria-label*=ompte]').click() })
    await jusqua(() => vitrine.sent.length, 'envoi')
    assert.deepEqual(await envoye(), ['["PUT","/api/account",{"accept":false}]'])
    await va('depannage/ordinateur')
    await clique('English', 'main')
    await jusqua(() => document.querySelector('.w-barre nav').innerText.includes('Security'), 'anglais')
  },
  'couper un client inconnu demande d’abord': async () => {
    await ouvre('admin.accueil.libre')
    await js(() => { vitrine.table['/api/display'] = { session: { origin: 'client' } }; vitrine.table['/api/audio'] = { session: null }; vitrine.table['/api/session/end'] = { ok: true, method: 'restart' } })
    await va('acces')
    await jusqua(() => document.querySelector('.a-tit'), 'accès')
    await va('')
    await clique('Couper la connexion', '.a-ecran')
    await pause(400)
    assert.deepEqual(await envoye(), [])
    await clique('Couper la connexion', '.a-ecran [role=group]')
    assert.deepEqual(await envoye(), ['["POST","/api/session/end",null]'])
  },
  'réglages avancés : ce qu’on a tapé survit à un changement de page, pas à la déconnexion': async () => {
    await ouvre('admin2.avance.normal')
    await clique('Modifier', 'main .w-liste')
    await jusqua(() => document.querySelector('.w-change input'), 'champ')
    await js(() => { const i = document.querySelector('.w-change input'); i.value = '77'; i.dispatchEvent(new Event('input', { bubbles: true })) })
    await va('depannage')
    await jusqua(() => !document.querySelector('.w-change'), 'Dépannage')
    await va('depannage/avance')
    assert.equal(await jusqua(() => document.querySelector('.w-change input')?.value, 'champ retrouvé'), '77')
    await js(() => { const s = vitrine.table['/api/session']; vitrine.table['/api/logout'] = { ok: true }; vitrine.table['/api/session'] = { ...s, authenticated: false } })
    await clique('Se déconnecter')
    await jusqua(() => document.querySelector('.w-porte'), 'entrée')
    await js(() => { vitrine.table['/api/session'].authenticated = true; vitrine.table['/api/login'] = { ok: true }; const i = document.querySelector('.w-porte input'); i.value = 'x'; i.dispatchEvent(new Event('input', { bubbles: true })) })
    await clique('Ouvrir Admin', 'form')
    await jusqua(() => document.querySelector('#micro, .w-liste.reg'), 'réglages avancés')
    assert.equal(await js(() => !!document.querySelector('.w-change')), false)
  },
  'réglages avancés : refusé, le champ garde la saisie et la liste revient à la vraie valeur': async () => {
    await ouvre('admin2.avance.normal')
    await js(() => { vitrine.table['/api/config'] = { ...vitrine.table['/api/config'], __status: 400, error: 'refusé' } })
    await clique('Modifier', 'main .w-liste')
    await jusqua(() => document.querySelector('.w-change input'), 'champ')
    await js(() => { const i = document.querySelector('.w-change input'); i.value = '77'; i.dispatchEvent(new Event('input', { bubbles: true })) })
    await clique('Enregistrer', '.w-change')
    await pause(300)
    assert.equal(await js(() => document.querySelector('.w-change input')?.value), '77')
    const [avant, choisie, apres] = await js(async () => {
      const s = document.querySelector('main select'), avant = s.value
      s.value = [...s.options].find((o) => o.value !== avant).value
      const choisie = s.value
      s.dispatchEvent(new Event('change', { bubbles: true }))
      await new Promise((r) => setTimeout(r, 300))
      return [avant, choisie, s.value]
    })
    assert.notEqual(choisie, avant)
    assert.equal(apres, avant)
  },
  'réglages avancés : un fichier changé entre-temps ne s’écrase pas sans le dire': async () => {
    const ecrit = async () => (await envoye()).filter((x) => x.includes('config/raw'))
    const tape = (t) => js((t) => { const z = document.querySelector('textarea.w-code'); z.value = t; z.dispatchEvent(new Event('input', { bubbles: true })) }, t)
    await ouvre('admin2.avance.normal')
    await js(() => { vitrine.table['/api/config/raw'] = { text: 'a = 1' } })
    await clique('Ouvrir le fichier')
    await jusqua(() => document.querySelector('textarea.w-code'), 'fichier')
    await tape('a = 2')
    // Un réglage est enregistré ailleurs ; on revient après un tour dans une autre page.
    await js(() => { vitrine.table['/api/config/raw'] = { text: 'a = 1\nb = 3' } })
    await va('depannage')
    await va('depannage/avance')
    assert.equal(await jusqua(() => document.querySelector('textarea.w-code')?.value, 'brouillon'), 'a = 2')
    await clique('Enregistrer', '.w-code ~ .act')
    await jusqua(() => document.querySelector('main').innerText.includes('Le fichier a changé'), 'avertissement')
    assert.deepEqual(await ecrit(), [])
    await pause(400)
    await clique('Reprendre le fichier actuel')
    assert.equal(await js(() => document.querySelector('textarea.w-code').value), 'a = 1\nb = 3')
    await tape('a = 9')
    await js(() => { vitrine.table['/api/config/raw'] = { text: 'a = 1\nb = 4' } })
    await clique('Enregistrer', '.w-code ~ .act')
    await pause(400)
    await clique('Enregistrer le mien')
    await jusqua(() => vitrine.sent.length, 'envoi')
    assert.deepEqual(await ecrit(), ['["PUT","/api/config/raw",{"text":"a = 9"}]'])
  },
  'Station : deux clics n’envoient qu’une demande, « quand même » seulement si une session est en cours': async () => {
    await ouvre('admin2.avance.normal')
    await js(() => { vitrine.table['/api/update'] = { current: '0.90', available: true, latest: '0.91', installable: true, checked_seconds_ago: 5, notes: '', installing: null }; vitrine.table['/api/update/install'] = 'muette' })
    await va('depannage/ordinateur')
    await jusqua(() => [...document.querySelectorAll('main button')].some((b) => b.textContent.trim() === 'Mettre à jour'), 'bouton')
    await js(() => { const b = [...document.querySelectorAll('main button')].find((b) => b.textContent.trim() === 'Mettre à jour'); b.click(); b.click() })
    await jusqua(() => document.querySelector('main').innerText.includes('télécharge la mise à jour'), 'téléchargement')
    assert.equal((await envoye()).length, 1)
    for (const [code, demande] of [['installing', false], ['session', true]]) {
      await ouvre('admin2.avance.normal')
      await js((code) => { vitrine.table['/api/station/restart'] = { __status: 409, error: 'Un appareil est connecté', code } }, code)
      await va('depannage')
      await clique('Redémarrer', '.a-rang')
      await pause(400)
      assert.equal(await js(() => [...document.querySelectorAll('.a-rang [role=group]')].some((g) => !g.closest('[inert]') && g.getBoundingClientRect().height > 0 && g.textContent.includes('connecté'))), demande, code)
      assert.equal(await js(() => [...document.querySelectorAll('.a-rang button')].some((b) => b.textContent.startsWith('Redémarrer') && !b.disabled)), true, `${code} : bouton rendu`)
    }
  },
  'Station : redémarrée, plus aucun bandeau ; une mise à jour lancée ailleurs qui échoue se dit vite': async () => {
    const page = () => js(() => document.querySelector('main').innerText)
    await ouvre('admin2.avance.normal')
    await js(() => { vitrine.table['/api/station/restart'] = { ok: true } })
    await va('depannage')
    await clique('Redémarrer', '.a-rang')
    await jusqua(() => document.querySelector('.a-rang [role=status]')?.textContent.includes('redémarre…'), 'redémarrage')
    // Elle revient, sans la session d'avant.
    await js(() => { vitrine.table['/api/session'] = { ...vitrine.table['/api/session'], authenticated: false } })
    await jusqua(() => !document.querySelector('.a-rang [role=status]')?.textContent.includes('redémarre…'), 'retour')
    await va('depannage/ordinateur')
    await jusqua(() => document.querySelector('main h1')?.textContent.startsWith('Station'), 'page de la Station')
    assert.ok(!(await page()).includes('remplace ses fichiers'), await page())
    const maj = (plus) => js((plus) => { vitrine.table['/api/update'] = { current: '0.90', available: true, latest: '0.91', installable: true, checked_seconds_ago: 5, notes: '', installing: null, ...plus } }, plus)
    await ouvre('admin2.avance.normal')
    await maj({ installing: '0.91' })
    await va('depannage/ordinateur')
    await jusqua(() => document.querySelector('main').innerText.includes('télécharge la mise à jour'), 'téléchargement')
    await maj({ install_error: 'Paquet incomplet' })
    await jusqua(() => { const t = document.querySelector('main').innerText; return t.includes('Paquet incomplet') && !t.includes('télécharge la mise à jour') }, 'échec dit', 9000)
  },
  '« Régler le réseau » montre le relais, même lu en retard sur un petit écran': async () => {
    await taille(390, 700)
    await ouvre('admin.accueil.session')
    await clique('Régler le réseau', '.a-trois')
    await jusqua(() => document.querySelector('.p-network'), 'page Réseau')
    await jusqua(() => { const r = document.getElementById('relais')?.getBoundingClientRect(); return r && r.top >= 0 && r.bottom <= innerHeight }, 'relais en vue', 9000)
    // Une ancienne adresse, ouverte avant que le relais soit lu.
    await ouvre('admin2.ajouter.choix')
    await js(() => { window.relais = vitrine.table['/api/relay']; delete vitrine.table['/api/relay'] })
    await va('appareils/hors-de-chez-vous')
    await jusqua(() => document.querySelector('.p-network'), 'page Réseau')
    await pause(500)
    await js(() => { vitrine.table['/api/relay'] = window.relais })
    await jusqua(() => { const r = document.getElementById('relais')?.getBoundingClientRect(); return r && r.top >= 0 && r.bottom <= innerHeight }, 'relais en vue', 9000)
  },
  'barre : le trait suit son onglet quand la police arrive après lui, au téléphone aussi': async () => {
    for (const w of [1280, 390]) {
      await taille(w)
      await ouvre('admin.accueil.session')
      await va('securite')
      await jusqua(() => document.querySelector('.w-barre [aria-current=page]')?.textContent === 'Sécurité', 'Sécurité')
      await pause(600)
      const ecart = () => js(() => { const a = document.querySelector('.w-barre [aria-current=page]').getBoundingClientRect(), m = document.querySelector('.w-barre .kn-marker').getBoundingClientRect(); return Math.max(Math.abs(a.x - m.x), Math.abs(a.width - m.width)) })
      assert.ok((await ecart()) < 1, `avant, ${w} : ${await ecart()}`)
      // Une police plus large prend la place de l'autre : chaque onglet change, la barre non.
      await js(() => { for (const a of document.querySelectorAll('.w-barre nav a')) a.style.letterSpacing = '0.6px' })
      await pause(150)
      assert.ok((await ecart()) < 1, `après, ${w} : ${await ecart()} points`)
    }
  },
  'contrastes élevés : une case vide n’a pas l’air cochée': async () => {
    await ouvre('admin2.ajouter.choix')
    // La case d'Admin, telle qu'elle est posée dans les pages.
    await js(() => { const e = document.createElement('div'); e.innerHTML = '<label class="w-coche"><input type="checkbox"><i><svg class="kn-pic" viewBox="0 0 24 24"><path d="M4 12l6 6L20 6" stroke="currentColor"/></svg></i></label>'; document.querySelector('main').append(e) })
    const vu = () => js(() => { const i = document.querySelector('.w-coche i'); return [getComputedStyle(i.firstChild).visibility, getComputedStyle(i).borderTopWidth] })
    await p.d('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] })
    try {
      assert.deepEqual(await vu(), ['hidden', '1px'])
      await js(() => document.querySelector('.w-coche input').click())
      assert.deepEqual(await vu(), ['visible', '1px'])
    } finally {
      await p.d('Emulation.setEmulatedMedia', { features: [] })
    }
  },
  'contrastes élevés : le choix en cours et le bord des champs se voient': async () => {
    await p.d('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] })
    try {
      await ouvre('admin2.ajouter.invite')
      const [choisi, autre, bord] = await js(() => { const c = (e) => getComputedStyle(e); return [c(document.querySelector('.choice [aria-checked=true]')).backgroundColor, c(document.querySelector('.choice [aria-checked=false]')).backgroundColor, c(document.querySelector('.w-champ input')).borderTopWidth] })
      assert.notEqual(choisi, autre)
      assert.equal(bord, '1px')
      await ouvre('admin2.entree.connexion')
      assert.equal(await js(() => getComputedStyle(document.querySelector('.w-champ input')).borderTopWidth), '1px')
      await ouvre('admin2.avance.normal')
      assert.equal(await js(() => getComputedStyle(document.querySelector('main select')).borderTopWidth), '1px')
    } finally {
      await p.d('Emulation.setEmulatedMedia', { features: [] })
    }
  },
  'Station arrêtée, nom long : rien ne se couvre ni ne sort, de 640 à 1440 points': async () => {
    for (const langue of ['fr', 'en']) {
      await taille(1280)
      await ouvre('admin.accueil', langue)
      await js(() => { const s = vitrine.table['/api/status']; s.service.state = 'stopped'; s.hostname = 'ORDINATEUR-DU-BUREAU-DE-LA-MAISON' })
      await jusqua(() => document.querySelector('.a-marq').textContent.includes('MAISON'), 'nom long')
      for (const w of [1440, 1280, 1200, 1181, 1180, 1120, 1050, 980, 961, 960, 800, 640]) {
        await taille(w)
        await pause(60)
        assert.deepEqual(await heurts('.a-marq', '.w-barre nav a', '.w-sort'), w > 960 ? [] : (await heurts('.a-marq', '.w-sort')), `barre, ${w}, ${langue}`)
        assert.deepEqual(await heurts('.a-etat', '.a-zone', '.a-trois', '.a-jour'), [], `accueil, ${w}, ${langue}`)
        assert.equal(await js(() => document.documentElement.scrollWidth <= innerWidth), true, `largeur, ${w}, ${langue}`)
      }
    }
  },
  'mots de passe : les champs et leurs refus tiennent dans la page à 640 points': async () => {
    for (const ecran of ['admin2.entree.connexion', 'admin2.entree.premiereE', 'admin2.entree.changer'])
      for (const w of [1280, 1000, 861, 640, 480]) {
        await taille(w)
        await ouvre(ecran)
        const dehors = await js(() => { const c = document.querySelector('.w-form').getBoundingClientRect(); return [...document.querySelectorAll('.w-form :is(input, p, h1, button, a)')].filter((e) => { const r = e.getBoundingClientRect(); return r.width && (r.right > c.right + 1 || r.right > innerWidth) }).map((e) => e.textContent || e.type) })
        assert.deepEqual(dehors, [], `${ecran}, ${w}`)
        assert.ok((await js(() => document.querySelector('.w-champ:not(.court) input, .w-champ input').getBoundingClientRect().width)) > 220, `champ étroit : ${ecran}, ${w}`)
      }
  },
  'Station figée : l’avis « ne répond pas » vient': async () => {
    await ouvre('admin.accueil.session')
    await js(() => { vitrine.table['/api/status'] = 'muette' })
    await jusqua(() => document.querySelector('.w-band.muet'), 'avis', 30_000)
  },
  'horloge en retard : « Voir comment la régler » mène à l’explication': async () => {
    await ouvre('admin.accueil.session')
    const texte = 'Réglez la date, l’heure et le fuseau horaire'
    await js((texte) => { vitrine.table['/api/events'].events.unshift({ at: Date.now() / 1000 - 60, kind: 'warn', key: 'events.accountClockBehind', params: { minutes: 7 }, text: texte }) }, texte)
    await va('acces')
    await jusqua(() => document.querySelector('.a-tit'), 'accès')
    await va('')
    await jusqua(() => document.querySelector('.a-etat a'), 'accueil', 12_000)
    await clique('Voir comment la régler', '.a-etat')
    await jusqua((texte) => document.querySelector('.w-log')?.textContent.includes(texte), 'explication', 6000, texte)
  },
  'une question qui retire ou détache s’ouvre sur « Annuler »': async () => {
    for (const [ecran, commande, scope] of [['admin2.cles.liste', 'Retirer', 'main'], ['admin2.compte.oui', 'Détacher', 'main']]) {
      await ouvre(ecran)
      await clique(commande, scope)
      await jusqua(() => document.querySelector('[role=group] .act button'), 'question')
      await pause(400)
      assert.equal(await js(() => document.activeElement.closest('[role=group]') && document.activeElement.textContent.trim()), 'Annuler', ecran)
    }
  },
  '« Mettre fin à la session » demande d’abord ; annuler rend le focus': async () => {
    await ouvre('admin.accueil.session')
    await js(() => { vitrine.table['/api/session/end'] = { ok: true, method: 'app' } })
    await clique('Mettre fin à la session', '.a-sess')
    await pause(400)
    assert.deepEqual(await envoye(), [])
    assert.match(await js(() => document.querySelector('.a-sess [role=group]').textContent), /Mettre fin à la session de/)
    // Jamais sur ce qui coupe : Entrée ne met fin à rien.
    assert.equal(await js(() => document.activeElement.closest('[role=group]') && document.activeElement.textContent.trim()), 'Annuler')
    await clique('Annuler', '.a-sess')
    await pause(100)
    assert.equal(await js(() => document.activeElement.textContent.trim()), 'Mettre fin à la session')
    await clique('Mettre fin à la session', '.a-sess')
    await pause(400)
    await clique('Mettre fin à la session', '.a-sess [role=group]')
    assert.deepEqual(await envoye(), ['["POST","/api/session/end",null]'])
  },
  'session échue : le focus va au mot de passe': async () => {
    await ouvre('admin.accueil.session')
    await js(() => { document.querySelector('.w-barre nav a').focus(); vitrine.table['/api/status'] = { __status: 401, error: '' } })
    await jusqua(() => document.querySelector('.w-porte'), 'entrée')
    await pause(50)
    assert.equal(await js(() => document.activeElement.type), 'password')
  },
}

let rate = 0
try {
  for (const [nom, f] of Object.entries(essais)) {
    if (seul && !nom.includes(seul)) continue
    await taille(1280)
    try {
      await f()
      console.log(`ok   ${nom}`)
    } catch (e) {
      rate++
      console.log(`RATÉ ${nom}\n     ${e.message.split('\n').slice(0, 14).join('\n     ')}`)
    }
  }
} finally {
  await chrome.ferme()
  await serveur.ferme()
}
process.exitCode = rate ? 1 : 0
