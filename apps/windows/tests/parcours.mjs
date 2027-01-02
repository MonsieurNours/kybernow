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
const PC = `{ id: 'a', name: 'Atelier', host: '10.0.0.2', port: 9443, user: 'u', fingerprint: 'sha256:aa', fingerprint_short: 'AA', address: '10.0.0.2', relay_label: '', os: 'Ubuntu', gpu: null, settings: { profile: 'jeu', custom: null }, last: null, wake: [], online: true, info: null, preview: null, preview_source: null }`
// Le pont avec l'app : `rep[commande]` répond ; `appels` garde ce qui est parti.
await p.d('Page.addScriptToEvaluateOnNewDocument', {
  source: `window.rep = { common_values: { manual_mbps: { min: 5, step: 5, max: 500, max_pyrowave: 2500, lg_tv_max: 100 }, max_sessions: 4, max_guests: 3, default_relay: 'share.kybernow.app', address_example: '192.168.1.24', admin_port: 31544 }, share_defaults: { name: '', quality: 'auto' }, lend_friends: [], accounts: [], account_list: [], ps_state: { accounts: [], consoles: [], found: [], searched: true } }; window.appels = []; window.dit = [];
    if (location.pathname === '/') Object.assign(rep, { snapshot: { computers: [${PC}], discovered: [], this_pc: null, version: '0', sessions: [] }, near_state: { ask: null, computers: ['a'], waits: null }, app_info: { update: null, battery: 'alleger', interface_sounds: false, lang: 'fr' }, welcome_state: { show: false, card: null, relay: 'x' } });
    window.ecoutes = {}; window.nouvelle = (n, payload) => { for (const f of ecoutes[n] ?? []) f({ payload }) };
    window.plus_tard = () => { let ok; const p = new Promise((r) => (ok = r)); p.ok = ok; return p };
    window.__TAURI__ = { core: { invoke: async (c, a) => { appels.push(c); const r = rep[c]; return (typeof r === 'function' ? await r(a) : r) ?? null } }, event: { listen: async (n, f) => { (window.ecoutes[n] ??= []).push(f); return () => {} } }, window: { getCurrentWindow: () => ({ minimize() {}, toggleMaximize() {}, close() {} }) } };`,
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
// L'essai tient l'horloge des demi-secondes : une machine lente n'y change rien.
const fige = () => p.js(`(() => { const t = performance.now(); window.avance = 0; performance.now = () => t + avance })()`)
const passe = (ms) => p.js(`avance += ${ms}`)
// La vraie page de l'accueil, avec un ordinateur en ligne qui sait se servir de ce PC.
const accueil = async () => {
  await p.va(serveur.url + '?lang=fr')
  await p.js(`window.demande = (id, name = 'Salon', waits = null) => nouvelle('near', { ask: { id, computer: 'b', name, screen: true, place: 'right', title: name + ' veut utiliser cet écran', text: 'x', origin: 'y', until: Date.now() + 60000, adds: false, never: 'Ne plus demander' }, computers: ['a'], waits, rank: waits ? 1 : 0 }); 0`)
  assert.ok(await attends(`document.querySelector('.ui h1, .ui h2')`), 'l’accueil')
  await pause(1500)
  await p.js(`rep.take_action = { kind: 'add' }`)
}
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
  'Code : une Station d’avant la 0.90 se compare une fois, puis son code': async () => {
    await p.js(`window.demandes = []; rep.pair_poll = 'pending'; rep.pair_start = (a) => (demandes.push([a.compared, a.candidate.fingerprint]), a.compared ? { state: 'ready', code: '482913' } : { state: 'old', candidate: { ...a.candidate, fingerprint: 'sha256:vue', fingerprint_short: 'AAAA BBBB CCCC DDDD' } }); essai.pose('Add', { discovered: [], computers: [], start: { kind: 'found', found: { id: 'f', name: 'PC du salon', host: 'h', port: 1, fingerprint: null } }, onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
    await pause(700)
    assert.match(await texte(), /Est-ce bien PC du salon/)
    assert.match((await texte()).replace(/\s/g, ''), /AAAABBBBCCCCDDDD/)
    await bouton('Ce sont les mêmes')
    await pause(700)
    assert.match(await texte(), /Comparez ce code/)
    assert.deepEqual(await p.js('demandes'), [[false, null], [true, 'sha256:vue']])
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
  'Lien collé : l’adresse se remplit, l’empreinte du lien n’est pas crue': async () => {
    await p.js(`rep.parse_link = { host: '10.0.0.9', port: 9443, name: 'PC', fingerprint: 'sha256:du-lien', fingerprint_short: 'BBBB' }; appels.length = 0; essai.pose('Add', { discovered: [], computers: [], start: { kind: 'list' }, onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
    await pause(700)
    const ligne = `[...document.querySelectorAll('button b')].find((b) => /Coller un lien/.test(b.textContent))`
    assert.ok(await attends(ligne), 'ligne « Coller un lien »')
    await p.js(`${ligne}.closest('button').click()`)
    await pause(300)
    await tape('form input', 'kybernow://pair?host=10.0.0.9')
    await pause(600)
    await bouton('Continuer')
    assert.equal(await p.js(`document.querySelector('form input').value`), '10.0.0.9:9443')
    assert.deepEqual(await p.js(`appels.filter((c) => /pair|probe|add/.test(c))`), [])
  },
  'Lien de prêt collé : sa page s’ouvre avec lui, rien d’autre ne part': async () => {
    await p.js(`rep.lend_invite = { login: 'sam', host: 'Camille', relay: false }; appels.length = 0; essai.pose('Add', { discovered: [], computers: [], start: { kind: 'list' }, onclose() {}, onadded() {}, onfriend() {}, onlend: (l, i) => dit.push([l, i.host]), onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
    const ligne = `[...document.querySelectorAll('button b')].find((b) => /Coller un lien/.test(b.textContent))`
    assert.ok(await attends(ligne), 'ligne « Coller un lien »')
    await pause(600)
    await p.js(`${ligne}.closest('button').click()`)
    await pause(300)
    await tape('form input', ' kybernow://borrow?host=10.0.0.9&port=9443&login=sam ')
    await pause(600)
    await bouton('Continuer')
    assert.deepEqual(await p.js('dit'), [['kybernow://borrow?host=10.0.0.9&port=9443&login=sam', 'Camille']])
    assert.deepEqual(await p.js(`appels.filter((c) => /pair|probe|add|parse|look/.test(c))`), [])
  },
  'Loin de l’ordinateur : son empreinte est lue avant d’être comparée, une autre arrête tout': async () => {
    const ouvre = async (annonce) => {
      await p.js(`window.sonde = plus_tard(); rep.pair_start = '482913'; rep.pair_poll = 'pending'; rep.probe_address = () => sonde; rep.add_computer = (a) => { window.envoye = a.candidate; return 'neuf' }; window.envoye = null; appels.length = 0; essai.pose('Add', { discovered: [], computers: [], start: { kind: 'found', found: { id: 'x', name: 'PC', host: '10.0.0.9', port: 9443, fingerprint: ${JSON.stringify(annonce)} } }, onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
      await pause(600)
      await bouton('Je ne suis pas devant l’ordinateur')
    }
    const lue = `{ host: '10.0.0.9', port: 9443, name: 'PC', fingerprint: 'sha256:AA:BB', fingerprint_short: 'AAAA BBBB CCCC DDDD' }`
    const pret = `(${nomme('Ce sont les mêmes')})?.disabled === false`
    for (const annonce of [null, 'sha256:aabb']) {
      await ouvre(annonce)
      assert.ok(await p.js(`appels.includes('probe_address')`), 'l’ordinateur n’est pas interrogé')
      assert.equal(await p.js(`!!(${pret})`), false, 'rien à comparer, et pourtant le bouton répond')
      await p.js(`sonde.ok(${lue}); 0`)
      assert.ok(await attends(pret))
      assert.match(await texte(), /AAAA/)
      await bouton('Ce sont les mêmes')
      await tape('input[autocomplete=username]', 'camille')
      await tape('input[type=password]', 'secret')
      assert.equal(await p.js('envoye'), null)
      await bouton('Ajouter l’ordinateur')
      assert.equal(await p.js('envoye.fingerprint'), 'sha256:AA:BB')
    }
    await ouvre('sha256:ccdd')
    await p.js(`sonde.ok(${lue}); 0`)
    await pause(300)
    assert.match(await texte(), /N’allez pas plus loin/)
    assert.equal(await p.js('envoye'), null)
    // Aucune réponse : rien à comparer, on peut réessayer.
    await ouvre(null)
    await p.js(`rep.probe_address = ${lue}; sonde.ok(Promise.reject('-')); 0`)
    await pause(300)
    assert.equal(await p.js(`!!(${nomme('Ce sont les mêmes')})`), false)
    await bouton('Réessayer')
    assert.ok(await attends(pret), 'après « Réessayer », rien à comparer')
    assert.equal(await p.js('envoye'), null)
    // Gardé sans empreinte : le nouveau mot de passe attend la comparaison.
    await p.js(`essai.pose('Add', { discovered: [], computers: [], start: { kind: 'password', computer: { id: 'x', name: 'PC', host: '10.0.0.9', port: 9443, user: 'camille', fingerprint: null, fingerprint_short: '' } }, onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }); 0`)
    await pause(600)
    await tape('input[type=password]', 'secret')
    await bouton('Se connecter')
    assert.ok(await attends(pret), 'l’empreinte n’est pas montrée')
    assert.equal(await p.js('envoye'), null)
  },
  'Rejoindre : après Retour, la réponse n’ouvre rien et l’hôte est prévenu': async () => {
    const quitte = async (reponse) => {
      await p.js(`window.faits = []; window.porte = plus_tard(); rep.share_join = () => porte; for (const c of ['share_return', 'share_cancel']) rep[c] = (a) => void faits.push([c, a.id ?? a.wait]); essai.pose('Join', { code: '482913', onclose() {}, onjoined: () => faits.push('ouvert'), onborrow: () => faits.push('emprunt'), oninvite: () => faits.push('invitation') }); 0`)
      await pause(600)
      await bouton('Rejoindre')
      await p.js(`essai.retire(); 0`)
      await p.js(`porte.ok(${JSON.stringify(reponse)}); 0`)
      await pause(300)
      return p.js('faits')
    }
    assert.deepEqual(await quitte({ kind: 'joined', id: 'guest-4' }), [['share_return', 'guest-4']])
    assert.deepEqual(await quitte({ kind: 'pending', wait: 7 }), [['share_cancel', 7]])
    assert.deepEqual(await quitte({ kind: 'lend', ticket: 1 }), [])
  },
  'Réglages : une page n’envoie que ce qui vient de changer': async () => {
    const parti = await p.js(`(async () => {
      const parti = []; rep.save_settings = (a) => void parti.push(a)
      const r = new essai.Room({ id: 'main', settings: { profile: 'jeu', audio: 'auto', microphone: false, custom: null } }, null, 'alleger')
      r.save({ audio: '6' }); r.save({ profile: 'bureau', codec: null }); await new Promise((ok) => setTimeout(ok, 100)); return parti })()`)
    assert.deepEqual(parti, [{ id: 'main', change: { audio: '6' } }, { id: 'main', change: { profile: 'bureau', codec: null } }])
  },
  'Manettes : corriger un stick, et rien de gardé quand l’app passe derrière': async () => {
    await p.js(`window.partis = []; __TAURI__.event.listen = async (n, f) => ((window.dis = (v) => f({ payload: v })), () => {});
      for (const c of ['sticks_measure', 'sticks_cancel', 'sticks_set', 'sticks_pick']) rep[c] = (a) => void partis.push([c, ...Object.values(a ?? {})]);
      window.vue = (plus) => dis({ round: 1, pads: [{ id: 3, name: 'DualSense', sony: true, battery: null }, { id: 5, name: 'Xbox', sony: false, battery: null }], pad: 3, ready: true, sticks: [0.14, 0, 0, 0], triggers: [0, 0], down: [], one: false, drifts: null, grew: null, measure: null, done: 0, held: false, zones: [0, 0], ...plus });
      essai.pose('Gamepads', {}); 0`)
    await pause(400)
    await p.js(`vue({}); 0`)
    await pause(700)
    assert.match(await texte(), /Vaut pour toutes vos manettes «\s?DualSense\s?» sur/)
    // La proposition arrive sous un clic déjà parti.
    const corriger = `[...document.querySelectorAll('[data-side=left] button')].find((b) => /Corriger ce stick/.test(b.textContent))`
    await p.js(`vue({ drifts: 'left' }); 0`)
    assert.ok(await attends(corriger), 'la proposition')
    await p.js(`${corriger}.click()`)
    assert.deepEqual(await p.js('partis'), [])
    await pause(600)
    await p.js(`${corriger}.focus(); ${corriger}.click()`)
    await p.js(`vue({ measure: 'going', done: 0.3 }); 0`)
    await pause(100)
    assert.match(await texte(), /Lâchez les sticks/)
    assert.equal(await p.js('document.activeElement.textContent.trim()'), 'Annuler')
    // L'app passe derrière : la mesure est oubliée, sans zone.
    await p.js(`vue({ round: 2 }); 0`)
    await pause(100)
    assert.doesNotMatch(await texte(), /Lâchez les sticks/)
    assert.deepEqual(await p.js('partis'), [['sticks_measure', 'left']])
    // Corrigé : la barre ne répond pas tout de suite, puis règle.
    await p.js(`vue({ round: 2, drifts: 'left' }); 0`)
    await pause(600)
    await p.js(`${corriger}.click(); vue({ round: 2, measure: 'zone', done: 1, zones: [18, 0] }); vue({ round: 2, zones: [18, 0] }); 0`)
    assert.ok(await attends(`document.querySelector('[data-side=left] input')?.value === '18'`), 'la barre')
    const glisse = (v) => p.js(`(() => { const i = document.querySelector('[data-side=left] input'); i.value = '${v}'; i.dispatchEvent(new Event('change', { bubbles: true })); return i.value })()`)
    assert.equal(await glisse(30), '18')
    await pause(600)
    await glisse(22)
    assert.deepEqual(await p.js('partis.slice(2)'), [['sticks_set', 3, 'left', 22, true]])
    // Ramenée à zéro sur un stick qui dérive : la barre reste sous le doigt, et la fin du geste part.
    await p.js(`partis.length = 0; document.querySelector('[data-side=left] input').focus(); (() => { const i = document.querySelector('[data-side=left] input'); i.value = '0'; i.dispatchEvent(new Event('input', { bubbles: true })) })(); vue({ round: 2, drifts: 'left' }); 0`)
    await pause(100)
    assert.ok(await p.js(`!!document.querySelector('[data-side=left] input')`), 'la barre a disparu sous le doigt')
    await glisse(0)
    assert.deepEqual(await p.js('partis'), [['sticks_set', 3, 'left', 0, false], ['sticks_set', 3, 'left', 0, true]])
    // Ailleurs, la proposition reprend sa place.
    await p.js(`document.activeElement.blur(); 0`)
    await pause(100)
    assert.equal(await p.js(`!!document.querySelector('[data-side=left] input')`), false)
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
      await p.js(`rep.pair_start = { state: 'ready', code: '482913' }; rep.pair_poll = 'pending'; window.props = { discovered: [{ id: 'f', name: 'PC du salon', host: 'h', port: 1, fingerprint: 'sha256:aa' }], computers: [], onclose() {}, onadded() {}, onfriend() {}, onaccount() {}, onjoin() {}, onconsole() {}, onconsolefound() {}, onconnect() {} }; essai.pose('Add', { ...props, start: { kind: 'list' } }); 0`)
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
  'Manette vue par les jeux : l’ancien choix repris, et seulement ce que dit l’ordinateur': async () => {
    const vu = await p.js(`(() => {
      const { checked, kept, padLine, padRows } = essai.pads
      const f = (works, why) => [{ key: 'gyroscope', works, why }, { key: 'lightbar', works, why }]
      const de = (seen, features) => ({ view: 'auto', dualsense: null, pads: [{ id: 7, seen, features }] })
      const ligne = (c) => { const l = padLine({ id: 7, name: 'DualSense' }, 0, 'auto', c, true, ' : '); return [l.detail, (l.works ?? []).map((w) => [w.label, w.ok, w.note ?? ''])] }
      return {
        repris: [checked({ gamepad: 'xbox360' }), checked({ gamepad: 'fidele' }), checked({ gamepad: 'fidele', pad_view: 'xbox' }), checked({ gamepad: 'xbox360', pad_view: 'asis' })],
        garde: kept('dualsense'),
        oui: ligne(de('dualsense', f(true, null))), xbox: ligne(de('xbox', f(false, 'xbox'))), sans: ligne(de('dualshock4', f(false, 'computer'))), muette: ligne(de(null, f(false, null))), attend: ligne(null),
        reglages: [padRows(de('xbox', f(false, 'xbox'))), padRows(de(null, f(false, null))), padRows(null)],
        invite: padLine({ id: 7, name: '' }, 1, 'auto', null, false, ' : ').seen ?? null,
      } })()`)
    assert.deepEqual(vu.repris, ['auto', 'dualsense', 'xbox', 'dualsense'])
    assert.deepEqual(vu.garde, { pad_view: 'dualsense', gamepad: 'fidele' })
    assert.deepEqual(vu.oui, ['Joueur 1 · Vue par les jeux : DualSense', [['Gyroscope', true, ''], ['Lumière', true, ''], ['Vibrations', true, '']]])
    assert.deepEqual(vu.xbox, ['Joueur 1 · Vue par les jeux : Xbox', [['Gyroscope', false, 'pas en Xbox'], ['Lumière', false, 'pas en Xbox'], ['Vibrations', true, '']]])
    assert.deepEqual(vu.sans, ['Joueur 1 · Vue par les jeux : DualShock 4', [['Gyroscope', false, 'pas sur cet ordinateur'], ['Lumière', false, 'pas sur cet ordinateur'], ['Vibrations', true, '']]])
    // Une Station d'avant ne dit rien : le choix, et aucune promesse.
    assert.deepEqual([vu.muette, vu.attend], [['Joueur 1 · Vue par les jeux : Auto', []], ['Joueur 1 · Vue par les jeux : Auto', []]])
    assert.deepEqual(vu.reglages, [[{ row: 0, works: true }, { row: 1, works: true }, { row: 2, works: false }], null, null])
    assert.equal(vu.invite, null)
  },
  'Agrandissement : sans choix, la valeur du profil ; un choix part avec les réglages ; coupé tout seul, il se voit éteint': async () => {
    await p.js(`window.garde = []; rep.save_settings = (a) => void garde.push(a.change); rep.displays_info = (a) => ({ plan: {}, upscale: a.settings.upscale ?? a.settings.profile !== 'jeu' }); window.salle = new essai.Room({ id: 'pc', settings: { profile: 'jeu' } }, null, 'alleger'); salle.read(); 0`)
    await pause(100)
    assert.deepEqual(await p.js('salle.upscale'), { on: false, sharpness: 40, held: null })
    await p.js(`salle.pick('bureau'); salle.read(); 0`)
    await pause(100)
    assert.equal(await p.js('salle.upscale.on'), true)
    await p.js(`salle.save({ upscale: false }); salle.save({ sharpness: 65 }); 0`)
    await pause(100)
    assert.deepEqual(await p.js('[salle.upscale, ...garde.slice(-2)]'), [{ on: false, sharpness: 65, held: null }, { upscale: false }, { sharpness: 65 }])
    const vu = (choix, mesures) => p.js(`essai.upscaleShown(${JSON.stringify({ upscale: choix })}, { upscale: true }, ${JSON.stringify(mesures)}, 'aide') ?? null`)
    assert.deepEqual(await vu(null, null), { on: true, sharpness: 40, help: 'aide', warn: false })
    assert.deepEqual(await vu(true, { upscale: { help: 'coupé', cut: true } }), { on: false, sharpness: 40, help: 'coupé', warn: true })
    assert.equal(await vu(true, {}), null, 'la carte ne sait pas : rien à montrer')
    // Sur batterie, ou après une coupure retenue : éteint, et le texte le dit ; un choix gagne toujours.
    assert.deepEqual(await vu(null, { upscale: { help: 'batterie', cut: false, on: false } }), { on: false, sharpness: 40, help: 'batterie', warn: false })
    assert.deepEqual(await vu(true, { upscale: { help: 'de à', cut: false, on: true } }), { on: true, sharpness: 40, help: 'de à', warn: false })
    await p.js(`rep.displays_info = (a) => ({ plan: {}, upscale: a.settings.upscale ?? false, upscale_held: a.settings.upscale == null ? { help: 'coupé', cut: true } : null }); window.salle = new essai.Room({ id: 'pc', settings: { profile: 'bureau' } }, null, 'alleger'); salle.read(); 0`)
    await pause(100)
    assert.deepEqual(await p.js('salle.upscale'), { on: false, sharpness: 40, held: 'coupé' })
    await p.js(`salle.save({ upscale: true }); 0`)
    await pause(100)
    assert.deepEqual(await p.js('[salle.upscale, garde.at(-1)]'), [{ on: true, sharpness: 40, held: null }, { upscale: true }])
  },
  'Sons : rien de lu ni d’ouvert s’ils sont coupés, un seul à la fois, deux demandes en une': async () => {
    const vu = await p.js(`(async () => {
      const faits = []; let etat = 'suspended'
      const noeud = () => ({ gain: { value: 1, setValueAtTime() {}, linearRampToValueAtTime() {} }, connect(x) { return x }, disconnect() {} })
      window.AudioContext = class { constructor() { faits.push('ouvert') } get state() { return etat } get currentTime() { return 0 } resume() { etat = 'running'; return Promise.resolve() } suspend() { etat = 'suspended'; return Promise.resolve() }
        decodeAudioData(b) { return Promise.resolve({ b: b.byteLength }) } createGain() { return noeud() } createBufferSource() { return { ...noeud(), start() { faits.push('joue') }, stop() { faits.push('coupe') } } } }
      const s = new essai.Sounds(), attend = (ms) => new Promise((r) => setTimeout(r, ms))
      await s.play('pass'); const muet = [...faits]
      s.on = true; for (let i = 0; i < 60 && s.read.size < 6; i++) await attend(50)
      await s.play('knock'); await s.play('knock'); await s.play('pass'); s.on = false; await s.play('back')
      return { muet, lus: s.read.size, faits } })()`)
    assert.deepEqual(vu, { muet: [], lus: 6, faits: ['ouvert', 'joue', 'coupe', 'joue', 'coupe'] })
  },
  'Prêt rendu : l’accueil le dit, puis redevient lui-même': async () => {
    // Une minute en une demi-seconde.
    const [juste, apres, session] = await p.js(`(async () => {
      const vrai = window.setTimeout; window.setTimeout = (f, ms, ...a) => vrai(f, ms === 60000 ? 500 : ms, ...a)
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
  'Recherche : l’ordinateur d’un ami, les titres fermés, les réglages absents, une Entrée tapée aussitôt': async () => {
    await p.js(`window.faits = []
      const titre = (id, name) => ({ id, name, game: true, source: 'steam', source_text: 'Steam', image: null, favourite: false, when: '', drawn: { initials: 'T', tint: 0, from: '#4A3FA8', to: '#231C5E' } })
      const vue = (can_launch, ...titles) => ({ shelf: 'ready', heading: '', can_launch, resume: null, note: null, sources: [], titles })
      rep.mic_settings = { devices: [], device: null, voice: false }
      rep.share_watch_words = { action: 'Regarder', title: '' }
      rep.titles_view = ({ id }) => ({ libre: vue(true, titre('1', 'Valrouge')), prete: vue(true, titre('2', 'Brumes')), invite: vue(false, titre('3', 'Cendrelune')) })[id] ?? null
      window.ordi = (id, name, plus = {}) => ({ id, name, os: 'Windows 11', online: true, info: null, wake: [], settings: {}, lend: null, ...plus })
      window.liste = [ordi('libre', 'Atelier'), ordi('prete', 'Salon', { lend: { name: 'Sam', state: 'lent' } }), ordi('invite', 'Grenier'), ordi('vu', 'Bureau', { account: { rights: ['view'] } }), ordi('mac', 'Studio', { os: 'macOS 26' }), ordi('dort', 'Cave', { online: false })]
      window.recherche = essai.pose('Palette', { open: false, computers: liste, friends: [{ id: 'a', owner: 'Camille', computer: 'TOUR-BLEUE', login: 'x', state: 'free', slot: null }, { id: 'b', owner: 'Nadia', computer: 'PC-NADIA', login: 'x', state: 'lent', slot: null }], sessions: [], selected: liste[0], consoles: [], listOf: () => 'Chez vous', consoleState: () => '', from: () => null, onclose() {}, onpick: (c) => faits.push([c.do, c.id ?? c.at, c.act ?? c.borrow ?? ''].join(' ')) })
      recherche.open = true; 0`)
    assert.ok(await attends(`document.querySelector('.palette [role=option]')`))
    const tape = async (q, attente = 620) => (await p.js(`{ const i = document.querySelector('.palette input'); i.value = ${JSON.stringify(q)}; i.dispatchEvent(new Event('input', { bubbles: true })); window.faits.length = 0 }`), await pause(attente))
    const lignes = () => p.js(`[...document.querySelectorAll('.palette [role=option]')].map((o) => [...o.querySelectorAll('b, small, .v')].map((x) => x.textContent.replace('↵', '')).join(' | ')).join('\\n')`)
    const entree = async () => (await p.js(`document.querySelector('.palette input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); faits.join()`))

    // L'ordinateur d'un ami : par son propriétaire ou par la machine, avec les droits de sa tuile.
    for (const q of ['camille', 'tour-bl']) {
      await tape(q)
      assert.match(await lignes(), /^Ordinateur de Camille \| [^|]+ \| Emprunter/, q)
      assert.equal(await entree(), 'friend a true')
    }
    await tape('nadia')
    assert.match(await lignes(), /^Ordinateur de Nadia \| [^|]+ \| Ouvrir/)
    assert.equal(await entree(), 'friend b false', 'prêté à quelqu’un d’autre : il se montre')

    // Un titre fermé se voit avec sa raison, sans s'ouvrir, et la raison se lit à voix haute.
    await tape('brumes')
    assert.equal(await lignes(), 'Brumes | Salon · Reprenez l’ordinateur pour ouvrir un titre.')
    assert.equal(await entree(), '')
    assert.equal(await p.js(`document.querySelector('.palette [role=option]').click(); faits.join()`), '')
    assert.equal(await p.js(`document.querySelector('.palette [role=option]').ariaDisabled`), 'true')
    assert.match(await p.js(`document.querySelector('.palette [role=status]').textContent`), /Reprenez l’ordinateur/)
    // Passer à une autre ligne tait la raison de la précédente.
    await tape('e')
    await p.js(`recherche.computers = liste.filter((c) => c.id === 'prete' || c.id === 'invite'); 0`)
    await tape('re')
    const dit = () => p.js(`document.querySelector('.palette [role=status]').textContent`)
    const fermes = await p.js(`[...document.querySelectorAll('.palette [role=option]')].map((o) => o.ariaDisabled === 'true')`)
    const i = fermes.indexOf(true)
    assert.ok(i >= 0 && fermes.length > 1)
    for (let n = 0; n < i; n++) await p.js(`document.querySelector('.palette input').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true })); 0`)
    await entree()
    await pause(50)
    assert.match(await dit(), /titre|apps/)
    await p.js(`document.querySelector('.palette input').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true })); 0`)
    await pause(50)
    assert.match(await dit(), /résultat|réponse/)
    await p.js(`recherche.computers = liste; 0`)
    await tape('cendre')
    assert.equal(await lignes(), 'Cendrelune | Grenier vous montre ses jeux et ses apps.')
    assert.equal(await entree(), '')
    await tape('valrouge')
    assert.match(await lignes(), /^Valrouge \| Atelier · Steam \| /)
    assert.equal(await entree(), 'title libre ')

    // Un ordinateur : ce que fait le bouton de sa page.
    for (const [q, fait] of [['atelier', 'connect'], ['salon', 'see'], ['bureau', 'watch'], ['cave', 'wake']]) {
      await tape(q)
      assert.match(await entree(), new RegExp(`^computer \\S+ ${fait}$`), q)
    }
    await p.js(`recherche.sessions = ['libre']; 0`)
    await tape('atelier')
    assert.equal(await entree(), 'computer libre show')

    // Les réglages que l'ordinateur choisi n'a pas : la même règle que sa page.
    const libelle = (r) => p.js(`essai.reglage(${JSON.stringify(r)})`)
    const trouve = async (r) => (await tape(await libelle(r)), (await lignes()).split('\n').some((l) => l.startsWith(`${NOMS[r]} | `) && /\| (Atelier|Studio|Cave) · /.test(l)))
    const NOMS = {}
    for (const r of ['inactif', 'canal', 'relance', 'gamma', 'cmd', 'micro', 'demarrer', 'eveille', 'enreg', 'codec']) NOMS[r] = await libelle(r)
    assert.deepEqual([await trouve('codec'), await trouve('gamma'), await trouve('cmd'), await trouve('micro'), await trouve('demarrer'), await trouve('enreg')], [true, true, false, false, true, true])
    await p.js(`recherche.selected = liste[4]; 0`)
    assert.deepEqual([await trouve('gamma'), await trouve('cmd')], [false, true], 'un Mac')
    // Sa Station a répondu : ce qu'elle ne connaît pas ne se propose plus.
    assert.deepEqual([await trouve('inactif'), await trouve('canal'), await trouve('relance')], [true, true, true], 'pas encore lu')
    // Éteint, il ne dit rien de ses droits : ce que l'on savait reste.
    await p.js(`rep.computer_rights = { kind: '', text: '', restart: false, update: false, startup_off: '' }; void new essai.StationSettings('dort').read(); recherche.selected = liste[5]; recherche.open = false; 0`)
    await pause(400)
    await p.js(`recherche.open = true; 0`)
    assert.ok(await attends(`document.querySelector('.palette [role=option]')`))
    assert.ok(await trouve('relance'), 'éteint')
    await p.js(`rep.computer_rights = { kind: 'not_trusted', text: '', restart: false, update: false, startup_off: '' }; const s = new essai.StationSettings('dort'); s.keep({ awake: { session: true } }); void s.read(); recherche.selected = liste[5]; recherche.open = false; 0`)
    await pause(400)
    await p.js(`recherche.open = true; 0`)
    assert.ok(await attends(`document.querySelector('.palette [role=option]')`))
    assert.deepEqual([await trouve('eveille'), await trouve('demarrer'), await trouve('enreg'), await trouve('codec')], [true, false, false, true])
    assert.deepEqual([await trouve('inactif'), await trouve('canal'), await trouve('relance')], [false, false, false])

    // Entrée dans la demi-seconde : elle attend, puis ouvre ; d'autres lettres l'annulent.
    await tape('nadia', 30)
    assert.equal(await entree(), '')
    await pause(700)
    assert.equal(await p.js('faits.join()'), 'friend b false')
    await tape('camille', 30)
    await entree()
    await tape('camill', 700)
    assert.equal(await p.js('faits.join()'), '')
    // L'action de la ligne change pendant l'attente : l'Entrée est annulée, et la demi-seconde repart, à la souris aussi.
    const etat = (s) => p.js(`recherche.friends = recherche.friends.map((f) => (f.id === 'a' ? { ...f, state: '${s}' } : f)); 0`)
    await tape('nadia')
    await tape('camille', 30)
    await entree()
    await etat('busy')
    await pause(700)
    assert.equal(await p.js('faits.join()'), '', 'l’ordinateur est occupé entre-temps : rien ne se demande')
    assert.match(await lignes(), /\| Demander à Camille$/)
    await etat('free')
    assert.equal(await p.js(`(async () => { await new Promise((ok) => setTimeout(ok, 50)); document.querySelector('.palette [role=option]').click(); return faits.join() })()`), '')
    await pause(600)
    assert.equal(await entree(), 'friend a true', 'puis elle répond de nouveau')
    await p.js('essai.retire(); 0')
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

  'Écran en plus : un appui déjà parti ne répond pas, et une seule réponse part': async () => {
    await fige()
    await p.js(`window.dites = []; window.demande = essai.pose('NearAsk', { ask: { id: '1', computer: 'a', name: 'Atelier', screen: true, place: 'left', title: 'Atelier veut utiliser cet écran', text: 'À gauche des siens.', origin: 'Demande faite sur l’ordinateur.', until: Date.now() + 60000, adds: false, never: 'Ne plus demander' }, gone: false, onanswer: (x) => dites.push(x), onexpire: () => dites.push('expirée'), onclose: () => dites.push('fermée') }); 0`)
    assert.ok(await attends(`document.querySelector('.near-ask .acts button')`))
    await passe(499)
    await p.js(`document.querySelector('.near-ask .acts button').click()`)
    assert.equal(await p.js('dites.join()'), '', 'trop tôt')
    assert.match(await texte(), /Sans réponse, la demande est refusée dans (60|59)\ss\./)
    await passe(1)
    await p.js(`for (const b of document.querySelectorAll('.near-ask .acts button')) b.click()`)
    await pause(600)
    assert.equal(await p.js('dites.join()'), 'once,fermée')
  },
  'Écran en plus : Échap refuse, et une demande retirée part sans réponse': async () => {
    const pose = () => p.js(`window.dites = []; window.demande = essai.pose('NearAsk', { ask: { id: '1', computer: 'a', name: 'Atelier', screen: true, place: 'right', title: 'T', text: 'x', origin: 'y', until: Date.now() + 60000, adds: false, never: 'Ne plus demander' }, gone: false, onanswer: (x) => dites.push(x), onexpire: () => dites.push('expirée'), onclose: () => dites.push('fermée') }); 0`)
    await pose()
    await pause(700)
    await p.js(`document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`)
    await pause(600)
    assert.equal(await p.js('dites.join()'), 'no,fermée')
    await pose()
    await pause(700)
    await p.js('demande.gone = true')
    await pause(600)
    assert.equal(await p.js('dites.join()'), 'fermée')
  },
  'Se proposer comme écran : un ordinateur éteint ne se choisit pas, le côté se retient': async () => {
    const pose = () => p.js(`window.choix = []; essai.pose('UseAsDisplay', { computers: [{ id: 'e', name: 'Grenier', tint: 'spectre', online: false }, { id: 'a', name: 'Atelier', tint: 'spectre', online: true }, { id: 'b', name: 'Salon', tint: 'glacier', online: true }], chosen: 'e', onpick: (id, place) => choix.push(id, place), onclose: () => {} }); 0`)
    await p.js('localStorage.removeItem("kybernow.near.place")')
    await pose()
    await pause(500)
    assert.equal(await p.js(`document.querySelector('.near-offer [aria-checked=true]').dataset.id`), 'a')
    await p.js(`document.querySelector('.near-offer [aria-checked=true]').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true, cancelable: true }))`)
    assert.equal(await p.js(`document.activeElement.dataset.id`), 'b', 'les flèches sautent l’ordinateur éteint')
    await p.js(`document.querySelector('.near-offer .side [role=radio]').click()`)
    await bouton('Ajouter cet écran')
    assert.equal(await p.js('choix.join()'), 'b,left')
    await pose()
    await pause(500)
    assert.equal(await p.js(`document.querySelector('.near-offer .side [role=radio]').ariaChecked`), 'true')
  },
  'Pendant qu’il est un écran : « Arrêter » s’efface, revient d’un geste et reste sous le pointeur': async () => {
    await p.js(`window.places = []; window.dort = 0; window.fin = 0; window.barre = essai.pose('AsDisplay', { text: 'Écran de droite d’Atelier', stop: 'Arrêter', leaving: false, stirred: 0, onstop: () => fin++, onrect: (r) => places.push(r ? Math.round(r.top) : null), onidle: () => dort++ }); 0`)
    await pause(600)
    assert.equal(await p.js('places.at(-1)'), 22)
    await pause(4600)
    assert.deepEqual(await p.js('[places.at(-1), dort]'), [null, 1], 'plus rien au-dessus de l’image')
    await fige()
    await p.js('barre.stirred++')
    await pause(60)
    await passe(499)
    await p.js(`document.querySelector('.as-display button').click()`)
    assert.equal(await p.js('fin'), 0, 'un clic déjà parti n’arrête rien')
    await pause(400)
    await passe(2)
    assert.equal(await p.js('places.at(-1)'), 22)
    await p.js(`document.querySelector('.as-display').dispatchEvent(new PointerEvent('pointerenter'))`)
    await pause(4800)
    assert.equal(await p.js('dort'), 1, 'le pointeur est dessus')
    await p.js(`document.querySelector('.as-display button').click(); barre.leaving = true`)
    await pause(200)
    assert.equal(await p.js('fin'), 1)
    assert.ok(!(await p.js(`!!document.querySelector('.as-display button')`)), 'l’ordinateur y met fin : plus rien à arrêter')
  },
  'Accueil : une demande d’écran attend la fin d’une saisie, d’une question, et que l’on ait fini de se proposer': async () => {
    await accueil()
    const vue = `!!document.querySelector('.near-ask')`
    // On tape l'adresse d'un ordinateur.
    await p.js(`nouvelle('action-ready', null)`)
    assert.ok(await attends(`[...document.querySelectorAll('button b')].find((b) => /Entrer une adresse/.test(b.textContent))`), 'page « Ajouter »')
    await p.js(`[...document.querySelectorAll('button b')].find((b) => /Entrer une adresse/.test(b.textContent)).closest('button').click()`)
    await tape('form input', '10.0.0')
    await p.js(`document.querySelector('form input').focus(); demande('d1')`)
    await pause(700)
    assert.equal(await p.js(vue), false, 'par-dessus une saisie')
    assert.equal(await p.js(`document.querySelector('form input').value`), '10.0.0')
    await echap()
    await fige()
    await echap()
    assert.ok(await attends(vue), 'la saisie finie, elle se montre')
    // Sa demi-seconde compte à partir de là, pas de son arrivée ; et Entrée n'accorde jamais pour toujours.
    const entree = () => p.js(`document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))`)
    await p.js(`window.reponses = []; rep.near_answer = (a) => void reponses.push([a.ask, a.answer]); 0`)
    await passe(499)
    await entree()
    assert.deepEqual(await p.js('reponses'), [], 'trop tôt')
    await passe(1)
    await entree()
    assert.deepEqual(await p.js('reponses'), [['d1', 'once']])
    // On se propose : ni fermé, ni recouvert. Une autre demande prend la suite, une fois la place libre.
    await p.js(`nouvelle('near', { ask: null, computers: ['a'], waits: null })`)
    await pause(600)
    assert.ok(await attends(`document.querySelector('.plus button')`))
    await p.js(`document.querySelector('.plus button').click()`)
    await pause(500)
    await p.js(`[...document.querySelectorAll('.plus-menu [role=menuitem]')].at(-1).click()`)
    assert.ok(await attends(`document.querySelector('.near-offer')`), 'se proposer')
    await p.js(`demande('d2')`)
    await pause(700)
    assert.deepEqual(await p.js(`[${vue}, !!document.querySelector('.near-offer')]`), [false, true])
    await p.js(`[...document.querySelectorAll('.near-offer .acts button')].at(-1).click()`)
    assert.ok(await attends(vue))
    // Retirée avant d'avoir pu se montrer : rien.
    await p.js(`nouvelle('near', { ask: null, computers: ['a'], waits: null })`)
    await pause(700)
    assert.equal(await p.js(vue), false)
  },
  'Accueil : l’attente d’un écran se voit dès l’appui, et « Annuler » ne répond pas pendant une demi-seconde': async () => {
    await accueil()
    const annule = `[...document.querySelectorAll('.say button')].find((b) => b.textContent.trim() === 'Annuler')`
    const partis = () => p.js(`appels.filter((x) => x === 'near_cancel').length`)
    await fige()
    await p.js(`nouvelle('near', { ask: null, computers: ['a'], waits: 'Atelier', rank: 1 })`)
    assert.ok(await attends(annule))
    assert.match(await p.js(`document.querySelector('.say').innerText`), /Atelier · Préparation de l’écran/)
    await passe(499)
    await p.js(`${annule}.click()`)
    assert.equal(await partis(), 0, 'un clic déjà parti')
    await passe(1)
    await p.js(`demande('d3', 'Salon', 'Atelier')`)
    await pause(500)
    assert.equal(await p.js(`!!document.querySelector('.near-ask')`), false, 'une demande attend aussi la fin de l’attente')
    await p.js(`${annule}.click()`)
    assert.equal(await partis(), 1)
    // Un autre prend la suite, sous le même « Annuler » : le second appui n'est pas pour lui. Le même ordinateur non plus.
    let n = 1
    for (const suivant of ['Salon', 'Salon']) {
      await p.js(`nouvelle('near', { ask: null, computers: ['a'], waits: '${suivant}', rank: ${++n} })`)
      await pause(100)
      await p.js(`${annule}.click()`)
      assert.equal(await partis(), n - 1, 'un double appui n’annule pas la suivante')
      await passe(500)
      await p.js(`${annule}.click()`)
      assert.equal(await partis(), n)
    }
  },
  'Accueil : ce qui échoue pour un ordinateur n’efface pas l’écran d’un autre, et une saisie se retrouve': async () => {
    await accueil()
    const etapes = `document.querySelector('.ui')?.innerText.includes('Préparation de l’écran')`
    const ouvre = (ask) => p.js(`nouvelle('near-open', { id: 'near', ask: '${ask}', computer: 'a', name: 'Atelier', place: 'right' })`)
    await p.js(`nouvelle('action-ready', null)`)
    assert.ok(await attends(`[...document.querySelectorAll('button b')].find((b) => /Entrer une adresse/.test(b.textContent))`))
    await p.js(`[...document.querySelectorAll('button b')].find((b) => /Entrer une adresse/.test(b.textContent)).closest('button').click()`)
    await tape('form input', '10.0.0')
    await ouvre('b1')
    assert.ok(await attends(etapes), 'les étapes')
    assert.equal(await p.js(`document.querySelector('form input').getClientRects().length`), 0, 'la page attend dessous')
    await echap()
    await ouvre('b1')
    await p.js(`nouvelle('near-failed', { id: 'near', ask: 'a1', text: 'Atelier n’a pas pu être utilisé.' })`)
    await pause(500)
    assert.ok(await p.js(etapes), 'l’écran de l’autre continue')
    assert.match(await texte(), /n’a pas pu être utilisé/, 'et cela se dit')
    await p.js(`nouvelle('near-failed', { id: 'near', ask: 'b1', text: null })`)
    assert.ok(await attends(`document.querySelector('form input')?.getClientRects().length`), 'la saisie revient')
    assert.equal(await p.js(`document.querySelector('form input').value`), '10.0.0')
  },
  'Accueil : un écran accepté ne reste pas caché derrière les réglages où l’on tape': async () => {
    await accueil()
    await p.js(`rep.take_action = { kind: 'app', check: false }; nouvelle('action-ready', null)`)
    const champ = `[...document.querySelectorAll('input')].find((i) => !['checkbox', 'radio', 'range'].includes(i.type) && i.getClientRects().length)`
    assert.ok(await attends(champ), 'le champ de recherche des réglages')
    await p.js(`${champ}.focus()`)
    assert.ok(await p.js(`document.querySelector('.kn.away') !== null`))
    await p.js(`window.champ = ${champ}; nouvelle('near-open', { id: 'near', ask: 'r', computer: 'a', name: 'Atelier', place: 'right' })`)
    assert.ok(await attends(`document.querySelector('.ui')?.innerText.includes('Préparation de l’écran') && !document.querySelector('.kn.away')`), 'les étapes se voient')
    assert.equal(await p.js('champ.getClientRects().length'), 0)
    await p.js(`nouvelle('near-failed', { id: 'near', ask: 'r', text: null })`)
    assert.ok(await attends('champ.isConnected && champ.getClientRects().length'), 'les réglages reviennent tels quels')
    // Le champ disparaît avec le clavier : on ne saisit plus, une demande peut se montrer.
    await p.js(`champ.focus(); champ.remove(); demande('d9')`)
    assert.ok(await attends(`document.querySelector('.near-ask')`), 'le champ parti, elle se montre')
  },
  'Accueil : un autre appareil est en session, « Reprendre ici » attend son accord et s’annule': async () => {
    await accueil()
    const la = (x) => p.js(`nouvelle('near', { ask: null, computers: ['a'], waits: null, there: ${x} })`)
    const partis = (c) => p.js(`appels.filter((x) => x === '${c}').length`)
    await la(`[{ id: 'a', line: 'En session sur iPad', bring: 'Reprendre ici', waiting: false }]`)
    assert.ok(await attends(nomme('Reprendre ici')))
    assert.match(await texte(), /Atelier[^]*En session sur iPad[^]*Reprendre ici[^]*Reprendre la main/)
    assert.ok(!(await p.js(`!!(${nomme('Se connecter')})`)))
    await pause(600)
    await bouton('Reprendre ici')
    assert.equal(await partis('near_bring'), 1)
    await fige()
    await la(`[{ id: 'a', line: 'Demande envoyée à iPad', bring: 'Reprendre ici', waiting: true }]`)
    assert.ok(await attends(nomme('Annuler')))
    await passe(499)
    await p.js(`${nomme('Annuler')}.click()`)
    assert.equal(await partis('near_unbring'), 0, 'un double appui ne défait pas le premier')
    await passe(1)
    await p.js(`${nomme('Annuler')}.click()`)
    assert.equal(await partis('near_unbring'), 1)
    // Plus personne là-bas : l'accueil redevient lui-même, et l'appui pour « Reprendre ici » n'y connecte pas.
    await la('[]')
    assert.ok(await attends(nomme('Se connecter')))
    await passe(499)
    await p.js(`${nomme('Se connecter')}.click()`)
    assert.equal(await partis('connect'), 0, 'un appui déjà parti')
    await p.js(`rep.near_bring = () => Promise.reject('Déverrouillez Atelier d’abord, puis recommencez.')`)
    await la(`[{ id: 'a', line: '', bring: 'Reprendre ici', waiting: false }]`)
    await passe(500)
    await bouton('Reprendre ici')
    assert.match(await texte(), /Déverrouillez Atelier/)
  },
  'Accueil : la session d’un autre appareil vient comme une connexion ordinaire, ou dit pourquoi elle ne vient pas': async () => {
    await accueil()
    const ouvre = () => p.js(`nouvelle('near-open', { id: 'a', ask: 's', computer: 'a', name: 'Atelier', place: 'right', moves: true })`)
    await ouvre()
    assert.ok(await attends(`document.querySelector('.ui')?.innerText.includes('Préparation de l’écran')`), 'les étapes')
    await p.js(`nouvelle('session-status', { id: 'a', phase: 'first_images', detail: null })`)
    await p.js(`nouvelle('near-failed', { id: 'near', ask: 's', computer: 'a', text: null, aside: { to: null, title: 'La session n’est pas passée ici', text: 'Cet appareil ne lit pas l’image en cours.' } })`)
    assert.ok(await attends(`document.body.innerText.includes('La session n’est pas passée ici')`))
    assert.match(await texte(), /ne lit pas l’image[^]*Reprendre la main/)
    assert.doesNotMatch(await texte(), /La session s’est arrêtée|Réessayer/)
    await pause(600)
    await bouton('Reprendre la main')
    assert.ok(await p.js(`appels.includes('connect')`))
    // Commencée, puis jamais venue : la même page.
    await accueil()
    await ouvre()
    await pause(300)
    await p.js(`nouvelle('session-ended', { id: 'a', summary: { error: 'x', requested: false }, aside: { to: null, title: 'La session n’est pas passée ici', text: 'L’image d’Atelier n’est pas arrivée.' } })`)
    assert.ok(await attends(`document.body.innerText.includes('La session n’est pas passée ici')`))
  },
  'Accueil : la session continue sur un autre appareil, sans panne ni boucle, et une demande s’y voit': async () => {
    await accueil()
    const la = (x, ask = 'null') => p.js(`nouvelle('near', { ask: ${ask}, computers: ['a'], waits: null, there: ${x} })`)
    const iPad = `[{ id: 'a', line: 'En session sur iPad', bring: 'Reprendre ici', waiting: false }]`
    await p.js(`nouvelle('near-open', { id: 'a', ask: 's', computer: 'a', name: 'Atelier', place: 'right', moves: true })`)
    await pause(300)
    await la(iPad)
    await p.js(`nouvelle('session-ended', { id: 'a', summary: { error: null, requested: false }, aside: { to: 'iPad', title: 'La session continue sur iPad', text: 'Tout est resté ouvert sur Atelier.' } })`)
    assert.ok(await attends(`document.body.innerText.includes('La session continue sur iPad')`))
    assert.match(await texte(), /Tout est resté ouvert sur Atelier[^]*Reprendre ici/)
    assert.doesNotMatch(await texte(), /s’est arrêtée|a pris la main/)
    const avant = await p.js('appels.length')
    await pause(1500)
    assert.ok((await p.js('appels.length')) - avant < 3, 'la page attend, sans rien redemander')
    // L'autre ne répond plus : il n'y a qu'à reprendre la main. Il revient : le bouton aussi.
    await fige()
    await la('[]')
    assert.ok(await attends(nomme('Reprendre la main')))
    await passe(499)
    await p.js(`${nomme('Reprendre la main')}.click()`)
    assert.ok(!(await p.js(`appels.includes('connect')`)), 'le bouton a changé de sens sous le doigt')
    // Chez un troisième appareil : son nom suit.
    await la(`[{ id: 'a', name: 'Salon', line: 'En session sur Salon', bring: 'Reprendre ici', waiting: false }]`)
    assert.ok(await attends(`document.body.innerText.includes('La session continue sur Salon')`))
    await la(iPad, `{ id: 'd', computer: 'a', name: 'Atelier', screen: false, place: 'right', title: 'Continuer la session ici ?', text: 'Atelier s’affiche sur iPad.', origin: 'Demande envoyée depuis iPad.', until: Date.now() + 60000, adds: false, bring: false, stops: ['Le partage en cours s’arrêtera.'], never: 'Ne plus demander' }`)
    assert.ok(await attends(`document.querySelector('.near-ask')`), 'une demande se voit sur cette page')
    assert.match(await p.js(`document.querySelector('.near-ask').innerText`), /Continuer la session ici \?[^]*Le partage en cours s’arrêtera\./)
    await la(iPad)
    await pause(700)
    await passe(500)
    await bouton('Reprendre ici')
    assert.ok(await p.js(`appels.includes('near_bring')`))
  },
  'Accueil : un autre appareil a pris la main, et la page de fin le dit en toutes lettres': async () => {
    await accueil()
    await p.js(`nouvelle('near-open', { id: 'a', ask: 's', computer: 'a', name: 'Atelier', place: 'right', moves: true })`)
    await pause(300)
    await p.js(`nouvelle('session-shown', 'a')`)
    await pause(300)
    await p.js(`nouvelle('session-ended', { id: 'a', summary: { error: null, requested: false } })`)
    assert.ok(await attends(`/autre appareil a pris la main/.test(document.body.innerText)`), await texte())
  },
  'Session : continuer sur un autre appareil, et la rendre à celui qui la demande': async () => {
    const NEAR = `{ passes: true, devices: [{ id: 'i', name: 'iPad', kind: 'tablet', busy: false }, { id: 's', name: 'Salon', kind: 'tv', busy: true }], going: null, takes: null, help: 'Votre session passe sur un autre appareil.', nobody: 'Ouvrez KyberNow Link sur l’appareil où continuer.', busy: 'Déjà occupé' }`
    await p.js(`window.avis = []; window.partis = []; for (const c of ['near_send', 'near_stay', 'near_answer', 'near_look']) rep[c] = (a) => void partis.push([c, a]);
      window.desk = essai.desk(); desk.deck = { isOpen: () => true, current: () => 'computer', notify: (n) => avis.push(n), endNotice: () => avis.push(null), closeBar() {}, openBar() {}, show() {}, pad() {} };
      desk.start(); desk.id = 'a'; nouvelle('near-desk', { id: 'a', near: ${NEAR} }); window.vue = () => desk.facts.computer; 0`)
    assert.deepEqual(await p.js(`[vue().elsewhere.what ?? null, vue().elsewhere.devices.map((d) => d.busy ?? '').join('|')]`), [null, '|Déjà occupé'])
    await p.js(`window.panneau = essai.pose('SessionComputer', { name: 'Atelier', facts: vue(), sub: 'elsewhere', onsub() {}, ask: desk.ask, onclose() {} }); 0`)
    await pause(200)
    const vu = await texte()
    assert.match(vu, /Votre session passe sur un autre appareil\.[^]*iPad[^]*Salon[^]*Déjà occupé/)
    assert.doesNotMatch(vu, /fenêtre/i, 'une seule fenêtre ne passe pas')
    await p.js(`[...document.querySelectorAll('.ks-apps button')].find((b) => /Salon/.test(b.textContent)).click(); [...document.querySelectorAll('.ks-apps button')].find((b) => /iPad/.test(b.textContent)).click()`)
    assert.deepEqual(await p.js('partis'), [['near_send', { id: 'a', device: 'i' }]])
    await p.js(`nouvelle('near-desk', { id: 'a', near: { ...${NEAR}, going: { id: 'i', name: 'iPad', kind: 'tablet', busy: false } } }); panneau.facts = vue()`)
    await pause(500)
    await bouton('Annuler')
    assert.deepEqual((await p.js('partis')).at(-1), ['near_stay', { id: 'a', ask: null }])
    await p.js(`nouvelle('near-desk', { id: 'a', near: { ...${NEAR}, devices: [] } }); panneau.facts = vue()`)
    await pause(500)
    assert.match(await texte(), /Ouvrez KyberNow Link sur l’appareil où continuer/)
    // Il prend la suite : l'image reste ici, et la session aussi si l'on veut.
    await fige()
    const dit = (x) => p.js(`nouvelle('share-request', { id: 'a', panel: 'near', text: JSON.stringify(${x}) })`)
    await dit(`{ takes: 's', title: 'iPad prend la suite', text: 'La session reste ici jusqu’à sa première image.' }`)
    await passe(499)
    await p.js(`avis.at(-1).buttons[0].run()`)
    assert.equal((await p.js('partis')).length, 2, 'un clic déjà parti')
    await passe(1)
    await p.js(`avis.at(-1).buttons[0].run()`)
    assert.deepEqual((await p.js('partis')).at(-1), ['near_stay', { id: 'a', ask: 's' }])
    // Un autre la demande : trois réponses, la principale en dernier, et ce qui s'arrêtera.
    await dit(`{ id: 'q', bring: true, title: 'Continuer la session sur iPad ?', text: 'L’image passera.', stops: ['Le partage en cours s’arrêtera.'], once: 'Accepter une fois', always: 'Toujours accepter', until: Date.now() + 60000 }`)
    assert.deepEqual(await p.js(`avis.at(-1).buttons.map((b) => b.label + (b.primary ? '*' : ''))`), ['Refuser', 'Toujours accepter', 'Accepter une fois*'])
    assert.match(await p.js('avis.at(-1).text'), /Le partage en cours s’arrêtera/)
    await p.js(`avis.at(-1).buttons[1].run()`)
    assert.deepEqual((await p.js('partis')).at(-1), ['near_answer', { ask: 'q', answer: 'always' }])
    await p.js(`desk.looks(true); desk.looks(true); desk.looks(false)`)
    assert.deepEqual((await p.js('partis')).slice(-2).map((x) => x[1].on), [true, false])
  },
  'La liaison se coupe pendant que « Arrêter » s’efface : sa place reste à la question': async () => {
    await p.js(`window.places = []; window.dort = 0; essai.pose('AsDisplay', { text: 'Écran de droite d’Atelier', stop: 'Arrêter', leaving: false, stirred: 0, onstop() {}, onrect: (r) => places.push(r ? 'barre' : 'rien'), onidle: () => dort++ }); 0`)
    await pause(4230)
    await p.js(`essai.retire()`)
    await pause(700)
    assert.deepEqual(await p.js(`[places.at(-1), dort]`), ['barre', 0])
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
