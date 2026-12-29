// Ce que le panneau garantit, joué dans Chrome avec les vues du vrai code : node server/tray/panel/tests/comportement.mjs
import assert from 'node:assert/strict'
import { ouvreChrome } from '../../../../tests/maquettes/moteur/chrome.mjs'
import { serveur } from '../../view/vitrine/serveur.mjs'

const s = await serveur()
const chrome = await ouvreChrome({ gpu: false })
const view = (id) => structuredClone(s.vues[id].fr.view.panel)
let bad = 0

/** Une page neuve, et le panneau ouvert sur `page` dans l'état `panel`. */
async function panel(state, page) {
  const p = await chrome.page()
  await p.d('Page.addScriptToEvaluateOnNewDocument', { source: 'window.sent=[];window.ipc={postMessage:(t)=>sent.push(JSON.parse(t))}' })
  await p.va(`${s.url}index.html`)
  const js = (f, ...a) => p.js(`(${f})(...${JSON.stringify(a)})`)
  for (let i = 0; i < 100 && !(await js(() => !!window.kn)); i++) await wait(20)
  await js((texts, state, page) => { kn.boot({ texts, os: state.os, lang: 'fr', theme: 'dark' }); kn.state(state); kn.open({ page }) }, s.vues[Object.keys(s.vues)[0]].fr.texts, state, page)
  await wait(400)
  return { js, sent: (cmd) => js((cmd) => sent.filter((m) => m.cmd === cmd).length, cmd), state: (v) => js((v) => kn.state(v), v), title: () => js(() => document.querySelector('#surface h2')?.textContent) }
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
async function essai(name, run) {
  try {
    await run()
    console.log(`ok   ${name}`)
  } catch (e) {
    bad++
    console.log(`KO   ${name}\n     ${e.message}`)
  }
}

const quiet = view('win.station.repos')
const closed = { title: 'Partager', open: false, screens: null, why: null }

await essai('partage arrêté : les écrans sont redemandés, une seule fois', async () => {
  const open = { ...quiet, share: { title: 'Partage', open: true, code: null, text: '', away: null, people: [], buttons: [] } }
  const p = await panel(open, 'share')
  assert.equal(await p.sent('displays'), 0)
  await p.state({ ...quiet, share: closed })
  assert.equal(await p.sent('displays'), 1)
  await p.state({ ...quiet, share: closed, waiting: true })
  await p.state({ ...quiet, share: closed })
  assert.equal(await p.sent('displays'), 1)
})

await essai('pendant une mise à jour : on change de page, le reste est grisé et ne part pas', async () => {
  const p = await panel({ ...quiet, waiting: true, busy: true }, 'home')
  await p.js(() => [...document.querySelectorAll('.row')].find((b) => JSON.parse(b.dataset.cmd ?? '{}').page === 'station').click())
  await wait(500)
  assert.equal(await p.title(), quiet.station.title)
  const [held, all] = await p.js(() => { const b = [...document.querySelectorAll('[data-cmd]')].filter((x) => ['startup', 'checkUpdates'].includes(JSON.parse(x.dataset.cmd).cmd)); b.forEach((x) => x.click()); return [b.filter((x) => x.hasAttribute('aria-disabled')).length, b.length] })
  assert.ok(all > 0 && held === all, `${held} sur ${all}`)
  assert.equal((await p.sent('startup')) + (await p.sent('checkUpdates')), 0)
})

await essai('une demande brève ne grise rien', async () => {
  const p = await panel(quiet, 'station')
  await p.state({ ...quiet, waiting: true })
  assert.equal(await p.js(() => [...document.querySelectorAll('[data-cmd]')].filter((x) => JSON.parse(x.dataset.cmd).cmd === 'startup' && x.hasAttribute('aria-disabled')).length), 0)
  await wait(900)
  assert.equal(await p.js(() => [...document.querySelectorAll('[data-cmd]')].filter((x) => JSON.parse(x.dataset.cmd).cmd === 'startup' && x.hasAttribute('aria-disabled')).length), 1)
})

await essai('le décompte ne se lit pas chaque seconde', async () => {
  const state = structuredClone(quiet)
  state.home.head.countdown = { left: 90, text: 'Reprise dans {t}' }
  const p = await panel(state, 'home')
  assert.equal(await p.js(() => document.querySelector('[data-countdown]').closest('[aria-live]').getAttribute('aria-live')), 'off')
})

await essai('la session finie, « Mettre fin à la session ? » laisse la place à l’accueil', async () => {
  const live = view('win.station.session')
  const p = await panel(live, 'q.end')
  assert.equal(await p.title(), live.asks['q.end'].title)
  await p.state(quiet)
  assert.equal(await p.title(), quiet.home.head.title)
})

await essai('« Prêter » sans rien à prêter dit pourquoi', async () => {
  const p = await panel({ ...quiet, lend: { title: 'Prêter', why: 'Station arrêtée' } }, 'lend')
  assert.match(await p.js(() => document.getElementById('surface').innerText), /Station arrêtée/)
})

await chrome.ferme()
await s.ferme()
process.exit(bad ? 1 : 0)
