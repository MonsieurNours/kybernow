// KYBERNOW_VITRINE : joue le rôle de l'icône auprès du vrai panneau, pour un écran des maquettes. Jamais livré : seul
// serveur.mjs ajoute ce script à la page.
const q = new URLSearchParams(location.search)
const root = document.documentElement
// « horloge » : le panneau naît de l'icône, un instant après le clic, comme dans la maquette.
const geste = q.get('vitrine') === 'mouvement.horloge'
const id = geste ? 'win.station.repos' : (q.get('vitrine') ?? '').replace(/^barre\./, '')
const vues = await (await fetch('/vues.json')).json()
const vue = vues[id]?.[q.get('langue') ?? 'fr']

// Le bureau de la maquette, que le système dessine en vrai : son fond, la place du panneau, et sous Linux la fenêtre
// autour de lui. Le banc photographie le panneau seul (Windows, Mac) ou ce bureau entier (Linux).
const W = 1304, H = 714
const style = document.createElement('style')
style.textContent = `
.bureau{position:absolute;width:${W}px;height:${H}px;overflow:hidden;background:radial-gradient(90% 120% at 12% 0%,#dfe7ec 0%,transparent 60%),radial-gradient(80% 100% at 100% 100%,#b3c1ca 0%,transparent 60%),#c6d1d8}
[data-theme=dark] .bureau{background:radial-gradient(90% 120% at 12% 0%,#3a4a59 0%,transparent 60%),radial-gradient(80% 100% at 100% 100%,#2b3540 0%,transparent 60%),#182028}
.linux{background:none!important}
.linux .bureau{border-radius:12px}
.bureau .surface{max-height:none!important}
.windows .bureau .surface{right:12px;bottom:60px}
.mac .bureau .surface{left:auto;right:12px;top:37px}
.fenetre{position:absolute;left:300px;top:calc(50% + 14px);translate:-50% -50%;width:392px;padding-top:40px;border-radius:12px;overflow:hidden;background:var(--kn-background);box-shadow:0 0 0 1px var(--kn-line-strong),0 28px 70px -14px rgb(0 0 0/.5)}
.fenetre .surface{position:relative!important}`
document.head.append(style)

if (!vue) root.dataset.vitrine = 'inconnue'
else {
  window.ipc = { postMessage() {} }
  // L'heure de la page s'arrête : un enregistrement affiche la durée de la maquette.
  const t0 = performance.now()
  performance.now = () => t0
  const until = async (ok) => { while (!ok()) await new Promise((r) => setTimeout(r, 5)) }
  await until(() => window.kn)
  const { view, page, copied, texts } = vue
  window.kn.boot({ texts, os: view.panel.os, lang: view.panel.lang, theme: q.get('theme') === 'clair' ? 'light' : 'dark' })
  const bureau = document.createElement('div')
  bureau.className = 'bureau'
  const surface = document.getElementById('surface')
  const fenetre = document.createElement('div')
  fenetre.className = 'fenetre'
  if (view.panel.os === 'linux') bureau.append(fenetre), fenetre.append(surface)
  else bureau.append(surface)
  document.body.append(bureau)
  window.kn.state(view.panel)
  if (geste) {
    surface.hidden = false
    window.kn.state(view.panel)
  } else window.kn.open({ page })
  if (copied) document.querySelector('[data-copy]').click()
  await document.fonts.ready
  await Promise.all([...document.images].map((i) => i.decode().catch(() => {})))
  document.activeElement?.blur()
  if (view.panel.os !== 'linux') {
    const r = surface.getBoundingClientRect()
    bureau.style.left = `${-Math.round(r.left)}px`
    // La référence est découpée dans une page à la densité 1,5 : à une ordonnée impaire, un demi-pixel d'écran manque.
    const y = Math.round(r.top)
    bureau.style.top = `${-y}px`
    if (view.panel.os === 'windows' && y % 2) bureau.style.transform = 'translateY(-.3333px)'
  }
  if (geste) {
    surface.hidden = true
    const b = bureau.getBoundingClientRect()
    setTimeout(() => window.kn.open({ page, from: { x: b.left + 1103.28, y: b.top + 672.5, width: 32, height: 36 } }), 172)
  }
  root.dataset.vitrine = 'prete'
}
