// node apps/cristal/tests/fidelite.mjs : les composants contre ceux des maquettes, dans Chrome, propriété par
// propriété, dans les deux thèmes et les deux teintes. Demande `npm ci --prefix apps/windows/ui` (le Svelte de l'app).
import { readFileSync } from 'node:fs'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { copieFigee, sers } from '../../../tests/maquettes/moteur/serveur.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'

// Un échantillon : ce que la maquette écrit, et où le trouver chez nous. `dans` : l'élément regardé.
const bouton = (texte) => `[...document.querySelectorAll('.kn button')].find((b) => b.textContent.trim() === ${JSON.stringify(texte)})`
const LIGNE = ['height', 'paddingLeft', 'gap', 'borderRadius', 'fontWeight', 'fontSize', 'backgroundColor', 'color']
const MENU = "'<div class=sf-c style=position:relative;height:200px;width:300px><div class=\"sf menu\" role=menu><button class=sf-li>'+picto('plus')+'<span>Ajouter</span></button></div></div>'"
// Un échantillon : [nom, écriture de la maquette, élément, le nôtre, propriétés, pseudo-élément, états forcés].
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
  // Survol et focus : l'état est posé par le navigateur des deux côtés.
  ['bouton survolé', "bt('Annuler','x')", 'button', bouton('Annuler'), null, null, ['hover']],
  ['bouton principal survolé', "bt('Se connecter','x','pr gr')", 'button', bouton('Se connecter'), null, null, ['hover']],
  ['bouton principal appuyé', "bt('Se connecter','x','pr gr')", 'button', bouton('Se connecter'), null, null, ['hover', 'active']],
  ['bouton nu survolé', "bt('Ajouter','x','nu','plus')", 'button', bouton('Ajouter'), null, null, ['hover']],
  ['choix survolé', "choix('Thème',['Clair','Sombre','Système'],0,'x')", 'button:last-child', bouton('Système'), null, null, ['hover']],
  ['focus au clavier', "bt('Annuler','x')", 'button', bouton('Annuler'), ['outlineWidth', 'outlineStyle', 'outlineColor', 'outlineOffset'], null, ['focus', 'focus-visible']],
  ['focus d’un champ', "'<label class=champ style=width:200px><span>Nom</span><input></label>'", 'input', "document.querySelector('.field input')", ['outlineWidth', 'outlineStyle', 'outlineColor', 'outlineOffset'], null, ['focus', 'focus-visible']],
  ['choix impossible', `'<div class=rg>'+choix('Profil',['Jeu','Bureau','Max','Auto'],0,'x').replace(/(data-v="3")/,'aria-disabled="true" $1')+'</div>'`, 'button:last-child', "document.querySelector('[aria-label=Profil] .off')", ['color', 'cursor', 'textDecorationLine', 'textDecorationThickness', 'fontSize', 'height']],
  ['menu', MENU, '.sf', "document.querySelector('[role=menu]')", ['width', 'paddingLeft', 'paddingTop', 'backgroundColor', 'borderRadius', 'boxShadow', 'color']],
  ['ombre du menu', MENU, '.sf-c', "document.querySelector('.kn-layer.menus')", ['filter']],
  ['ligne de menu', MENU, '.sf-li', "document.querySelector('[role=menuitem]')", LIGNE],
  ['ligne de menu survolée', MENU, '.sf-li', "document.querySelector('[role=menuitem]')", LIGNE, null, ['hover']],
  ['ligne de menu au focus', MENU, '.sf-li', "document.querySelector('[role=menuitem]')", [...LIGNE, 'outlineWidth', 'outlineColor', 'outlineOffset'], null, ['focus', 'focus-visible']],
  ['picto de menu', MENU, '.sf-li .pic', "document.querySelector('[role=menuitem] svg')", ['width', 'height', 'color', 'strokeWidth']],
  ['voile', "'<div class=sf-v></div>'", '.sf-v', "document.querySelector('.veil:not(.clear)')", ['backgroundColor']],
  ['dialogue', "'<div class=\"sf dia\"></div>'", '.sf', "document.querySelector('[role=dialog]')", ['width', 'paddingLeft', 'paddingRight', 'paddingTop', 'paddingBottom', 'backgroundColor', 'borderRadius', 'boxShadow', 'color']],
  ['avis', "'<p class=sf-avis>'+picto('ok')+'<span>C’est noté</span></p>'", '.sf-avis', "document.querySelector('.say p')", ['height', 'paddingLeft', 'paddingRight', 'gap', 'bottom', 'backgroundColor', 'color', 'boxShadow', 'borderRadius', 'fontWeight', 'fontSize']],
  ['picto d’avis', "'<p class=sf-avis>'+picto('ok')+'<span>C’est noté</span></p>'", '.pic', "document.querySelector('.say svg')", ['color', 'width', 'height']],
  ['titre', "'<h2 style=font-size:20px>Boutons</h2>'", 'h2', "document.querySelector('.kn h2')", ['fontSize', 'fontWeight', 'fontStretch', 'letterSpacing', 'lineHeight', 'color', 'fontFamily']],
]
const TOUT = ['width', 'height', 'paddingLeft', 'paddingRight', 'gap', 'fontFamily', 'fontSize', 'fontWeight', 'fontStretch', 'letterSpacing', 'lineHeight', 'color', 'backgroundColor', 'backgroundImage', 'boxShadow', 'borderRadius', 'borderColor', 'strokeWidth', 'transform']
// Le nom des familles et l'écriture des couleurs changent ; ce qu'on voit, non.
const LIS = `(e, props, pseudo) => { if (!e) return { absent: 'oui' }; const s = getComputedStyle(e, pseudo), r = pseudo ? null : e.getBoundingClientRect(), c = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgb = (t) => t.replace(/(?:rgba?|color|oklab|oklch)\\((?:[^()]|\\([^()]*\\))*\\)/g, (x) => { c.clearRect(0, 0, 1, 1); c.fillStyle = x; c.fillRect(0, 0, 1, 1); return '#' + [...c.getImageData(0, 0, 1, 1).data].map((v) => v.toString(16).padStart(2, '0')).join('') });
  return Object.fromEntries(props.map((p) => [p, p === 'width' && r ? r.width.toFixed(1) : p === 'height' && r ? r.height.toFixed(1) : p === 'fontFamily' ? s[p].split(',')[0].replace(/["']/g, '') : rgb(s[p])])) }`

// La teinte des consoles n'est pas dans ce morceau de la maquette : ses valeurs, celles des jetons, sont vérifiées ici.
const RUBIS = JSON.parse(readFileSync(new URL('../../../brand/v3/source/jetons.json', import.meta.url), 'utf8')).tints.rubis

/** Pose un état (survol, focus) comme le ferait le navigateur, le temps d'une lecture. */
async function avec(p, trouve, etats, lis) {
  if (!etats?.length) return lis()
  await p.d('DOM.enable')
  await p.d('CSS.enable')
  await p.d('DOM.getDocument', { depth: 0 })
  const { result } = await p.d('Runtime.evaluate', { expression: trouve })
  const { nodeId } = await p.d('DOM.requestNode', { objectId: result.objectId })
  await p.d('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: etats })
  await p.js(`Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})))`)
  try {
    return await lis()
  } finally {
    await p.d('CSS.forcePseudoState', { nodeId, forcedPseudoClasses: [] })
    await p.js(`Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})))`)
  }
}

const maquettes = await sers(copieFigee().dossier, { maquettes: true })
const nous = await vite('apps/windows/ui')
const chrome = await ouvreChrome()
let ecarts = 0
let vus = 0
try {
  // Une paire de pages par thème : les deux avancent ensemble.
  await Promise.all(['clair', 'sombre'].map(async (theme) => {
  const [a, b] = await Promise.all([chrome.page(), chrome.page()])
  for (const p of [a, b]) await p.d('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false })
  await a.va(maquettes.url)
    for (const teinte of ['spectre', 'glacier']) {
      await b.va(`${nous.url}planche.html?theme=${theme === 'clair' ? 'light' : 'dark'}&fige`)
      await b.js(`(async () => { for (let i = 0; i < 200 && !document.querySelector('.kn h2'); i++) await new Promise((r) => setTimeout(r, 25)); await document.fonts.ready; ${teinte === 'glacier' ? bouton('Glacier') + '.click();' : ''} for (const x of ['Menu', 'Dialogue', 'Avis']) [...document.querySelectorAll('.kn button')].find((b) => b.textContent.trim() === x).click(); await new Promise((r) => setTimeout(r, 30)); await Promise.all(document.getAnimations().map((x) => x.finished.catch(() => {}))) })()`)
      await a.js(`(async () => { await document.fonts.ready; document.documentElement.classList.toggle('sombre', ${theme === 'sombre'}); let z = document.querySelector('#essai'); if (!z) { z = document.createElement('div'); z.id = 'essai'; document.body.append(z) } z.dataset.teinte = '${teinte}'; z.className = '${theme === 'sombre' ? 'nuit' : ''}'; z.style.cssText = 'position:fixed;left:0;top:0;width:1200px;z-index:999' })()`)
      for (const [nom, ecrit, dedans, chez, props, pseudo, etats] of SONDES) {
        const p = JSON.stringify(props ?? TOUT)
        await a.js(`(async () => { const z = document.querySelector('#essai'); const TEINTE = '${teinte}'; z.innerHTML = '<div style="display:inline-flex;align-items:center">' + (${ecrit}) + '</div>'; await new Promise((r) => setTimeout(r, 0)) })()`)
        const la = `document.querySelector('#essai').querySelector(${JSON.stringify(dedans.replace('::before', ''))})`
        const lui = await avec(a, la, etats, () => a.js(`(${LIS})(${la}, ${p}, ${JSON.stringify(pseudo ?? null)})`))
        const moi = await avec(b, chez, etats, () => b.js(`(${LIS})(${chez}, ${p}, ${JSON.stringify(pseudo ?? null)})`))
        vus++
        if (lui.absent || moi.absent) {
          ecarts++
          console.log(`${theme} ${teinte} · ${nom} : absent ${lui.absent ? 'de la maquette' : 'ici'}`)
          continue
        }
        for (const k of Object.keys(lui)) {
          const x = parseFloat(lui[k])
          const y = parseFloat(moi[k])
          if (lui[k] === moi[k] || (['width', 'height'].includes(k) && Math.abs(x - y) <= 0.5)) continue
          ecarts++
          console.log(`${theme} ${teinte} · ${nom} · ${k} : maquette ${lui[k]}, ici ${moi[k]}`)
        }
      }
      const rubis = await b.js(`(() => { document.querySelector('.kn').dataset.tint = 'rubis'; const s = getComputedStyle(document.querySelector('.kn')); return Object.fromEntries(['accent', 'fill', 'fill-hover', 'on-fill', 'sheath', 'beam'].map((k) => [k, s.getPropertyValue('--kn-' + k).trim()])) })()`)
      for (const [k, v] of Object.entries(rubis)) {
        const attendu = RUBIS[k.replace(/-(\w)/g, (_, c) => c.toUpperCase())][theme === 'clair' ? 'light' : 'dark']
        vus++
        if (v !== attendu) console.log(`${theme} · rubis · ${k} : jeton ${attendu}, ici ${v}`), ecarts++
      }
    }
  }))
} finally {
  await chrome.ferme()
  await nous.ferme()
  await maquettes.ferme()
}
console.log(ecarts ? `${ecarts} écart(s)` : `${vus} échantillons identiques aux maquettes`)
process.exit(ecarts ? 1 : 0)
