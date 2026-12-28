// node apps/cristal/tests/fidelite.mjs : les composants contre ceux des maquettes, dans Chrome, propriété par
// propriété, dans les deux thèmes et les deux teintes. Demande `npm ci --prefix apps/windows/ui` (le Svelte de l'app).
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { copieFigee, sers } from '../../../tests/maquettes/moteur/serveur.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'

// Un échantillon : ce que la maquette écrit, et où le trouver chez nous. `dans` : l'élément regardé.
const bouton = (texte) => `[...document.querySelectorAll('.kn button')].find((b) => b.textContent.trim() === ${JSON.stringify(texte)})`
const SONDES = [
  ['bouton principal', "bt('Se connecter','x','pr gr')", 'button', bouton('Se connecter')],
  ['grand bouton', "bt('Votre ordinateur','x','gr')", 'button', bouton('Votre ordinateur')],
  ['bouton', "bt('Annuler','x')", 'button', bouton('Annuler')],
  ['bouton nu', "bt('Ajouter','x','nu','plus')", 'button', bouton('Ajouter')],
  ['picto', "bt('Ajouter','x','nu','plus')", 'svg', bouton('Ajouter') + ".querySelector('svg')"],
  ['bouton impossible', "bt('Impossible','x').replace('<button','<button disabled')", 'button', bouton('Impossible')],
  ['groupe de choix', "choix('Teinte',['Spectre','Glacier'],+(TEINTE==='glacier'),'x')", '.choix', "document.querySelector('[aria-label=Teinte]')"],
  ['choix au repos', "choix('Thème',['Clair','Sombre','Système'],0,'x')", 'button:last-child', bouton('Système')],
  ['choix actif', "choix('Teinte',['Spectre','Glacier'],+(TEINTE==='glacier'),'x')", '[aria-checked=true]', "document.querySelector('[aria-label=Teinte] .kn-marker')", ['width', 'height', 'backgroundColor', 'boxShadow', 'borderRadius']],
  ['interrupteur', "inter('a',true,'x')", 'button', "document.querySelector('[role=switch]')"],
  ['fond allumé', "inter('a',true,'x')", 'button::before', "document.querySelector('[role=switch]')", null, '::before'],
  ['bouton allumé', "inter('a',true,'x')", 'i', "document.querySelector('[role=switch] i')"],
  ['voyant en ligne', "voyant('')", 'i', "document.querySelector('.dot.on')"],
  ['voyant en attente', "voyant('veille')", 'i', "document.querySelector('.dot.waiting')"],
  ['voyant éteint', "voyant('eteint')", 'i', "document.querySelector('.dot.off')"],
  ['voyant alerte', "voyant('alerte')", 'i', "document.querySelector('.dot.alert')"],
  ['nom de champ', "'<label class=champ style=width:200px><span>Nom</span><input></label>'", 'span', "document.querySelector('.field span')", ['fontSize', 'fontWeight', 'marginBottom', 'color', 'height']],
  ['champ', "'<label class=champ style=width:200px><span>Nom</span><input></label>'", 'input', "document.querySelector('.field input')", ['height', 'fontSize', 'fontFamily', 'padding', 'backgroundColor', 'boxShadow', 'borderRadius', 'color']],
  ['champ refusé', "'<label class=\"champ faux\"><span>Nom</span><input></label>'", 'input', "document.querySelector('.field.bad input')", ['height', 'boxShadow']],
  ['code', "tuiles('482 913')", '.code', "document.querySelector('.code')"],
  ['tuile de code', "tuiles('482 913')", 'i', "document.querySelector('.code i')"],
  ['titre', "'<h2 style=font-size:20px>Boutons</h2>'", 'h2', "document.querySelector('.kn h2')", ['fontSize', 'fontWeight', 'fontStretch', 'letterSpacing', 'lineHeight', 'color', 'fontFamily']],
]
const TOUT = ['width', 'height', 'paddingLeft', 'paddingRight', 'gap', 'fontFamily', 'fontSize', 'fontWeight', 'fontStretch', 'letterSpacing', 'lineHeight', 'color', 'backgroundColor', 'backgroundImage', 'boxShadow', 'borderRadius', 'borderColor', 'strokeWidth', 'transform']
// Le nom des familles et l'écriture des couleurs changent ; ce qu'on voit, non.
const LIS = `(e, props, pseudo) => { const s = getComputedStyle(e, pseudo), r = pseudo ? null : e.getBoundingClientRect(), c = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgb = (t) => t.replace(/(?:rgba?|color|oklab|oklch)\\((?:[^()]|\\([^()]*\\))*\\)/g, (x) => { c.clearRect(0, 0, 1, 1); c.fillStyle = x; c.fillRect(0, 0, 1, 1); return '#' + [...c.getImageData(0, 0, 1, 1).data].map((v) => v.toString(16).padStart(2, '0')).join('') });
  return Object.fromEntries(props.map((p) => [p, p === 'width' && r ? r.width.toFixed(1) : p === 'height' && r ? r.height.toFixed(1) : p === 'fontFamily' ? s[p].split(',')[0].replace(/["']/g, '') : rgb(s[p])])) }`

const maquettes = await sers(copieFigee().dossier, { maquettes: true })
const nous = await vite('apps/windows/ui')
const chrome = await ouvreChrome()
let ecarts = 0
let vus = 0
try {
  const [a, b] = await Promise.all([chrome.page(), chrome.page()])
  for (const p of [a, b]) await p.d('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false })
  await a.va(maquettes.url)
  for (const theme of ['clair', 'sombre'])
    for (const teinte of ['spectre', 'glacier']) {
      await b.va(`${nous.url}planche.html?theme=${theme === 'clair' ? 'light' : 'dark'}`)
      await b.js(`(async () => { for (let i = 0; i < 200 && !document.querySelector('.kn h2'); i++) await new Promise((r) => setTimeout(r, 25)); await document.fonts.ready; ${teinte === 'glacier' ? bouton('Glacier') + '.click();' : ''} await new Promise((r) => setTimeout(r, 30)); await Promise.all(document.getAnimations().map((x) => x.finished.catch(() => {}))) })()`)
      await a.js(`(async () => { await document.fonts.ready; document.documentElement.classList.toggle('sombre', ${theme === 'sombre'}); let z = document.querySelector('#essai'); if (!z) { z = document.createElement('div'); z.id = 'essai'; document.body.append(z) } z.dataset.teinte = '${teinte}'; z.className = '${theme === 'sombre' ? 'nuit' : ''}'; z.style.cssText = 'position:fixed;left:0;top:0;width:1200px;z-index:999' })()`)
      for (const [nom, ecrit, dedans, chez, props, pseudo] of SONDES) {
        const p = JSON.stringify(props ?? TOUT)
        const lui = await a.js(`(async () => { const z = document.querySelector('#essai'); const TEINTE = '${teinte}'; z.innerHTML = '<div style="display:inline-flex;align-items:center">' + (${ecrit}) + '</div>'; await new Promise((r) => setTimeout(r, 0)); return (${LIS})(z.querySelector(${JSON.stringify(dedans.replace('::before', ''))}), ${p}, ${JSON.stringify(pseudo ?? null)}) })()`)
        const moi = await b.js(`(${LIS})(${chez}, ${p}, ${JSON.stringify(pseudo ?? null)})`)
        vus++
        for (const k of Object.keys(lui)) {
          const x = parseFloat(lui[k])
          const y = parseFloat(moi[k])
          if (lui[k] === moi[k] || (['width', 'height'].includes(k) && Math.abs(x - y) <= 0.5)) continue
          ecarts++
          console.log(`${theme} ${teinte} · ${nom} · ${k} : maquette ${lui[k]}, ici ${moi[k]}`)
        }
      }
    }
} finally {
  await chrome.ferme()
  await nous.ferme()
  await maquettes.ferme()
}
console.log(ecarts ? `${ecarts} écart(s)` : `${vus} échantillons identiques aux maquettes`)
process.exit(ecarts ? 1 : 0)
