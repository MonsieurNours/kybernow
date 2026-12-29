// node server/installer/ui/tests/comportement.mjs : ce que la fenêtre de l'installateur garantit, joué dans Chrome sur
// la fausse installation (src/station/simulation.ts). Demande `npm ci --prefix server/installer/ui`.
import assert from 'node:assert/strict'
import { ouvreChrome } from '../../../../tests/maquettes/moteur/chrome.mjs'
import { vite } from '../../../../tests/maquettes/plateformes/web.mjs'

const serveur = await vite('server/installer/ui')
const chrome = await ouvreChrome()
const p = await chrome.page()
const { userAgent } = await p.d('Browser.getVersion').catch(() => ({ userAgent: '' }))
await p.d('Emulation.setUserAgentOverride', { userAgent, acceptLanguage: 'fr-FR' })
const pause = (ms) => new Promise((r) => setTimeout(r, ms))
const js = (f, ...a) => p.js(`(${f})(...${JSON.stringify(a)})`)
async function jusqua(f, quoi, ms = 20000, ...a) {
  for (let i = 0; i < ms / 50; i++) {
    const v = await js(f, ...a)
    if (v) return v
    await pause(50)
  }
  assert.fail(`${quoi} : jamais ; page : ${(await js(() => document.body.innerText)).slice(0, 300)}`)
}
const clique = (texte) =>
  jusqua((texte) => {
    const b = [...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(texte) && !b.disabled && b.getClientRects().length)
    b?.click()
    return !!b
  }, `bouton « ${texte} »`, 20000, texte)
const bouton = (texte) => js((texte) => [...document.querySelectorAll('.aside button')].find((b) => b.textContent.trim() === texte)?.disabled, texte)
const croix = () => js(() => document.querySelector('button.close').disabled)
const attend = () => js(() => document.body.innerText.includes('Admin enregistre votre mot de passe'))
/** Installe avec un mot de passe ; l'installation s'arrête, comme `scene` le demande. */
async function arrete(scene) {
  await p.va('about:blank')
  await p.va(`${serveur.url}?${scene}`)
  await clique('Installer')
  await clique('Avec un mot de passe')
  await jusqua(() => (document.querySelector('input[type=password]')?.focus(), document.activeElement?.type === 'password'), 'champ du mot de passe')
  await p.d('Input.insertText', { text: 'essai-de-la-fenetre' })
  await clique('Utiliser ce mot de passe')
  await jusqua(() => [...document.querySelectorAll('h1')].some((h) => h.textContent.includes('s’est arrêtée')), 'écran de l’échec')
}

let ko = 0
async function essai(nom, joue) {
  try {
    await joue()
    console.log(`ok   ${nom}`)
  } catch (e) {
    ko++
    console.log(`KO   ${nom}\n     ${e.message}`)
  }
}

await essai('arrêtée pendant qu’Admin enregistre le mot de passe : « Fermer » attend, et le dit', async () => {
  await arrete('echec=fin&lent=signal')
  assert.deepEqual([await bouton('Fermer'), await croix(), await attend()], [true, true, true])
  assert.equal(await bouton('Réessayer'), false, '« Réessayer » reste possible')
  await js(() => void window.dispatchEvent(new Event('admin-repond')))
  await jusqua(() => ![...document.querySelectorAll('.aside button')].find((b) => b.textContent.trim() === 'Fermer')?.disabled, '« Fermer » libéré')
  assert.deepEqual([await croix(), await attend()], [false, false])
})
await essai('arrêtée avant le démarrage d’Admin : « Fermer » marche tout de suite', async () => {
  await arrete('echec')
  assert.deepEqual([await bouton('Fermer'), await croix(), await attend()], [false, false, false])
})

await chrome.ferme?.()
await serveur.ferme?.()
process.exit(ko ? 1 : 0)
