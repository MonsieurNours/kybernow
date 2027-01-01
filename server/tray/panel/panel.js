// Le panneau de l'icône de KyberNow Station (docs/icone-station.md), commun à
// Windows (WebView2), au Mac (WKWebView) et à Linux (WebKitGTK), et celui de
// KyberNow Link pour Windows (apps/windows/src/panel.rs).
//
// Tout ce qui s'affiche vient de server/tray/view, textes compris ; cette page
// le pose, l'anime et renvoie ce que la personne touche.
//
// L'icône appelle `window.kn` :
//   boot({ texts, os, lang, theme })   avant tout
//   state(panel)                       l'état, à l'ouverture puis à chaque changement
//   open({ page, from })               la fenêtre vient d'être montrée ; from : l'icône, dans le repère de la page
//   show(page)                         une page, panneau déjà ouvert
//   close()                            un clic ailleurs : se referme, puis « hide »
// La page envoie des objets JSON : { cmd: 'ready' }, { cmd: 'size', height },
// { cmd: 'hide' }, et les demandes de server/tray/view/src/command.rs.

import { close, open, swap } from '/mouvement.js'
import { icon, mark } from '/symboles.js'

const surface = document.getElementById('surface')
const ITEMS = '.head,.block,.row,.share,.text,.field,.screens button,.people li,.picture,.computer,.titles h3,.titles button'

const send = (message) => {
  const text = JSON.stringify(message)
  if (window.knSend) window.knSend(text)
  else if (window.webkit?.messageHandlers?.kn) window.webkit.messageHandlers.kn.postMessage(text)
  else window.ipc?.postMessage(text)
}
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])

let T = {}
let state = null
let page = 'home'
let shown = false
let received = 0
/** Depuis quand une demande est en cours. */
let since = 0
/** Les écrans ont été demandés pour cette visite de « Partager ». */
let asked = false
let copied = false
let anchor = null
/** Le choix d'un prêt, tant que le code n'est pas créé. */
let loan = {}

// ── Morceaux ────────────────────────────────────────────────────────────────

const pic = (name, cls = '') => icon(name).replace('<svg ', `<svg class="icon ${cls}" `)
const act = (cmd) => `data-cmd="${esc(JSON.stringify(cmd))}"`
// En attente d'Admin : le bouton garde sa place et le clavier, sans rien refaire.
const off = (yes) => (yes ? 'aria-disabled="true"' : '')
/** Ce qui ne demande rien à Admin ni aux services se fait à tout moment : changer de page, copier, ouvrir. */
const FREE = ['copy', 'openAdmin', 'openWeb', 'openVideos', 'openVideo', 'whatsNew', 'quit']
const free = (cmd) => !cmd.cmd || FREE.includes(cmd.cmd)
/** Une action longue grise tout de suite ce qui attend ; une courte, seulement si elle dure. */
const held = (cmd) => !free(cmd) && state.waiting && (state.busy || performance.now() - since > 600)
const button = (b) => {
  const cls = { primary: 'primary', bare: 'simple' }[b.kind] ?? ''
  const text = b.kind === 'copy' && copied ? T.copied : b.text
  return `<button type="button" class="button ${cls}" ${act(b.cmd)} ${off(held(b.cmd))}><span>${esc(text)}</span></button>`
}
const buttons = (list, cls = '') => (list?.length ? `<div class="buttons ${cls}">${list.map(button).join('')}</div>` : '')
const symbol = () => mark(T.product ?? 'station')
const head = (h) => `<header class="head">${symbol()}<div aria-live="polite"><h2 ${h.countdown ? `role="timer" aria-live="off" data-countdown="${h.countdown.left}" data-text="${esc(h.countdown.text)}"` : ''}>${esc(h.title)}</h2>${h.text === undefined ? '' : `<p>${h.dot ? `<i class="dot ${h.dot}" aria-hidden="true"></i>` : ''}<span ${h.mono ? 'class="mono"' : ''}>${esc(h.text)}</span></p>`}</div></header>`
const back = (title, parent = 'home') => `<header class="head sub"><button type="button" class="back" data-page="${parent}" data-back aria-label="${esc(T.back)}">${pic('retour')}</button><h2>${esc(title)}</h2></header>`
const problem = () => (state.error ? `<section class="block" role="alert"><p class="problem">${esc(state.error)}</p></section>` : '')
const tiles = (code) => `<span class="tiles" role="img" aria-label="${esc(code)}">${[...code].map((c) => (c === ' ' ? '<i class="gap"></i>' : `<i aria-hidden="true">${esc(c)}</i>`)).join('')}</span>`

function row(r) {
  if (typeof r.on === 'boolean') return `<div class="row">${pic(r.icon)}<span>${esc(r.text)}</span><button type="button" class="toggle" role="switch" aria-checked="${r.on}" aria-label="${esc(r.text)}" ${act(r.cmd)} ${off(r.disabled || held(r.cmd))}><i></i></button></div>`
  const end = r.outside ? 'biais' : r.cmd.page && !r.cmd.page.startsWith('q.') ? 'suite' : ''
  return `<button type="button" class="row ${r.alert ? 'alert' : ''}" ${act(r.cmd)} ${off(r.disabled || held(r.cmd))} ${r.hint ? `title="${esc(r.hint)}"` : ''}>${pic(r.icon)}<span>${esc(r.text)}${r.note ? `<small>${esc(r.note)}</small>` : ''}</span>${r.value ? `<em>${esc(r.value)}</em>` : ''}${end ? pic(end, 'end') : ''}</button>`
}
const rows = (groups, headings = []) => groups.map((g, i) => `<div class="rows">${headings[i] ? `<h3>${esc(headings[i])}</h3>` : ''}${g.map(row).join('')}</div>`).join('')

// ── Ce que Link montre en plus : l'image de la session, les ordinateurs, les derniers titres ──

const elapsed = (s) => `<div class="recording"><i aria-hidden="true"></i><b data-elapsed="${s}"></b></div>`
const picture = (p) => (p?.image ? `<div class="picture"><img src="${esc(p.image)}" alt="">${typeof p.recorded === 'number' ? elapsed(p.recorded) : ''}</div>` : typeof p?.recorded === 'number' ? `<section class="block bare">${elapsed(p.recorded)}</section>` : '')
const computer = (c) =>
  `<li class="computer ${c.off ? 'asleep' : ''}"><button type="button" ${act(c.cmd)} aria-label="${esc(c.label)}">${c.image ? `<img src="${esc(c.image)}" alt="">` : '<span class="blank"></span>'}<span><b>${esc(c.name)}</b><small><i class="dot ${c.dot}" aria-hidden="true"></i>${esc(c.text)}</small></span></button><button type="button" class="button ${c.button.kind === 'primary' ? 'primary' : ''}" ${act(c.button.cmd)} ${off(c.button.disabled || held(c.button.cmd))}><span>${esc(c.button.text)}</span></button></li>`
const computers = (l) => (l?.length ? `<ul class="computers">${l.map(computer).join('')}</ul>` : '')
const title = (t) => `<button type="button" ${act(t.cmd)} title="${esc(t.hint)}">${t.image ? `<img src="${esc(t.image)}" alt="">` : `<i class="drawn t${Number(t.tint) || 0}" aria-hidden="true">${esc(t.initials)}</i>`}<span>${esc(t.name)}</span></button>`
const titles = (t) => (t ? `<section class="titles"><h3>${esc(t.title)}</h3><div>${t.items.map(title).join('')}</div></section>` : '')
/** Un choix de la vue : chaque valeur porte sa commande. */
const field = (f) => `<div class="field"><small>${esc(f.label)}</small><div class="choice" role="radiogroup" aria-label="${esc(f.label)}">${f.options.map((o, i) => `<button type="button" role="radio" aria-checked="${o.on}" tabindex="${o.on || (!i && !f.options.some((x) => x.on)) ? 0 : -1}" ${act(o.cmd)}>${esc(o.text)}</button>`).join('')}</div></div>`
/** Une page de second niveau, telle que la vue la donne. */
const given = (p) => back(p.title, p.parent) + problem() + (p.fields ?? []).map(field).join('') + rows(p.groups ?? [], p.headings)

function block(b) {
  const inner = [
    b.title ? `<b>${esc(b.title)}</b>` : '',
    b.text ? `<p>${esc(b.text)}</p>` : '',
    b.tiles ? tiles(b.tiles) : '',
    b.code ? `<b class="code">${esc(b.code)}</b>` : '',
    b.bar ? `<div class="bar" aria-hidden="true"><i data-left="${b.bar.left}" data-all="${b.bar.all}"></i></div>` : '',
    b.recording ? `<div class="recording"><i aria-hidden="true"></i><b data-elapsed="${b.recording.elapsed}"></b><span>${esc(b.recording.text)}</span></div>` : '',
    buttons(b.buttons),
  ]
  return `<section class="block ${b.bare ? 'bare' : ''}">${inner.join('')}</section>`
}

/** Le lien d'un code : prêt à donner, ou encore en préparation chez le relais. */
function shared(code, label) {
  const wait = code.state === 'waiting'
  return `<div class="share">${wait || !code.qr ? '<div class="qr wait"></div>' : `<div class="qr" role="img" aria-label="${esc(label)}">${code.qr}</div>`}
    <div><small>${esc(T.share.code)}</small><b class="code">${esc(code.code)}</b><button type="button" class="button" data-copy="${esc(code.web)}" ${off(wait)}><span>${esc(copied ? T.share.linkCopied : T.share.copyLink)}</span></button></div></div>`
}
const linkNote = (v) => (v.code?.state === 'waiting' ? `<p class="text" role="status">${esc(T.preparingLink)}</p>` : v.away ? `<p class="text quiet">${esc(v.away)}</p>` : '')

function choice(name, label, options, current) {
  return `<div class="field"><small>${esc(label)}</small><div class="choice" role="radiogroup" aria-label="${esc(label)}">${options.map(([value, text]) => `<button type="button" role="radio" aria-checked="${value === current}" tabindex="${value === current ? 0 : -1}" data-choice="${name}" data-value="${esc(JSON.stringify(value))}">${esc(text)}</button>`).join('')}</div></div>`
}

// ── Pages ───────────────────────────────────────────────────────────────────

const person = (p) => `<li><div><b>${esc(p.name)}</b><small>${esc(p.text)}</small></div>${(p.buttons ?? []).map(button).join('')}${(p.actions ?? []).map((a) => `<button type="button" class="round" ${act(a.cmd)} ${off(held(a.cmd))} ${typeof a.on === 'boolean' ? `aria-pressed="${a.on}"` : ''} aria-label="${esc(a.text)}, ${esc(p.name)}" title="${esc(a.text)}">${pic(a.icon)}</button>`).join('')}</li>`

const PAGES = {
  home: ({ home }) => head(home.head) + problem() + picture(home.picture) + (home.actions ? `<section class="block bare">${buttons(home.actions)}</section>` : '') + home.blocks.map(block).join('') + computers(home.computers) + titles(home.titles) + rows(home.groups),
  station: ({ station }) => back(station.title) + problem() + rows(station.groups),
  share({ share: v }) {
    if (!v.open && v.why) return `${back(v.title)}<p class="text">${esc(v.why)}</p>${problem()}`
    if (!v.open) {
      const screens = v.screens?.map((s) => `<button type="button" ${act(s.cmd)} ${off(held(s.cmd))}>${s.image ? `<img src="${esc(s.image)}" alt="">` : `<span class="blank"><i style="aspect-ratio:${Number(s.ratio[0]) || 16}/${Number(s.ratio[1]) || 9}"></i></span>`}<b>${esc(s.title)}</b><small>${esc(s.text)}</small></button>`)
      return `${back(v.title)}<p class="text">${esc(screens ? T.share.chooseTheScreenToShare : T.loadingScreens)}</p>${problem()}${screens ? `<div class="screens">${screens.join('')}</div>` : ''}`
    }
    return `${back(v.title)}${v.code ? shared(v.code, T.share.shareQrCode) : ''}<p class="text">${esc(v.text)}</p>${linkNote(v)}${problem()}<ul class="people">${v.people.map(person).join('')}</ul><section class="block bare">${buttons(v.buttons)}</section>`
  },
  display: ({ display: v }) =>
    `${back(v.title)}<p class="text">${esc(v.text)}</p>${v.why ? `<p class="text quiet" role="status">${esc(v.why)}</p>` : ''}${problem()}${v.people.length ? `<ul class="people">${v.people.map(person).join('')}</ul>` : ''}`,
  lend({ lend: v }) {
    if (v.code) return `${back(v.title)}${shared(v.code, T.share.shareQrCode)}<p class="text">${esc(v.text)}</p>${linkNote(v)}${problem()}<section class="block bare">${buttons(v.buttons)}</section>`
    if (v.why !== undefined) return `${back(v.title)}<p class="text">${esc(v.why)}</p>${problem()}`
    if (!v.durations) return back(v.title) + problem()
    const { duration = v.proposed, steam = 'friend' } = loan
    return `${back(v.title)}${choice('duration', T.lend.duration, v.durations.map((d, i) => [d, T.lend.durations[i]]), duration)}${choice('steam', T.lend.steamAccount, [['friend', T.lend.steamChoices[0]], ['host', T.lend.steamChoices[1]]], steam)}
      <p class="text quiet">${esc(T.lend.yourFriendPlaysInYour)}</p>${v.warning ? `<p class="text quiet">${esc(v.warning)}</p>` : ''}${problem()}
      <section class="block bare">${buttons([{ kind: 'primary', text: T.lend.createACode, cmd: { cmd: 'lendCode', duration, steam } }])}</section>`
  },
  web({ web: v }) {
    return `${back(T.browser.openInABrowser)}<p class="text">${esc(T.browser.onAnotherDeviceOnThe)}</p><div class="share"><div class="qr" role="img" aria-label="${esc(T.browser.addressQrCode)}">${v.qr}</div><div><b class="address ${v.lines[1].length > 15 ? 'long' : ''}">${v.lines.map(esc).join('<br>')}</b></div></div>
      <section class="block bare"><div class="buttons"><button type="button" class="button primary" data-copy="${esc(v.url)}"><span>${esc(copied ? T.copied : T.browser.copyTheAddress)}</span></button>${button({ kind: 'bare', text: T.browser.openHere, cmd: { cmd: 'openWeb' } })}</div></section>`
  },
  ask(state, ask) {
    const list = [{ kind: 'primary', text: ask.ok, cmd: ask.cmd }]
    if (ask.other) list.push({ kind: 'plain', ...ask.other })
    return `<header class="head">${symbol()}<div><h2>${esc(ask.title)}</h2></div></header><p class="text">${esc(ask.text)}</p><section class="block bare"><div class="buttons column">${list.map(button).join('')}<button type="button" class="button simple" data-page="${ask.parent}" data-back><span>${esc(T.cancel)}</span></button></div></section>`
  },
}

/** Une page qui n'a plus lieu d'être rend l'accueil. */
function settle() {
  const ask = state.asks[page]
  if (page === 'web' && !state.web) page = 'home'
  if (page === 'display' && !state.display) page = 'home'
  if (!ask && !PAGES[page] && !state.pages?.[page]) page = 'home'
}
const html = () => `<div class="page">${state.asks[page] ? PAGES.ask(state, state.asks[page]) : state.pages?.[page] ? given(state.pages[page]) : PAGES[page](state)}</div>`

// ── Affichage ───────────────────────────────────────────────────────────────

/** Met à jour en place : le clavier, le défilement et le lecteur d'écran restent où ils sont. */
function morph(from, to) {
  if (from.nodeType === 3) {
    if (from.data !== to.data) from.data = to.data
    return
  }
  for (const { name } of [...from.attributes]) if (!to.hasAttribute(name)) from.removeAttribute(name)
  for (const { name, value } of [...to.attributes]) if (from.getAttribute(name) !== value) from.setAttribute(name, value)
  const next = [...to.childNodes]
  const now = [...from.childNodes].filter((n) => !(n.nodeType === 1 && n.matches('.kn-front,.kn-ghost')))
  next.forEach((n, i) => {
    const old = now[i]
    if (!old) from.append(n)
    else if (old.nodeType !== n.nodeType || old.nodeName !== n.nodeName) old.replaceWith(n)
    else morph(old, n)
  })
  now.slice(next.length).forEach((n) => n.remove())
}
function render() {
  if (!state) return
  settle()
  const box = document.createElement('div')
  box.innerHTML = html()
  const old = surface.querySelector(':scope > .page')
  old ? morph(old, box.firstChild) : surface.prepend(box.firstChild)
  tick()
  follow()
  size()
}

let told = 0
let shrink = 0
let swapped = -1e9
/** Un texte qui se coupe autrement, une police qui arrive : la hauteur change sans que l'état change. */
const watcher = new ResizeObserver(() => size(performance.now() - swapped < 300))
let watchedPage = null
function follow() {
  const el = surface.querySelector(':scope > .page')
  if (el === watchedPage) return
  watcher.disconnect()
  watchedPage = el
  if (el) watcher.observe(el)
}
/** La fenêtre suit la surface : plus grande tout de suite, plus petite une fois l'animation finie. */
function size(animated = false) {
  const height = Math.ceil(surface.querySelector(':scope > .page')?.getBoundingClientRect().height ?? 0)
  clearTimeout(shrink)
  if (!height || height === told) return
  const tell = () => { told = height; send({ cmd: 'size', height }) }
  animated && height < told ? (shrink = setTimeout(tell, 280)) : tell()
}

const clock = (s) => (s >= 3600 ? `${Math.floor(s / 3600)}:` : '') + `${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`
/** Ce qui avance entre deux états : la durée d'un enregistrement, une reprise. */
function tick() {
  const since = Math.floor((performance.now() - received) / 1000)
  for (const e of surface.querySelectorAll('[data-elapsed]')) e.textContent = clock(Number(e.dataset.elapsed) + since)
  for (const e of surface.querySelectorAll('[data-countdown]')) {
    const left = Math.max(0, Number(e.dataset.countdown) - since)
    e.textContent = e.dataset.text.replace('{t}', `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`)
  }
  for (const e of surface.querySelectorAll('.bar i')) e.style.width = `${Math.min(100, (Math.max(0, e.dataset.left - since) / e.dataset.all) * 100)}%`
}
let ticking = 0

function go(next, direction = 1) {
  if (next === page || !state) return
  const from = page
  copied = false
  asked = false
  if (next === 'share') screens()
  if (next !== 'lend') loan = {}
  swap(surface, () => {
    page = next
    settle()
    surface.innerHTML = html()
    tick()
  }, { direction, items: ITEMS })
  surface.scrollTop = 0
  swapped = performance.now()
  follow()
  size(true)
  // Au clavier, on arrive sur la première commande ; au retour, sur la ligne d'où l'on venait.
  if (keyboard) {
    const line = direction < 0 && [...surface.querySelectorAll('[data-cmd]')].find((b) => JSON.parse(b.dataset.cmd).page === from)
    ;(line || surface.querySelector('.page .back, .page .button, .page .row:not([aria-disabled])'))?.focus({ preventScroll: true })
  } else surface.focus({ preventScroll: true })
}
/** Les écrans à partager, demandés une fois : à l'arrivée sur la page, ou quand un partage vient de se fermer. */
function screens() {
  const v = state.share
  if (v.open || v.why) return void (asked = false)
  if (asked) return
  asked = true
  send({ cmd: 'displays' })
}
const parent = () => state.asks[page]?.parent ?? state.pages?.[page]?.parent ?? 'home'

// ── Gestes ──────────────────────────────────────────────────────────────────

let keyboard = false
addEventListener('keydown', () => { keyboard = true }, true)
addEventListener('pointerdown', (e) => {
  keyboard = false
  // La marge autour de la surface est transparente : la toucher, c'est cliquer ailleurs.
  if (shown && !surface.contains(e.target) && !document.documentElement.classList.contains('linux')) window.kn.close()
}, true)

surface.addEventListener('click', (e) => {
  const b = e.target.closest('button')
  if (!b || b.hasAttribute('aria-disabled')) return
  const { cmd, copy, choice: name, value } = b.dataset
  if (b.dataset.page) return go(b.dataset.page, -1)
  if (copy !== undefined) {
    send({ cmd: 'copy', text: copy })
    copied = true
    return render()
  }
  if (name) {
    loan[name] = JSON.parse(value)
    return render()
  }
  if (!cmd) return
  const message = JSON.parse(cmd)
  if (message.page && !message.cmd) return go(message.page)
  if (held(message)) return
  if (message.cmd === 'copy') {
    copied = true
    render()
  }
  send(message)
  // Une confirmation donnée ramène d'où l'on vient ; ce qui se passe s'y lit.
  if (state.asks[page]) go(['q.end', 'q.takeBack', 'q.password', 'q.stop', 'q.restart', 'q.stopQuit'].includes(page) ? 'home' : parent(), -1)
})

addEventListener('keydown', (e) => {
  if (!shown || !state) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]
  const group = e.target.closest?.('[role=radiogroup]')
  const move = step ?? { ArrowRight: 1, ArrowLeft: -1 }[e.key]
  if (e.key === 'Escape') page === 'home' ? window.kn.close() : go(parent(), -1)
  else if (group && move) {
    const all = [...group.children]
    const next = all[(all.indexOf(e.target) + move + all.length) % all.length]
    next.click()
    group.querySelector('[aria-checked=true]')?.focus()
  } else if (step) {
    const all = [...surface.querySelectorAll('button:not([aria-disabled])')].filter((b) => b.tabIndex >= 0)
    const at = all.indexOf(document.activeElement)
    all[at < 0 ? (step > 0 ? 0 : all.length - 1) : (at + step + all.length) % all.length]?.focus()
  } else if (e.key === 'ArrowLeft' && page !== 'home') go(parent(), -1)
  else if (e.key === 'ArrowRight' && e.target.dataset?.cmd && JSON.parse(e.target.dataset.cmd).page) e.target.click()
  else return
  e.preventDefault()
})
addEventListener('contextmenu', (e) => e.preventDefault())

// ── Icône ───────────────────────────────────────────────────────────────────

const rect = (r) => r && { left: r.x, top: r.y, right: r.x + r.width, bottom: r.y + r.height }

window.kn = {
  boot({ texts, os, lang, theme }) {
    T = texts
    const root = document.documentElement
    root.lang = lang
    root.classList.add(os)
    theme ? (root.dataset.theme = theme) : delete root.dataset.theme
  },
  state(panel) {
    if (panel.waiting && !state?.waiting) {
      since = performance.now()
      if (!panel.busy) setTimeout(render, 650)
    }
    state = panel
    received = performance.now()
    render()
    if (shown && page === 'share') screens()
  },
  open({ page: to = 'home', from } = {}) {
    if (!state) return
    const again = shown
    if (again) return this.show(to)
    shown = true
    page = to
    copied = false
    loan = {}
    asked = false
    if (to === 'share') screens()
    surface.hidden = false
    surface.scrollTop = 0
    render()
    anchor = rect(from)
    open(surface, { from: anchor, items: ITEMS })
    surface.focus({ preventScroll: true })
    clearInterval(ticking)
    ticking = setInterval(tick, 1000)
  },
  show(to) { go(to, to === 'home' ? -1 : 1) },
  async close() {
    if (!shown) return
    shown = false
    clearInterval(ticking)
    await close(surface, { to: anchor })
    if (shown) return
    surface.hidden = true
    told = 0
    send({ cmd: 'hide' })
  },
}
send({ cmd: 'ready' })
