// node apps/windows/tests/parcours.mjs : ce que les parcours de Link pour Windows garantissent, joué dans Chrome avec les
// vrais composants. Demande `npm ci --prefix apps/windows/ui`. `-- mot` : seulement les essais dont le nom le contient.
import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'

const seul = process.argv.slice(2).find((a) => !a.startsWith('-'))
const serveur = await vite('apps/windows/ui')
const chrome = await ouvreChrome()
const p = await chrome.page()
const cassees = []
await p.d('Runtime.enable')
p.sur('Runtime.exceptionThrown', (e) => cassees.push(e.exceptionDetails.exception?.description ?? e.exceptionDetails.text))
const pause = (ms) => new Promise((r) => setTimeout(r, ms))
await p.d('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false })
// Le pont avec l'app : `rep[commande]` répond ; `appels` garde ce qui est parti.
await p.d('Page.addScriptToEvaluateOnNewDocument', {
  source: `window.rep = { common_values: { manual_mbps: { min: 5, step: 5, max: 500, max_pyrowave: 2500, lg_tv_max: 100 }, max_sessions: 4, max_guests: 3, default_relay: 'share.kybernow.app', address_example: '192.168.1.24', admin_port: 31544 } }; window.appels = []; window.dit = [];
    window.plus_tard = () => { let ok; const p = new Promise((r) => (ok = r)); p.ok = ok; return p };
    window.__TAURI__ = { core: { invoke: async (c, a) => { appels.push(c); const r = rep[c]; return (typeof r === 'function' ? await r(a) : r) ?? null } }, event: { listen: async () => () => {} }, window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) } };`,
})
const neuve = async () => {
  await p.va(serveur.url + 'essais.html?lang=fr')
  for (let i = 0; i < 400 && !(await p.js('!!window.essai')); i++) await pause(50)
  assert.ok(await p.js('!!window.essai'), `la page d’essai ne s’est pas chargée ${cassees.slice(0, 2)}`)
}
// Ce qu'un geste attend, cinq secondes au plus : le Mac ou la CI peuvent être chargés.
const attends = async (expr) => {
  for (let i = 0; i < 100; i++) {
    if (await p.js(`!!(${expr})`)) return true
    await pause(50)
  }
  return false
}
const nomme = (texte) => `[...document.querySelectorAll('button')].filter((x) => !x.closest('.kn-ghost') && x.textContent.trim().replace(/\\s/g, ' ') === ${JSON.stringify(texte)}).at(-1)`
const bouton = async (texte) => {
  await attends(`(${nomme(texte)})?.disabled === false`)
  const ok = await p.js(`(() => { const b = ${nomme(texte)}; if (!b || b.disabled) return false; b.click(); return true })()`)
  assert.ok(ok, `bouton « ${texte} » absent ou inactif`)
  await pause(500)
}
const tape = async (sel, v) => {
  assert.ok(await attends(`document.querySelector(${JSON.stringify(sel)})`), `champ « ${sel} » absent : ${(await texte()).slice(0, 300)}`)
  await p.js(`(() => { const i = document.querySelector(${JSON.stringify(sel)}); i.value = ${JSON.stringify(v)}; i.dispatchEvent(new Event('input', { bubbles: true })) })()`)
}
const echap = async () => {
  await p.js(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`)
  await pause(300)
}
const texte = () => p.js('document.body.innerText')
const css = (sel, prop) => p.js(`getComputedStyle(document.querySelector(${JSON.stringify(sel)}))[${JSON.stringify(prop)}]`)

const CONSOLE = `{ host_id: '1', name: 'PS5', target: 'ps5', address: '', model: 'PS5' }`
const PS = `{ accounts: [], consoles: [], found: [], searched: true }`
const essais = {
  'Sony : rouvrir la page garde la connexion en cours': async () => {
    await p.js(`window.premiere = plus_tard(); let n = 0; rep.ps_login = () => (n++ ? null : premiere); essai.pose('Pair', { target: ${CONSOLE}, ps: ${PS}, onclose() {}, onaccount() {}, onpaired() {}, onplay() {} }); 0`)
    await pause(400)
    await bouton('Se connecter à PlayStation Network')
    await bouton('Rouvrir la page de Sony')
    assert.equal(await p.js(`appels.filter((x) => x === 'ps_login').length`), 2)
    assert.match(await texte(), /Rouvrir la page de Sony/)
    await p.js(`premiere.ok({ account: { id: 'x', name: 'Camille_K', consoles: 0 }, existed: false }); 0`)
    await pause(600)
    assert.match(await texte(), /code/i)
    assert.ok(await p.js(`!!document.querySelector('input[inputmode=numeric]')`), 'l’étape du code ne s’est pas ouverte')
  },
  'Sony : l’identifiant à la main ferme la page de Sony, puis la fenêtre': async () => {
    await p.js(`rep.ps_login = () => plus_tard(); rep.ps_account_manual = { account: { id: 'x', name: 'Camille', consoles: 0 }, existed: false }; essai.pose('Pair', { target: null, ps: ${PS}, onclose: () => dit.push('ferme'), onaccount: () => dit.push('compte'), onpaired() {}, onplay() {} }); 0`)
    await pause(400)
    await bouton('Se connecter à PlayStation Network')
    await bouton('Saisir l’identifiant à la main')
    assert.ok(await p.js(`appels.includes('ps_login_close')`))
    await tape('form input', 'AAAAAAAAAAA=')
    await tape('form input[maxlength="40"]', 'Camille')
    await pause(100)
    await bouton('Continuer')
    await pause(300)
    assert.deepEqual(await p.js('dit'), ['compte', 'ferme'])
  },
  'Prêt : le code part avec les choix du moment': async () => {
    await p.js(`window.x = essai.pose('LendCode', { open: false, name: 'PC', code: null, apps: [], duration: 7200, steam: 'friend', onclose() {}, oncreate: (d, s) => dit.push([d, s]), oncancel() {}, oncopy: async () => true }); 0`)
    await p.js(`x.duration = 14400; x.steam = 'host'; 0`)
    await pause(50)
    await p.js(`x.open = true; 0`)
    await pause(500)
    await bouton('Créer un code')
    // Pendant qu'elle est ouverte, le choix de la personne tient.
    await bouton('1 h')
    await p.js(`x.duration = null; 0`)
    await bouton('Créer un code')
    assert.deepEqual(await p.js('dit'), [[14400, 'host'], [3600, 'host']])
  },
  'Prêt : la demande dure deux minutes ici, quelle que soit l’heure de la Station': async () => {
    for (const ecart of [-3600, 3600]) {
      await p.js(`dit.length = 0; essai.pose('LendAsk', { computer: 'c', name: 'PC', ask: { id: 'r${ecart}', name: 'Sam', slot: false, app: 'mac', away: false, steam: 'friend', ends: Date.now() / 1000 + 120 + ${ecart} }, onclose: () => dit.push('ferme') }); 0`)
      await pause(900)
      assert.deepEqual(await p.js('dit'), [])
      assert.ok(await p.js(`!!document.querySelector('.lend-ask')`))
    }
    // Un créneau vu 80 secondes après l'annonce : il en reste 40, pas deux minutes.
    await p.js(`essai.pose('LendAsk', { computer: 'c', name: 'PC', ask: { id: 'tard', name: 'Sam', slot: true, app: '', away: false, steam: 'friend', ends: Date.now() / 1000 + 40 }, onclose() {} }); 0`)
    await pause(400)
    assert.match(await texte(), /0:(40|39|38)/)
    const [a, b, plausible, folle] = await p.js(`[essai.answerBy('q', 1000), essai.answerBy('q', 1050), essai.noticeBy('n', 1100, 1000), essai.noticeBy('m', 9000, 1000)]`)
    assert.deepEqual([a, b, plausible, folle], [1120, 1120, 1100, 1120])
  },
  'Ajout : après Échap, une réponse tardive n’ouvre plus rien': async () => {
    await p.js(`window.sonde = plus_tard(); rep.probe_address = () => sonde; window.props = { discovered: [], computers: [], onclose: () => (dit.push('ferme'), essai.retire()), onadded: () => dit.push('ajouté'), onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound: () => dit.push('console'), onconnect: () => dit.push('session') }; essai.pose('Add', { ...props, start: { kind: 'list' } }); 0`)
    await pause(300)
    const ligne = `[...document.querySelectorAll('button b')].find((b) => /Entrer une adresse/.test(b.textContent))`
    assert.ok(await attends(ligne), 'ligne « Entrer une adresse »')
    await p.js(`${ligne}.closest('button').click()`)
    await pause(300)
    await tape('form input', '10.0.0.9')
    await pause(50)
    await bouton('Continuer')
    await echap()
    await p.js(`sonde.ok({ host: '10.0.0.9', port: 9443, name: 'PC', fingerprint: 'sha256:aa', fingerprint_short: 'AAAA AAAA AAAA AAAA' }); 0`)
    await pause(300)
    assert.match(await texte(), /Ajouter un ordinateur/)
    assert.doesNotMatch(await texte(), /Est-ce bien/)
    // Le mot de passe se vérifie, la page se ferme : pas de session.
    await p.js(`window.verif = plus_tard(); rep.add_computer = () => verif; essai.pose('Add', { ...props, start: { kind: 'password', computer: { id: 'main', name: 'PC', host: 'h', port: 1, user: 'u', fingerprint: null } } }); 0`)
    await pause(300)
    await tape('form input[type=password]', 'essai')
    await pause(50)
    await bouton('Se connecter')
    await echap()
    await p.js(`verif.ok('main'); 0`)
    await pause(300)
    assert.deepEqual(await p.js('dit'), ['ferme'])
  },
  'Lien : l’adresse se remplit, rien ne part, l’empreinte est celle de l’ordinateur': async () => {
    await p.js(`rep.probe_address = { host: '10.0.0.9', port: 9443, name: 'PC', fingerprint: 'sha256:vraie', fingerprint_short: 'AAAA AAAA AAAA AAAA' }; appels.length = 0; essai.pose('Add', { discovered: [], computers: [], start: { kind: 'address', host: '10.0.0.9:9443' }, onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
    await pause(700)
    assert.equal(await p.js(`document.querySelector('form input').value`), '10.0.0.9:9443')
    assert.deepEqual(await p.js(`appels.filter((c) => /pair|probe|add/.test(c))`), [])
    await bouton('Continuer')
    assert.match(await texte(), /Est-ce bien PC/)
    assert.deepEqual(await p.js(`appels.filter((c) => /pair_start|add_computer/.test(c))`), [])
  },
  'Ouverture : ni clic ni touche avant que l’accueil se voie': async () => {
    const vu = await p.js(`(async () => {
      const attend = (ms) => new Promise((r) => setTimeout(r, ms)), recus = []
      const o = new essai.Opening(), b = document.createElement('button'); document.body.append(b)
      b.onclick = () => recus.push('clic'); const k = (e) => recus.push(e.key); addEventListener('keydown', k)
      const essaie = () => { b.click(); b.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })) }
      essaie(); const avant = [...recus]
      const fini = o.begin('normal', () => ({ x: 0, y: 0, side: 100 })); await fini; essaie(); const tot = [...recus]
      await attend(700); essaie(); removeEventListener('keydown', k); b.remove(); return { avant, tot, apres: recus } })()`)
    assert.deepEqual(vu, { avant: [], tot: [], apres: ['clic', 'Enter'] })
  },
  'Page neuve : une ligne ne répond pas pendant sa première demi-seconde': async () => {
    const vu = await p.js(`(async () => { const n = []; const s = new essai.Settled(); s.watch('a'); const f = s.pick(() => n.push(1)); f(); const tot = n.length; await new Promise((r) => setTimeout(r, 560)); f(); return [tot, n.length] })()`)
    assert.deepEqual(vu, [0, 1])
  },
  'Contrastes élevés : chaque commande garde un bord ou une couleur du système': async () => {
    await p.d('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: 'active' }] })
    try {
      const surligne = await p.js(`(() => { const i = document.createElement('i'); i.style.cssText = 'background:Highlight;forced-color-adjust:none'; document.body.append(i); const c = getComputedStyle(i).backgroundColor; i.remove(); return c })()`)
      await p.js(`rep.pair_start = '482913'; rep.pair_poll = 'pending'; window.props = { discovered: [{ id: 'f', name: 'PC du salon', host: 'h', port: 1, fingerprint: 'sha256:aa' }], computers: [], onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }; essai.pose('Add', { ...props, start: { kind: 'list' } }); 0`)
      await pause(300)
      assert.equal(await css('.act', 'backgroundColor'), surligne, '« Ajouter »')
      await p.js(`essai.pose('Add', { ...props, start: { kind: 'found', found: props.discovered[0] } }); 0`)
      await pause(400)
      assert.equal(await css('.code i[aria-hidden]', 'borderTopWidth'), '1px', 'cases du code')
      await p.js(`essai.pose('Join', { code: '48', link: null, onclose() {}, onjoined() {}, onborrow() {}, oninvite() {} }); 0`)
      await pause(400)
      assert.deepEqual(await p.js(`[...document.querySelectorAll('.typed i:not(.gap)')].map((i) => getComputedStyle(i).borderTopWidth)`), ['1px', '1px', '2px', '1px', '1px', '1px'], 'cases du code à taper')
      assert.equal(await css('.typed .here', 'borderTopColor'), surligne, 'case à remplir')
      await p.js(`essai.pose('LendAsk', { computer: 'c', name: 'PC', ask: { id: 'z', name: 'Sam', slot: false, app: '', away: false, steam: 'friend', ends: 0 }, onclose() {} }); 0`)
      await pause(400)
      assert.equal(await css('.lend-ask i.wide', 'borderTopWidth'), '1px', 'temps restant')
      assert.match(await css('.lend-ask i.wide', 'backgroundImage'), new RegExp(surligne.replace(/[()]/g, '\\$&')))
      await p.js(`(() => { const i = document.createElement('input'); i.className = 'kn-field'; document.getElementById('app').append(i) })()`)
      assert.equal(await css('input.kn-field', 'borderTopWidth'), '1px', 'champ du prénom')
      await p.js(`rep.ps_settings = { settings: { resolution: 'auto', fps: 60, bitrate_kbps: 40000, codec: 'auto', fullscreen: true, rumble: 100, triggers: 100 }, layout: { curve: 1, sensitivity: 1, deadzone: 0.1, mouse_stick: false, invert_y: false, keys: {}, buttons: {} } }; essai.pose('Settings', { console: { id: 'p', name: 'PS5', model: 'PS5', status: 'ready', accounts: [] }, theme: 'dark', start: 'picture', onclose() {}, onpair() {}, onremoved() {} }); 0`)
      await pause(500)
      assert.equal(await css('.rubric[aria-current]', 'outlineWidth'), '2px', 'rubrique ouverte')
      // Le rail et sa part pleine : lus dans les pixels, Chrome ne rend pas le style de cette partie.
      const r = await p.js(`(() => { const r = document.querySelector('input[type=range]').getBoundingClientRect(); return [r.x, r.y, r.width, r.height] })()`)
      const { data } = await p.d('Page.captureScreenshot', { format: 'png', clip: { x: r[0], y: r[1], width: r[2], height: r[3], scale: 1 } })
      const vus = await p.js(`(async () => { const i = new Image(); i.src = 'data:image/png;base64,${data}'; await i.decode(); const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const g = c.getContext('2d'); g.drawImage(i, 0, 0); const l = (x) => { const s = new Set(); for (let y = 0; y < i.height; y++) s.add([...g.getImageData(x, y, 1, 1).data].join()); return s.size }; return [l(12), l(i.width - 12)] })()`)
      assert.ok(vus[0] >= 2 && vus[1] >= 2, `rail du débit invisible : ${vus}`)
    } finally {
      await p.d('Emulation.setEmulatedMedia', { features: [] })
    }
  },
  'Consoles : aucun nom de texte à la place d’un texte': async () => {
    await p.js(`essai.pose('Shelf', { ps: ${PS}, start: 'list', onclose() {}, onpair() {}, onaddaccount() {} }); 0`)
    await pause(500)
    const vu = await texte()
    assert.match(vu, /Aucune console/)
    assert.doesNotMatch(vu, /\b[a-z]+\.[a-z]+[A-Z]\w+/)
  },
  'Prêt rendu : l’accueil le dit, puis redevient lui-même': async () => {
    // Vingt secondes en une demi-seconde.
    const [juste, apres, session] = await p.js(`(async () => {
      const vrai = window.setTimeout; window.setTimeout = (f, ms, ...a) => vrai(f, ms === 20000 ? 500 : ms, ...a)
      const l = essai.loans, c = { id: 'c', online: true, lend: { name: 'Sam', connected: true, state: 'lent' } }, rendu = { ...c, lend: null }
      l.watch([c]); l.watch([rendu]); const juste = l.shows(rendu)
      await new Promise((r) => vrai(r, 800)); const apres = l.shows(rendu)
      l.watch([c]); l.watch([rendu], ['c']); return [juste, apres, l.shows(rendu)] })()`)
    assert.deepEqual([juste, apres, session], [true, false, false])
  },
  'Jeux et apps : double clic, ordre, prêté, invité': async () => {
    const vue = (o = {}) => JSON.stringify({ shelf: 'ready', heading: 'Jeux', can_launch: true, resume: null, note: null, sources: [], ...o, titles: (o.ids ?? [1, 2, 3]).map((n) => ({ id: `t${n}`, name: `Titre ${n}`, game: true, source: 'steam', source_text: 'Steam', image: null, favourite: false, when: '', drawn: { initials: `T${n}`, tint: 0, from: '#4A3FA8', to: '#231C5E' } })) })
    const pose = (o, plus = '') => p.js(`window.ouverts = []; window.rangee = essai.pose('TitleRow', { computer: 'c', name: 'Atelier', view: ${vue(o)}, picture: null, off: false, planned: null, onopen: (t) => ouverts.push(t.id), onall() {}, onfavourite() {}, ${plus} }); 0`)
    const clic = () => p.js(`document.querySelector('.row button').click(); ouverts.join()`)
    await pose({})
    assert.ok(await attends(`document.querySelector('.row button')`))
    assert.equal(await clic(), '', 'la rangée vient d’arriver')
    await pause(600)
    assert.equal(await clic(), 't1')
    // La liste change d'ordre sous la souris : le clic parti avant de le voir n'ouvre rien.
    assert.equal(await p.js(`(async () => { rangee.view = ${vue({ ids: [3, 1, 2] })}; await new Promise((r) => setTimeout(r, 60)); const b = document.querySelector('.row button'); b.click(); return [b.title, ouverts.join()].join() })()`), 'Titre 3,t1')
    await pause(600)
    assert.equal(await clic(), 't1,t3')
    assert.match(await css('.art i', 'backgroundImage'), /rgb\(74, 63, 168\)/, 'la teinte du cœur')
    await pose({}, 'lent: true')
    await pause(700)
    assert.equal(await clic(), '', 'prêté : rien ne s’ouvre')
    assert.match(await texte(), /Reprenez l’ordinateur pour ouvrir un titre\./)
    assert.doesNotMatch(await texte(), /Tout voir/)
    await pose({ can_launch: false })
    await pause(700)
    assert.equal(await clic(), '', 'invité')
    assert.match(await texte(), /Atelier vous montre ses jeux et ses apps\./)
    assert.match(await texte(), /Tout voir/)
  },
  'Prêt rendu : les titres reviennent tout de suite, sous le message': async () => {
    await p.js(`window.ouverts = []
      rep.titles_view = { shelf: 'ready', heading: 'Jeux', can_launch: true, resume: null, note: null, sources: [], titles: [1, 2].map((n) => ({ id: 't' + n, name: 'Titre ' + n, game: true, source: 'steam', source_text: 'Steam', image: null, favourite: false, when: '', drawn: { initials: 'T' + n, tint: 0, from: '#4A3FA8', to: '#231C5E' } })) }
      window.pc = { id: 'rendu', name: 'Atelier', online: true, preview: null, settings: { profile: 'jeu', custom: null }, lend: { name: 'Sam', connected: true, state: 'lent', since: Date.now() / 1000 - 60, until: Date.now() / 1000 + 3600 } }
      essai.loans.watch([pc])
      const rien = () => {}
      window.accueil = essai.pose('HomeScreen', { computers: [pc], selected: pc, discovered: [], thisPc: null, battery: null, retrying: false, error: null, fresh: false, list: 'home', lists: [], lendWords: true, ontitle: (id, t) => ouverts.push(t.id),
        ...Object.fromEntries(['onlist', 'onselect', 'onconnect', 'onwatch', 'onshow', 'onretry', 'onwake', 'onsettings', 'onunplan', 'onnotice', 'onprofile', 'onadd', 'onjoin', 'onborrow', 'onremovefriend', 'ontakeback', 'onplay', 'onpair', 'onconsolesettings', 'onconsoles', 'onchooseaccount', 'onpssearch', 'onsignin', 'oncancelsignin', 'onswitch', 'onmanage', 'onsignout', 'onapp', 'onpalette', 'onsignup', 'onclosecard', 'onpairedlater', 'onnews'].map((k) => [k, rien])) }); 0`)
    const clic = () => p.js(`document.querySelector('.titles .row button').click(); ouverts.join()`)
    assert.ok(await attends(`document.querySelector('.titles .row button')`), 'la rangée, pendant le prêt')
    await pause(700)
    assert.match(await texte(), /Prêté à Sam[^]*Reprenez l’ordinateur pour ouvrir un titre\./)
    assert.equal(await clic(), '', 'prêté : rien ne s’ouvre')
    // Rendu sous la souris : le clic déjà parti n'ouvre rien, le suivant si.
    assert.equal(await p.js(`(async () => { const rendu = { ...pc, lend: null }; essai.loans.watch([rendu]); accueil.computers = [rendu]; accueil.selected = rendu; await new Promise((ok) => setTimeout(ok, 60)); document.querySelector('.titles .row button').click(); return ouverts.join() })()`), '')
    const vu = await texte()
    assert.match(vu, /L’ordinateur est à vous/)
    assert.match(vu, /Tout voir/)
    assert.doesNotMatch(vu, /Reprenez l’ordinateur pour ouvrir/)
    await pause(600)
    if (process.env.PHOTO) writeFileSync(process.env.PHOTO, Buffer.from((await p.d('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
    assert.equal(await clic(), 't1')
  },
}

let rates = 0
for (const [nom, essai] of Object.entries(essais)) {
  if (seul && !nom.includes(seul)) continue
  try {
    await neuve()
    await essai()
    console.log('✔', nom)
  } catch (e) {
    rates++
    console.log('✖', nom, '\n  ', e.message, ...cassees.splice(0).slice(0, 2))
  }
}
await chrome.ferme()
await serveur.ferme()
console.log(rates ? `${rates} essai(s) raté(s)` : 'tout passe')
process.exit(rates ? 1 : 0)
