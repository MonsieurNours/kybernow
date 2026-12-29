// node apps/cristal/tests/comportement.mjs : ce que les composants garantissent, joué dans Chrome avec de vrais clics et de
// vraies touches (Epreuve.svelte). Demande `npm ci --prefix apps/windows/ui`. `-- mot` : seulement les essais dont le nom le contient.
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { ouvreChrome } from '../../../tests/maquettes/moteur/chrome.mjs'
import { vite } from '../../../tests/maquettes/plateformes/web.mjs'

const depot = resolve(import.meta.dirname, '../../..')
const seul = process.argv.slice(2).find((a) => !a.startsWith('-'))
const serveur = await vite('apps/windows/ui')
const chrome = await ouvreChrome()
const TOUCHES = { Tab: 9, Escape: 27, Enter: 13, Home: 36, End: 35, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 }

const pause = (ms) => new Promise((r) => setTimeout(r, ms))

/** Les essais, joués dans une page à eux. */
function jeu(p) {
  const touche = async (key, shift = false) => {
    const e = { key, code: key, windowsVirtualKeyCode: TOUCHES[key], modifiers: shift ? 8 : 0 }
    await p.d('Input.dispatchKeyEvent', { type: 'keyDown', ...e, ...(key === 'Enter' ? { text: '\r' } : {}) })
    await p.d('Input.dispatchKeyEvent', { type: 'keyUp', ...e })
    await pause(20)
  }
  const souris = (type, x, y, plus = {}) => p.d('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...plus })
  const clique = async (x, y) => {
    await souris('mousePressed', x, y)
    await souris('mouseReleased', x, y)
    await pause(20)
  }
  const rect = (s) => p.js(`(() => { const r = document.querySelector(${JSON.stringify(s)}).getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, b: r.bottom, d: r.right } })()`)
  const presse = async (s) => {
    await p.js(`document.querySelector(${JSON.stringify(s)}).scrollIntoView({ block: 'center' })`)
    const r = await rect(s)
    await clique(r.x + r.w / 2, r.y + r.h / 2)
  }
  const actif = () => p.js('document.activeElement?.id || document.activeElement?.textContent.trim().slice(0, 30) || document.activeElement?.tagName')
  const calme = () => p.js('new Promise((r) => setTimeout(r, 30)).then(() => Promise.all(document.getAnimations().filter((a) => a.effect.getTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {})))).then(() => new Promise((r) => setTimeout(r, 60)))')
  const taille = (width, height = 800) => p.d('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
  const media = (features = []) => p.d('Emulation.setEmulatedMedia', { features })
  const neuve = async (theme = 'dark') => {
    await p.va(`${serveur.url}epreuve.html?theme=${theme}`)
    await p.js(`(async () => { for (let i = 0; i < 400 && !document.querySelector('.kn'); i++) await new Promise((r) => setTimeout(r, 25)); await document.fonts.ready })()`)
  }
  const css = (s, prop) => p.js(`getComputedStyle(document.querySelector(${JSON.stringify(s)})).getPropertyValue(${JSON.stringify(prop)})`)

  const essais = {
    '1. la tabulation atteint liste, texte et détail, jamais tabindex -1': async () => {
      await presse('#b-dialog')
      await calme()
      const vus = [await actif()]
      for (let i = 0; i < 9; i++) {
        await touche('Tab')
        vus.push(await actif())
      }
      assert.deepEqual(vus, ['d-un', 'd-liste', 'd-texte', 'd-dernier', 'd-long', 'd-dedans', 'd-ailleurs', 'd-fin', 'd-un', 'd-liste'])
      // Le dernier est une liste : oubliée de la tabulation, elle ne se verrait pas au milieu.
      await touche('Tab', true)
      await touche('Tab', true)
      assert.equal(await actif(), 'd-fin')
    },
    '2. dialogue, menu, feuille et avis restent dans la fenêtre d’une page longue, et défilent': async () => {
      for (const [ouvre, nom] of [['#b-dialog', 'dialogue'], ['#b-menu', 'menu'], ['#b-sheet', 'feuille']]) {
        await presse(ouvre)
        await calme()
        const r = await rect('.surface')
        assert.ok(r.h > 20 && r.y >= 0 && r.b <= 800 && r.x >= 0 && r.d <= 1280, `${nom} : ${JSON.stringify(r)}`)
        if (nom === 'feuille') assert.equal(r.b, 800)
        if (nom === 'menu') {
          const b = await rect('#b-menu')
          assert.ok(Math.abs(r.x - b.x) < 1 && (Math.abs(r.y - b.b - 8) < 1 || Math.abs(b.y - r.b - 8) < 1), 'menu à côté de sa commande')
        }
        await touche('Escape')
        await calme()
        assert.equal(await p.js("document.querySelectorAll('.surface').length"), 0)
      }
      await presse('#b-dialog')
      const vif = await rect('.surface')
      await clique(vif.x + vif.w - 40, vif.b - 30)
      assert.ok(await p.js("!!document.querySelector('.surface')"), 'un clic trop vif ferme le dialogue')
      await calme()
      await presse('#d-long')
      const h = await rect('.surface')
      assert.ok(h.h <= 760 && h.y >= 20 && h.b <= 780, JSON.stringify(h))
      assert.ok((await p.js("(() => { const s = document.querySelector('.surface'); s.scrollTop = 9999; return s.scrollTop })()")) > 1000, await p.js("document.querySelector('.surface').scrollHeight + ' ' + document.querySelector('.surface').innerHTML.length"))
      await p.js("epreuve.say('Bonjour')")
      await calme()
      const a = await rect('.say p')
      assert.ok(a.y > 600 && a.b <= 800, JSON.stringify(a))
      // L'avis laisse passer les clics : ce qu'il couvre répond. Rendu cliquable le temps de voir qui est devant.
      const dessus = () => p.js(`document.elementFromPoint(${a.x + 20}, ${a.y + 20})?.closest('.say') != null`)
      assert.equal(await dessus(), false, 'l’avis prend les clics')
      await p.js("document.querySelector('.say p').style.pointerEvents = 'auto'")
      assert.equal(await dessus(), true, 'l’avis est derrière le dialogue')
    },
    '3a. un clic sur le voile ferme et rend le focus à la commande': async () => {
      await presse('#b-dialog')
      await calme()
      await clique(10, 10)
      await calme()
      assert.equal(await actif(), 'b-dialog')
    },
    '3b. le bouton actif devient impossible : Échap ferme quand même, Tab revient dedans': async () => {
      await presse('#b-dialog')
      await calme()
      await touche('Enter')
      await pause(80)
      assert.ok(await p.js("document.querySelector('#d-un').disabled"))
      await touche('Tab')
      assert.ok(await p.js("document.querySelector('.surface').contains(document.activeElement)"))
      await p.js('document.activeElement.blur()')
      await touche('Escape')
      await calme()
      assert.equal(await p.js("document.querySelectorAll('.surface').length"), 0)
      assert.equal(await actif(), 'b-dialog')
    },
    '3c. la page derrière est inerte, puis redevient vivante ; un avis reste annoncé': async () => {
      await presse('#b-dialog')
      await calme()
      assert.ok(await p.js("document.querySelector('#b-after').closest('[inert]') !== null && !document.querySelector('[role=status]').closest('[inert]')"))
      await presse('#d-dedans')
      await calme()
      assert.ok(await p.js("document.querySelector('#d-un').closest('[inert]') !== null && !document.querySelector('#i-un').closest('[inert]')"))
      await touche('Escape')
      await calme()
      assert.equal(await actif(), 'd-dedans')
      assert.ok(await p.js("document.querySelector('#b-after').closest('[inert]') !== null"))
      await touche('Escape')
      await calme()
      assert.equal(await p.js("document.querySelectorAll('main [inert]').length"), 0)
    },
    '3d. une surface ouverte depuis une autre, ailleurs dans la page, répond ; puis tout revient': async () => {
      const inerte = (s) => p.js(`document.querySelector(${JSON.stringify(s)}).closest('[inert]') !== null`)
      const ouvre = async () => {
        await presse('#b-dialog')
        await calme()
        await presse('#d-ailleurs')
        await calme()
        assert.equal(await inerte('#a-un'), false, 'elle naît inerte')
        assert.equal(await actif(), 'a-un')
        for (const s of ['#d-un', '#b-voisin', '#b-after']) assert.equal(await inerte(s), true, `${s} répond derrière elle`)
      }
      await ouvre()
      await touche('Escape')
      await calme()
      assert.equal(await actif(), 'd-ailleurs')
      assert.deepEqual([await inerte('#d-un'), await inerte('#b-voisin'), await inerte('#b-after')], [false, true, true])
      await touche('Escape')
      await calme()
      assert.equal(await p.js("document.querySelectorAll('main [inert]').length"), 0)
      // Le dialogue de dessous se ferme le premier.
      await ouvre()
      await p.js('epreuve.close()')
      await calme()
      assert.deepEqual([await inerte('#a-un'), await inerte('#b-voisin'), await inerte('#b-after')], [false, true, true])
      await touche('Escape')
      await calme()
      assert.equal(await p.js("document.querySelectorAll('main [inert]').length"), 0)
    },
    '4. les textes se cumulent par langue, appels simultanés compris': async () => {
      await p.js("(async () => { await Promise.all([epreuve.load(['link'], 'fr'), epreuve.load(['session'], 'fr'), epreuve.load(['admin'], 'fr')]); await epreuve.load(['relay'], 'fr') })()")
      const la = () => p.js("(async () => { const o = []; for (const [d, k] of [['link', 'home.connect'], ['relay', Object.keys((await import('/@fs" + depot + "/apps/core/src/i18n/ecrans/relay.fr.json')).default)[0]]]) o.push(epreuve.tx(d, k)); return o })()")
      assert.equal((await la())[0], 'Se connecter')
      await p.js("(async () => { const a = epreuve.load(['link'], 'en'), b = epreuve.load(['games'], 'en'); await Promise.all([a, b]) })()")
      assert.equal((await la())[0], 'Connect')
      await p.js("(async () => { const a = epreuve.load(['link'], 'fr'), b = epreuve.load(['link'], 'en'), c = epreuve.load(['link'], 'fr'); await Promise.all([a, b, c]) })()")
      assert.equal((await la())[0], 'Se connecter')
    },
    '5. contrastes élevés : les couleurs du système, aussi dans une zone à thème ou à teinte': async () => {
      for (const theme of ['dark', 'light']) {
        await media([{ name: 'forced-colors', value: 'active' }, { name: 'prefers-color-scheme', value: theme }])
        await neuve(theme)
        for (const s of ['.kn', '#nuit', '#jour', '#rubis', '#nuit .dot']) for (const v of ['--kn-text', '--kn-accent', '--kn-surface']) assert.equal((await css(s, v)).trim(), { '--kn-text': 'CanvasText', '--kn-accent': 'Highlight', '--kn-surface': 'Canvas' }[v], `${theme} ${s} ${v}`)
        assert.equal(await css('#rubis .kn-bt.primary', 'background-color'), await p.js("(() => { const e = document.createElement('p'); e.style.cssText = 'forced-color-adjust:none;color:Highlight'; document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c })()"))
      }
    },
    '7. rien ne déborde à 320 points (un écran de 640 agrandi à 200 %)': async () => {
      for (const w of [320, 390]) {
        await taille(w)
        await neuve()
        await pause(100)
        assert.ok(await p.js(`document.documentElement.scrollWidth <= ${w}`), `${w} : ${await p.js("[...document.querySelectorAll('.kn *')].filter((e) => e.getBoundingClientRect().right > innerWidth + 1).map((e) => e.className || e.tagName).slice(0, 6).join()")}`)
        assert.ok(await p.js("[...document.querySelectorAll('.choice button')].every((b) => b.scrollWidth <= b.clientWidth + 1)"), 'un mot sort de son choix')
        await presse('#b-dialog')
        await calme()
        const r = await rect('.surface')
        assert.ok(r.x >= 0 && r.d <= w + 1 && r.b <= 801, JSON.stringify(r))
      }
    },
    '8. le bloc suit son parent': async () => {
      await p.js('scrollTo(0, 0)')
      await pause(300)
      const pose = () => p.js("(() => { const c = document.querySelector('.stage canvas'); return c ? c.toDataURL().length + ':' + c.toDataURL().slice(3000, 3400) : 'aucune toile' })()")
      const lance = await p.js("(async () => { const proto = (await import('/@fs" + depot + "/brand/v3/produits/web/plongee.js')).Block.prototype, was = proto.pointer; window.vus = 0; proto.pointer = function (...a) { if (a[0] !== null) window.vus++; return was.apply(this, a) }; return true })()")
      assert.ok(lance && (await pose()) !== 'aucune toile')
      await souris('mouseMoved', 200, 60, { button: 'none' })
      await souris('mouseMoved', 260, 90, { button: 'none' })
      await pause(50)
      assert.ok((await p.js('window.vus')) >= 1, 'aucun mouvement reçu')
    },
    '10. un avis reçu pendant une fermeture se montre et reste': async () => {
      await p.js("epreuve.say('Premier')")
      await calme()
      // Tout se relève dans la page, image par image : l'avis s'efface seul au bout de 3,4 s, et une machine chargée
      // répond trop lentement pour le regarder de dehors.
      const vu = await p.js(`(async () => {
        const image = () => new Promise((r) => requestAnimationFrame(r))
        const avis = () => document.querySelector('.say p')
        const opacite = () => { const e = avis(); return e ? Number(getComputedStyle(e).opacity) : 0 }
        epreuve.say(null)
        // Au milieu de la fermeture, à une image où l'avis se voit encore.
        for (let i = 0; i < 60 && !avis()?.getAnimations().length; i++) await image()
        const anims = avis().getAnimations()
        for (const a of anims) { a.pause(); a.currentTime = a.effect.getComputedTiming().endTime * 0.5 }
        await image()
        const avant = opacite()
        for (const a of anims) a.play()
        epreuve.say('Second')
        let creux = 1
        for (let i = 0, bon = 0; i < 300; i++) {
          await image()
          const e = avis()
          creux = Math.min(creux, opacite())
          bon = e?.textContent.trim() === 'Second' && !e.getAnimations().length && !e.querySelector('.kn-front') ? bon + 1 : 0
          if (bon === 2) return { avant, creux, opacite: opacite(), coupe: e.style.clipPath, dit: document.querySelector('[role=status]').textContent }
        }
        return { avant, creux }
      })()`)
      const { avant, creux, ...fin } = vu
      assert.deepEqual(fin, { opacite: 1, coupe: '', dit: 'Second' })
      assert.ok(avant > 0.5 && creux > avant - 0.1, `l’avis s’efface avant de revenir : ${avant}, puis ${creux}`)
      await p.js('epreuve.say(null)')
      for (let i = 0; i < 60 && (await p.js("document.querySelectorAll('.say p').length")); i++) await pause(50)
      assert.equal(await p.js("document.querySelectorAll('.say p').length"), 0)
    },
    '11. une vignette suit le thème de sa zone ; en Rubis, la stèle': async () => {
      assert.match(await css('#nuit > .thumb', 'background-image'), /p-glacier-nuit/)
      assert.match(await css('#jour > .thumb', 'background-image'), /p-glacier-jour/)
      assert.match(await css('#rubis > .thumb', 'background-image'), /petite-allumee-nuit/)
      assert.match(await css('#rubis > .thumb:nth-child(2)', 'background-image'), /petite-eteinte-nuit/)
      assert.equal((await css('#jour', '--kn-veil')).trim(), '#05070A94')
    },
    '14. lien, noms, aide et refus d’un champ, choix coché': async () => {
      assert.equal(await p.js("document.querySelector('#b-link').tagName + document.querySelector('#b-link').getAttribute('href')"), 'A#ici')
      const lus = await p.js("[...document.querySelectorAll('.field input')].map((i) => i.getAttribute('aria-describedby').split(' ').map((id) => document.getElementById(id)?.textContent))[0]")
      assert.deepEqual(lus, ['Dit ailleurs', 'Vu par vos invités.', 'Trop court.'])
      assert.equal(await p.js("document.querySelector('.field select').value"), 'b')
      await presse('#b-dialog')
      await calme()
      assert.deepEqual(await p.js("['aria-labelledby', 'aria-describedby'].map((a) => document.getElementById(document.querySelector('[role=dialog]').getAttribute(a)).textContent)"), ['Une question', 'Un texte.'])
      await touche('Escape')
      await calme()
      await presse('#b-menu')
      await calme()
      assert.deepEqual(await p.js("[...document.querySelectorAll('[role^=menuitem]')].map((m) => m.role + ':' + m.ariaChecked)"), ['menuitem:null', 'menuitemcheckbox:true', 'menuitemradio:false'])
    },
    '15a. une étoile dans un nom n’est pas du gras': async () => {
      assert.equal(await p.js("document.querySelector('#riche').innerHTML.replace(/<!--.*?-->/g, '')"), 'Sur <b>A*B</b>, A*B')
    },
    '15b. dans un menu : flèches, et Tab qui ferme et continue après la commande': async () => {
      await presse('#b-menu')
      await calme()
      assert.equal(await actif(), 'Coché')
      await touche('ArrowDown')
      await touche('ArrowDown')
      assert.equal(await actif(), 'Ajouter')
      await touche('Tab')
      await calme()
      assert.equal(await p.js("document.querySelectorAll('.surface').length"), 0)
      assert.equal(await actif(), 'b-dialog')
    },
    '15b2. le repère suit une police arrivée tard, dans un groupe à largeur fixe': async () => {
      const g = '[aria-label=Profil]'
      const ecart = () => p.js(`(() => { const g = document.querySelector(${JSON.stringify(g)}), a = g.querySelector('.kn-marker').getBoundingClientRect(), b = g.querySelector('[aria-checked=true]').getBoundingClientRect(); return Math.max(Math.abs(a.x - b.x), Math.abs(a.width - b.width)) })()`)
      await p.js(`document.querySelector(${JSON.stringify(g)}).style.width = '420px'`)
      const suit = async () => {
        for (let i = 0; i < 60 && (await ecart()) >= 0.6; i++) await pause(50)
        assert.ok((await ecart()) < 0.6, `repère à ${await ecart()} points de son choix`)
      }
      await suit()
      // Une autre police : les choix changent de largeur, pas le groupe.
      await p.js(`document.querySelectorAll('${g} [role=radio]').forEach((b, i) => (b.style.letterSpacing = i ? '0' : '6px'))`)
      await suit()
    },
    '15c. un choix impossible et sa raison au clavier ; un groupe impossible se lit': async () => {
      await p.js("document.querySelector('[aria-label=Profil] [aria-checked=true]').focus()")
      await touche('ArrowRight')
      assert.match(await actif(), /^Auto, pas encore de test/)
      assert.equal(await p.js("document.querySelector('.tip:popover-open')?.textContent"), 'pas encore de test')
      assert.equal(await p.js("document.querySelector('[aria-label=Profil] [aria-checked=true]').textContent"), 'Jeu')
      await touche('Enter')
      assert.equal(await p.js("document.querySelector('[aria-label=Profil] [aria-checked=true]').textContent"), 'Jeu')
      await touche('ArrowRight')
      assert.equal(await p.js("document.querySelector('[aria-label=Profil] [aria-checked=true]').textContent"), 'Max')
      assert.equal(await p.js("document.querySelectorAll('.tip:popover-open').length"), 0)
      const non = '[aria-label=Refusé]'
      assert.deepEqual(await p.js(`(() => { const g = document.querySelector('${non}'), b = g.querySelector('[aria-checked=true]'), s = getComputedStyle(b); return [g.ariaDisabled, b.tabIndex, s.cursor, s.textDecorationLine] })()`), ['true', 0, 'not-allowed', 'none'])
      await presse(`${non} button`)
      assert.equal(await p.js("document.querySelector('[aria-label=Profil] [aria-checked=true]').textContent"), 'Max')
      assert.deepEqual(await p.js("(() => { const s = getComputedStyle(document.querySelector('[aria-label=Profil] [aria-disabled]')); return [s.cursor, s.textDecorationLine, s.textDecorationThickness] })()"), ['not-allowed', 'line-through', '1px'])
    },
  }

  /** 6. Sous « style-src 'self' », le mouvement et le symbole gardent leur dessin. Les produits tels quels, sans Vite. */
  essais['6. CSP stricte : ni style bloqué, ni symbole sans couleur'] = async () => {
    const web = join(depot, 'brand/v3/produits/web')
    const page = '<!doctype html><link rel="stylesheet" href="/kybernow.css"><div id="g"><button>Un</button><button>Deux</button></div><div id="m"></div><script type="module" src="/essai.js"></script>'
    const essai = "import{marker,open}from'/mouvement.js';import{mark}from'/symboles.js';window.refus=[];document.addEventListener('securitypolicyviolation',e=>refus.push(e.violatedDirective));document.querySelector('#m').innerHTML=mark('link','glacier')+mark('admin');marker(g,g.children[1]);open(m,{});window.pret=1"
    const s = createServer((q, r) => {
      const f = q.url === '/' ? page : q.url === '/essai.js' ? essai : readFileSync(join(web, q.url.slice(1)))
      r.writeHead(200, { 'content-type': q.url.endsWith('.js') ? 'text/javascript' : q.url.endsWith('.css') ? 'text/css' : 'text/html', 'content-security-policy': "default-src 'none'; script-src 'self'; style-src 'self'" }).end(f)
    })
    await new Promise((r) => s.listen(0, '127.0.0.1', r))
    try {
      await p.va(`http://127.0.0.1:${s.address().port}/`)
      for (let i = 0; i < 40 && !(await p.js('window.pret')); i++) await pause(25)
      await pause(100)
      assert.deepEqual(await p.js('window.refus'), [])
      assert.equal(await css('.kn-marker', 'position'), 'absolute')
      assert.equal(await css('#m path[fill="var(--kn-plaster)"]', 'fill'), 'rgb(185, 196, 202)')
      assert.equal(await css('#m path[stroke="var(--kn-sheath)"]', 'stroke'), 'rgb(83, 64, 230)')
    } finally {
      s.closeAllConnections()
      s.close()
    }
  }

  /** 9. Une page qui n'importe qu'un bouton ne livre ni le bloc, ni ses images, ni les catalogues. */
  essais['9. importer un bouton ne livre que lui'] = async () => {
    const ui = join(depot, 'apps/windows/ui')
    const charge = (n) => import(pathToFileURL(createRequire(join(ui, 'package.json')).resolve(n)).href)
    const [{ build }, { svelte }] = [await charge('vite'), await charge('@sveltejs/vite-plugin-svelte')]
    const d = mkdtempSync(join(ui, 'node_modules/.poids-'))
    try {
      const pese = async (nom, code) => {
        writeFileSync(join(d, `${nom}.js`), code)
        await build({ root: ui, configFile: false, logLevel: 'error', plugins: [svelte()], resolve: { alias: { $cristal: join(depot, 'apps/cristal') }, dedupe: ['svelte'] }, build: { outDir: join(d, nom), assetsInlineLimit: 0, rollupOptions: { input: join(d, `${nom}.js`) } } })
        const l = readdirSync(join(d, nom), { recursive: true }).map((f) => join(d, nom, f)).filter((f) => statSync(f).isFile())
        return { poids: l.reduce((n, f) => n + statSync(f).size, 0), fichiers: l.length }
      }
      const bouton = await pese('bouton', "import { mount } from 'svelte'; import { Button } from '$cristal'; mount(Button, { target: document.body })")
      const petit = await pese('petit', "import { mount } from 'svelte'; import { BlockThumb } from '$cristal/thumb'; mount(BlockThumb, { target: document.body })")
      console.log(`   un bouton : ${Math.round(bouton.poids / 1024)} Ko ; le bloc en petit : ${Math.round(petit.poids / 1024)} Ko`)
      assert.ok(bouton.poids < 90_000, `${bouton.poids} octets, ${bouton.fichiers} fichiers`)
      assert.ok(petit.poids < 260_000, `${petit.poids} octets, ${petit.fichiers} fichiers`)
    } finally {
      rmSync(d, { recursive: true, force: true })
    }
  }

  return { essais, avant: async () => (await media(), await taille(1280), await neuve()) }
}

let rates = 0
try {
  // Trois pages d'un même Chrome se partagent la liste.
  const noms = Object.keys(jeu({}).essais).filter((n) => !seul || n.includes(seul))
  await Promise.all(
    Array.from({ length: Math.min(3, noms.length) }, async () => {
      const { essais, avant } = jeu(await chrome.page())
      for (let nom = noms.shift(); nom; nom = noms.shift())
        try {
          await avant()
          await essais[nom]()
          console.log(`✔ ${nom}`)
        } catch (e) {
          rates++
          console.log(`✖ ${nom}\n   ${e.message.split('\n').slice(0, 12).join('\n   ')}`)
        }
    }),
  )
} finally {
  await chrome.ferme()
  await serveur.ferme()
}
console.log(rates ? `${rates} essai(s) raté(s)` : 'tout passe')
process.exit(rates ? 1 : 0)
