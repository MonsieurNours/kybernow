// node apps/windows/tests/installateur.mjs : ce que la fenêtre de l'installateur garantit quand quelque chose se passe mal
// ou à l'envers. Dans Chrome, face à un installateur imité. Demande `npm ci --prefix apps/windows/setup/ui`.
import assert from 'node:assert/strict'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'

const serveur = await vite('apps/windows/setup/ui')
const chrome = await ouvreChrome()
const p = await chrome.page()
await p.d('Emulation.setDeviceMetricsOverride', { width: 960, height: 660, deviceScaleFactor: 1, mobile: false })
await p.d('Emulation.setLocaleOverride', { locale: 'fr-FR' }).catch(() => {})
await p.d('Page.addScriptToEvaluateOnNewDocument', {
  source: `Object.defineProperty(navigator, 'language', { get: () => 'fr-FR' }); Object.defineProperty(navigator, 'languages', { get: () => ['fr-FR'] }); window.partis = []; window.ipc = { postMessage: (m) => partis.push(JSON.parse(m).cmd) }`,
})
const pause = (ms) => new Promise((r) => setTimeout(r, ms))
const attends = async (expr, quoi) => {
  for (let i = 0; i < 200; i++) {
    if (await p.js(`!!(${expr})`)) return
    await pause(50)
  }
  assert.fail(`${quoi} : jamais venu`)
}
const titre = () => p.js(`document.querySelector('main h1')?.textContent`)
const dit = (e) => p.js(`__knReceive(${JSON.stringify(e)}); 0`)
const ouvre = async (existing) => {
  await p.va(serveur.url)
  await attends(`window.__knReceive && partis.includes('runChecks') && document.querySelector('main h1')`, 'la fenêtre')
  await dit({ type: 'checksDone', arch: 'x64', existing, running: false, desktop: false, login: true, dir: 'C:\\K', drive: 'C:', free: 8e10, needed: 1e8 })
  await pause(100)
}
const clic = async (texte) => {
  const b = `[...document.querySelectorAll('main button')].find((x) => x.textContent.includes(${JSON.stringify(texte)}))`
  await attends(b, `« ${texte} »`)
  await p.js(`${b}.click(); 0`)
  await pause(100)
}

const essais = {
  'échec de la copie pendant la connexion au compte : la page du relais se ferme, l’échec reste': async () => {
    await ouvre(null)
    await clic('Installer')
    await clic('Connecter un compte')
    await p.js('partis.length = 0; 0')
    await dit({ type: 'failed', task: 'files', message: 'accès refusé' })
    await pause(100)
    assert.deepEqual(await p.js('partis'), ['accountViewHide'])
    assert.equal(await titre(), 'L’installation s’est arrêtée')
    // Le compte finit de se connecter après coup.
    await dit({ type: 'accountSignedIn', relay: '', name: 'Camille', email: '' })
    await pause(1100)
    assert.equal(await titre(), 'L’installation s’est arrêtée')
    assert.ok(!(await p.js(`partis.includes('launch')`)))
  },
  'version plus récente déjà là : dit, et gardée d’abord': async () => {
    await ouvre('99.1.0')
    assert.equal(await titre(), 'Votre version est plus récente')
    await clic('Garder la version 99.1')
    assert.ok(await p.js(`partis.includes('close') && !partis.includes('install')`))
  },
  'version plus ancienne : la mise à jour': async () => {
    await ouvre('0.9.8')
    assert.equal(await titre(), 'Une nouvelle version est disponible')
  },
}
let rates = 0
for (const [nom, essai] of Object.entries(essais)) {
  try {
    await essai()
    console.log('✔', nom)
  } catch (e) {
    rates++
    console.log('✖', nom, '\n  ', e.message)
  }
}
await chrome.ferme()
await serveur.ferme()
console.log(rates ? `${rates} essai(s) raté(s)` : 'tout passe')
process.exit(rates ? 1 : 0)
