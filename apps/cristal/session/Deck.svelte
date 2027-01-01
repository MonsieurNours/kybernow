<!--
  Les commandes en session, posées sur toute l'image : la barre, le panneau ouvert, l'avis, la fenêtre
  du centre. La page est transparente ; ce qui n'est pas dessiné laisse voir l'image et, par `onshape`,
  laisse passer la souris.

  Tout s'ouvre depuis sa commande et y retourne (docs/mouvement.md). Une valeur qui change ne rejoue
  jamais une entrée. Le bord haut et le bouton flottant appartiennent à l'app : elle les dessine et
  appelle `openBar` avec leur place (`from`).
-->
<script lang="ts">
  import { flushSync, onMount, setContext, tick, untrack } from 'svelte'
  import { close as shut, isCalm, open as front, swap } from '../../../brand/v3/produits/web/mouvement.js'
  import { nearest, trap, type Direction } from '../lib/keys'
  import { lang, tx } from '../lib/texts.svelte'
  import Bar from './Bar.svelte'
  import Btn from './Btn.svelte'
  import Combo from './Combo.svelte'
  import Computer from './Computer.svelte'
  import Controls from './Controls.svelte'
  import Ask from './Ask.svelte'
  import { PANELS, type Asks, type CardFacts, type NoticeFacts, type Panel, type SessionFacts, type ShortcutFacts, type SubPage } from './facts'
  import Ic from './Ic.svelte'
  import Leave from './Leave.svelte'
  import Menu from './Menu.svelte'
  import Picture from './Picture.svelte'
  import PictureOther from './PictureOther.svelte'
  import Share from './Share.svelte'
  import Shortcuts from './Shortcuts.svelte'
  import Sound from './Sound.svelte'
  import Stats from './Stats.svelte'

  export type Spot = { left: number; top: number; width: number; height: number }

  let {
    facts,
    ask,
    card = null,
    shortcuts = null,
    onshortcuts,
    dim = false,
    held = [],
    handle = null,
    onshape,
    onidle,
    onstate,
    glass = 'css',
    touch = false,
  }: {
    facts: SessionFacts
    ask: Asks
    /** Une fenêtre au centre : la barre se ferme, il faut répondre. */
    card?: CardFacts | null
    /** La liste des raccourcis ; l'app la demande au cœur (`onshortcuts`). */
    shortcuts?: ShortcutFacts | null
    onshortcuts: (open: boolean) => void
    /** L'image se relance : elle s'assombrit un instant. */
    dim?: boolean
    /** Les touches de la combinaison tenues sur la manette. */
    held?: number[]
    /** Le bouton flottant, en points ; nul : la barre est en haut. */
    handle?: Spot | null
    /** Ce que la page occupe (`full` : toute l'image), à chaque changement. */
    onshape?: (s: { full: boolean; parts: DOMRect[] }) => void
    /** Plus rien à l'écran. */
    onidle?: () => void
    /** La barre s'est ouverte ou refermée, ou montre un autre panneau. */
    onstate?: (open: boolean, panel: Panel | null) => void
    /** `native` : l'app floute elle-même l'image sous le verre. */
    glass?: 'css' | 'native'
    /** Au toucher : un tiroir au bord droit (en bas, téléphone debout), dont chaque panneau est une page. `handle` : la poignée. */
    touch?: boolean
  } = $props()

  /** Le nom de chaque panneau, pour un lecteur d'écran : celui de sa commande. */
  const NAMES: Record<Panel, string> = { computer: 'group.computer', stats: 'group.statistics', picture: 'group.picture', sound: 'group.sound', controls: 'group.controls', share: 'group.share', leave: 'common.disconnect' }

  // Une page garde sa forme du début à la fin : au toucher ou au pointeur.
  if (untrack(() => touch)) setContext('ks-drawer', { close: () => closeBar() })

  const FRONT = untrack(() => (touch ? 0 : 16))
  const CARD = 22
  const ITEMS = '.ks-tete>*,.ks-corps:not(.deux)>*,.ks-corps.deux>*>*,.ks-g>*,.ks-d>*,.ks-couture,.ks-t1>*,.ks-t2>*,.ks-t4>*,.ks-t5>*,&>.ks-b,.ks-t3>*'
  const items = (el: HTMLElement) => ITEMS.replace('&>', el === bar ? ':scope>' : '.none>')

  let root: HTMLElement
  let bar: HTMLElement = $state()!
  let pan: HTMLElement = $state()!
  let note: HTMLElement = $state()!
  let centre: HTMLElement = $state()!

  let open = $state(false)
  let panel: Panel | null = $state(null)
  let sub: SubPage | null = $state(null)
  /** Ce qui est dans la page : une surface qui se ferme y reste le temps de son geste. */
  let barThere = $state(false)
  let drawn: Panel | null = $state(null)
  let drawnSub: SubPage | null = $state(null)
  let width = $state(1280)
  const column = $derived(!touch && facts.menu === 'button')
  const narrow = $derived(touch || width < 1060)
  const wide = $derived(drawn === 'stats' || drawn === 'controls' ? facts.bar.role !== 'console' : drawn === 'picture' && facts.bar.role === 'host' && !narrow)

  let turns = { bar: 0, pan: 0, note: 0, card: 0 }
  const still = () => tick().then(() => onshape && shape())
  const rect = (r: Spot) => DOMRect.fromRect({ x: r.left, y: r.top, width: r.width, height: r.height })
  /** D'où naît la barre : le trait du bord haut, ou le bouton flottant. */
  const source = () => rect((column || touch) && handle ? handle : { left: width / 2 - 110, top: 0, width: 220, height: 14 })
  const command = (p: Panel | null) => (p ? bar?.querySelector<HTMLElement>(`[data-pan=${p}]`) : null)

  // ── La barre ──────────────────────────────────────────────────────────────
  /** `keyed` : ouverte au clavier ou à la manette, sa première commande prend le focus. */
  export function openBar(to?: Panel, keyed = false) {
    if (card) return
    if (!open) {
      padded = keyed
      const fresh = !barThere
      open = barThere = true
      panel = sub = null
      if (touch) drawn = drawnSub = null
      flushSync()
      turns.bar++
      bar.inert = false
      if (fresh) fit()
      placeColumn()
      front(bar, { from: source(), chamfer: FRONT, items: items(bar) })
      endNotice()
      still()
    }
    if (to) show(to)
    else if (keyed && !bar.contains(document.activeElement)) reach(reachable(bar)[0])
  }
  export function closeBar() {
    if (!open) return
    const had = root.contains(document.activeElement) && !centre?.contains(document.activeElement)
    if (touch) panel = sub = null
    else if (panel) leavePanel()
    open = false
    const n = ++turns.bar
    bar.inert = true
    if (had) (document.activeElement as HTMLElement | null)?.blur()
    void shut(bar, { to: source(), chamfer: FRONT }).then(() => {
      if (n !== turns.bar) return
      barThere = false
      if (touch) drawn = drawnSub = null
      rest()
    })
    still()
  }
  export const isOpen = () => open
  export const current = () => panel
  // D'où que vienne le geste (bord haut, clic à côté, manette), l'app le sait.
  $effect(() => {
    const now = [open, panel] as const
    untrack(() => onstate?.(...now))
  })

  /** Fenêtre étroite : les états se retirent d'abord, jamais les commandes. */
  function fit() {
    if (!bar || column || touch) return
    const c = bar.classList
    c.remove('serre1', 'serre', 'serre2')
    bar.style.maxWidth = 'none'
    for (const x of ['serre1', 'serre', 'serre2']) {
      if (bar.offsetWidth <= root.clientWidth) break
      c.add(x)
    }
    bar.style.maxWidth = ''
  }
  /** La colonne s'ouvre du côté libre : à côté si le bouton tient un bord gauche ou droit, dessous ou dessus sinon. */
  function placeColumn() {
    if (!bar) return
    if (!column || !handle) {
      bar.style.left = bar.style.top = ''
      return
    }
    const W = root.clientWidth
    const H = root.clientHeight
    const { offsetWidth: w, offsetHeight: h } = bar
    const { left: x, top: y, width: size } = handle
    const px = (x - 12) / Math.max(1, W - 24 - size)
    const py = (y - 12) / Math.max(1, H - 24 - size)
    const side = px < 0.02 ? 'right' : px > 0.98 ? 'left' : py < 0.5 ? 'below' : 'above'
    const across = side === 'below' || side === 'above'
    /** La place d'un panneau à côté de la colonne. */
    const beside = 28 * 15 + 8 + 12
    let l: number
    let t: number
    if (across && h <= (side === 'below' ? H - y - size - 8 : y - 8) - 12) {
      l = x + size / 2 - w / 2
      l = x + size / 2 < W / 2 ? Math.min(l, W - w - beside) : Math.max(l, beside)
      t = side === 'below' ? y + size + 8 : y - h - 8
    } else {
      const right = side === 'right' || (across && x < W / 2)
      l = right ? x + size + 8 : x - w - 8
      t = py > 0.5 ? y + size - h : y
    }
    bar.style.left = `${clamp(l, 12, W - w - 12)}px`
    bar.style.top = `${clamp(t, 12, Math.max(12, H - h - 12))}px`
  }
  const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v))

  // ── Les panneaux ──────────────────────────────────────────────────────────
  /** Où le panneau se pose : sous sa commande, sans sortir de l'image ; à côté de la colonne. */
  function place() {
    const b = command(panel)
    if (!pan || !b) return
    const W = root.clientWidth
    const edge = 12
    let x: number
    let y = ''
    if (column) {
      const l = bar.offsetLeft
      const free = W - l - bar.offsetWidth - 8 - edge
      const right = free >= pan.offsetWidth || free >= l - 8 - edge
      let t = -bar.scrollTop
      for (let n: HTMLElement | null = b; n && n !== root; n = n.offsetParent as HTMLElement | null) t += n.offsetTop
      x = right ? l + bar.offsetWidth + 8 : l - pan.offsetWidth - 8
      y = `${clamp(Math.max(t - 10, bar.offsetTop), edge, Math.max(edge, root.clientHeight - pan.offsetHeight - edge))}px`
    } else {
      x = b.offsetWidth / 2 - pan.offsetWidth / 2
      for (let n: HTMLElement | null = b; n && n !== root; n = n.offsetParent as HTMLElement | null) x += n.offsetLeft
    }
    pan.style.left = `${clamp(x, edge, Math.max(edge, W - pan.offsetWidth - edge))}px`
    pan.style.top = y
  }
  const has = (p: Panel) =>
    ({
      computer: facts.computer,
      stats: facts.stats,
      picture: facts.picture ?? facts.guestPicture ?? facts.friendPicture ?? facts.consolePicture,
      sound: facts.sound,
      controls: facts.controls ?? facts.consoleControls,
      share: facts.share,
      leave: facts.leave,
    })[p]

  export function show(to: Panel, page: SubPage | null = null, enter = true) {
    if (!has(to)) return
    if (!open) openBar()
    const was = panel
    const wasSub = sub
    const direction = was === to ? (page ? 1 : -1) : PANELS.indexOf(to) >= PANELS.indexOf(was ?? to) ? 1 : -1
    panel = to
    sub = page
    if (was === to && wasSub === page) return
    if (touch) return turnDrawer(to, page, was === to ? direction : 1)
    if (!was) {
      drawn = to
      drawnSub = page
      flushSync()
      turns.pan++
      pan.inert = false
      place()
      front(pan, { from: command(to), chamfer: FRONT, items: items(pan) })
      if (note?.classList.contains('la')) note.classList.add('pied')
    } else turnPage(to, page, direction)
    if (enter) first(pan)
    still()
  }
  /** Le tiroir garde sa place : seule la page change. */
  function turnDrawer(to: Panel | null, page: SubPage | null, direction: 1 | -1) {
    swap(
      bar,
      () => {
        bar.getAnimations().forEach((a) => a.cancel())
        flushSync(() => {
          drawn = to
          drawnSub = page
        })
      },
      { direction, items: items(bar) },
    )
    if (direction > 0) bar.querySelector<HTMLElement>('.ks-x')?.focus({ preventScroll: true })
    still()
  }
  /** Une page remplace l'autre : la surface glisse et change de taille, la neuve entre du bon côté. */
  function turnPage(to: Panel, page: SubPage | null, direction: 1 | -1) {
    const from = getComputedStyle(pan)
    const l = parseFloat(from.left) || 0
    const t = parseFloat(from.top) || 0
    const scrolled = pan.querySelector(':scope > .ks-corps')?.scrollTop ?? 0
    swap(
      pan,
      () => {
        pan.getAnimations().forEach((a) => a.cancel())
        flushSync(() => {
          drawn = to
          drawnSub = page
        })
        place()
      },
      { direction, items: items(pan) },
    )
    const ghost = pan.querySelector(':scope > .kn-ghost .ks-corps')
    if (ghost) ghost.scrollTop = scrolled
    if (isCalm()) return
    const moved: Record<string, string[]> = {}
    const l1 = parseFloat(pan.style.left) || 0
    const t1 = parseFloat(pan.style.top)
    if (Math.abs(l1 - l) > 1) moved.left = [`${l}px`, `${l1}px`]
    if (column && Math.abs(t1 - t) > 1) moved.top = [`${t}px`, `${t1}px`]
    if (Object.keys(moved).length) pan.animate(moved, { duration: 260, easing: 'cubic-bezier(.2,.9,.1,1)' })
  }
  /** La première commande d'un panneau ; dans un choix, celle qui est cochée ; « Fermer » quand toutes ses réponses mettent fin à quelque chose. */
  function first(x: HTMLElement) {
    const close = x.querySelector('[data-ends]') && x.querySelector<HTMLElement>('.ks-x')
    if (close) return close.focus({ preventScroll: true })
    const el = x.querySelector<HTMLElement>('.ks-corps [aria-checked=true],.ks-corps button:not([disabled]),.ks-corps input')
    ;(el?.closest('[role=radiogroup]')?.querySelector<HTMLElement>('[aria-checked=true]') ?? el)?.focus({ preventScroll: true })
  }

  function leavePanel() {
    const p = panel
    panel = sub = null
    const n = ++turns.pan
    pan.inert = true
    void shut(pan, { to: command(p), chamfer: FRONT }).then(() => {
      if (n !== turns.pan) return
      drawn = drawnSub = null
      still()
    })
  }
  export function closePanel() {
    if (!panel) return closeBar()
    if (sub) {
      const from = sub
      show(panel, null, false)
      ;(touch ? bar : pan).querySelector<HTMLElement>(`[data-to=${from}]`)?.focus({ preventScroll: true })
      return
    }
    const p = panel
    if (touch) {
      panel = null
      turnDrawer(null, null, -1)
    } else leavePanel()
    command(p)?.focus({ preventScroll: true })
    still()
  }
  const choose = (p: Panel) => (panel === p ? closePanel() : show(p))

  // ── Les avis ──────────────────────────────────────────────────────────────
  let notice: NoticeFacts | null = $state.raw(null)
  let queue: NoticeFacts[] = []
  let noticeTimer = 0
  const noticePlace = () => (touch ? (notice?.low ? 'pied' : '') : notice?.low || (open && panel) ? 'pied' : open && !column ? 'sous' : column && handle && handle.top < 24 && Math.abs(handle.left - width / 2) < width * 0.42 ? 'pied' : '')
  let where = $state('')

  /** Un avis bref, un seul à la fois ; `after` : à la suite de celui qui se lit. */
  export function notify(n: NoticeFacts, after = false) {
    if (after && notice) return void queue.push(n)
    clearTimeout(noticeTimer)
    const change = () => {
      notice = n
      noticeAt = performance.now()
      where = noticePlace()
    }
    if (notice && !note.inert) swap(note, () => flushSync(change), { items: ':scope>*' })
    else {
      turns.note++
      flushSync(change)
      note.inert = false
      front(note, { chamfer: 12, items: ':scope>*' })
    }
    noticeTimer = window.setTimeout(() => endNotice(), n.ms ?? 4200)
    still()
  }
  /** `only` : cet avis-là, s'il se lit encore. */
  export function endNotice(only?: NoticeFacts) {
    if (only) queue = queue.filter((n) => n !== only)
    if (only && notice !== only) return
    clearTimeout(noticeTimer)
    if (!notice || note.inert) return
    const next = queue.shift()
    if (next) return notify(next)
    const n = ++turns.note
    note.inert = true
    void shut(note, { chamfer: 12 }).then(() => {
      if (n !== turns.note) return
      notice = null
      rest()
    })
  }
  const refuse = (why: string) => notify({ text: why, icon: 'aide' })

  // ── Au centre ─────────────────────────────────────────────────────────────
  type Middle = { kind: 'card'; card: CardFacts } | { kind: 'shortcuts'; shortcuts: ShortcutFacts }
  let middle: Middle | null = $state.raw(null)
  let back: HTMLElement | null = null
  const wanted = $derived<Middle | null>(card ? { kind: 'card', card } : shortcuts ? { kind: 'shortcuts', shortcuts } : null)
  $effect(() => {
    const w = wanted
    untrack(() => (w ? putMiddle(w) : endMiddle()))
  })
  /** Une fenêtre ou un avis peut arriver sous un appui déjà parti : ses boutons ne prennent rien pendant une demi-seconde
   * (docs/link-ui.md). « Vous êtes toujours là ? », lui, répond tout de suite. */
  const TOO_SOON = 500
  let middleAt = -Infinity
  let noticeAt = -Infinity
  const press = (at: number, run: () => void) => performance.now() - at >= TOO_SOON && run()
  function putMiddle(w: Middle) {
    const same = middle && !centre.inert && middle.kind === w.kind && (w.kind === 'shortcuts' || (middle.kind === 'card' && middle.card.kind === w.card.kind))
    if (same) return void (middle = w)
    const from = w.kind === 'shortcuts' && document.activeElement !== document.body && root.contains(document.activeElement) ? document.activeElement : null
    back = from as HTMLElement | null
    if (w.kind === 'card') {
      endNotice()
      closeBar()
    }
    turns.card++
    middle = w
    middleAt = w.kind === 'card' && w.card.kind !== 'away' ? performance.now() : -Infinity
    flushSync()
    centre.inert = false
    front(centre.firstElementChild as HTMLElement, { from, chamfer: CARD, items: '.ks-carte>:not(.ks-corps),.ks-corps section' })
    centre.querySelector<HTMLElement>('.ks-bt.pr,.ks-x')?.focus({ preventScroll: true })
    still()
  }
  function endMiddle() {
    if (!middle || centre.inert) return
    const n = ++turns.card
    centre.inert = true
    void shut(centre.firstElementChild as HTMLElement, { chamfer: CARD }).then(() => {
      if (n !== turns.card) return
      middle = null
      rest()
    })
    if (back?.isConnected && open) back.focus({ preventScroll: true })
  }

  // ── Le reste ──────────────────────────────────────────────────────────────
  function rest() {
    flushSync()
    still()
    if (!barThere && !drawn && !notice && !middle) onidle?.()
  }
  /** Un panneau, la colonne ou une fenêtre au centre : un clic à côté leur revient, la page prend toute l'image. */
  const covers = $derived(open && (touch || !!panel || column))
  function shape() {
    const parts = [barThere && bar, drawn && pan, notice && note].filter((x): x is HTMLElement => !!x).map((x) => x.getBoundingClientRect())
    onshape?.({ full: covers || !!middle || dim || !!drawn, parts })
  }
  $effect(() => {
    void covers
    void dim
    void middle
    if (onshape) untrack(still)
  })

  // Une valeur change de longueur, la langue, une police ou la fenêtre : la barre se resserre, le panneau reste sous sa commande.
  const text = $derived(JSON.stringify(facts.bar) + lang() + facts.menu)
  $effect(() => {
    void text
    void drawn
    void width
    if (!barThere) return
    fit()
    placeColumn()
    untrack(() => pan && panel && !pan.querySelector('.kn-ghost') && place())
    untrack(still)
  })
  onMount(() => {
    const seen = new ResizeObserver(() => (width = root.clientWidth))
    seen.observe(root)
    const fonts = () => {
      fit()
      placeColumn()
      if (panel && pan) place()
    }
    document.fonts?.addEventListener('loadingdone', fonts)
    return () => {
      seen.disconnect()
      document.fonts?.removeEventListener('loadingdone', fonts)
      clearTimeout(noticeTimer)
    }
  })
  // Le panneau change de taille (un détail se déplie, une liste s'allonge) : il reste dans l'image.
  $effect(() => {
    if (!drawn || !pan) return
    const seen = new ResizeObserver(() => {
      if (!pan.getAnimations().length) place()
      still()
    })
    seen.observe(pan)
    return () => seen.disconnect()
  })

  /** Le clavier ou la manette conduit : la commande choisie se voit toujours (le navigateur, lui, ne le devine pas d'un
   * raccourci ni d'une manette), jusqu'au prochain geste à la souris. */
  let padded = $state(false)
  // ── La manette ────────────────────────────────────────────────────────────
  const reachable = (el: HTMLElement) => [...el.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),a[href]')].filter((x) => x.getClientRects().length > 0 && !x.closest('[inert]') && !(el === bar && x.ariaDisabled === 'true'))
  const reach = (el: HTMLElement | null | undefined) => {
    el?.focus({ preventScroll: true })
    el?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
  /** La croix va à la commande la plus proche, règle un curseur ; Croix ou A choisit, Rond ou B remonte d'un niveau. */
  export function pad(k: Direction | 'accept' | 'back') {
    padded = true
    const a = document.activeElement as HTMLElement | null
    // Au toucher, le panneau est une page du tiroir.
    const beside = panel && !touch
    const layer = middle ? centre : beside ? pan : open ? bar : null
    if (!layer) return
    if (k === 'back') return leaveLevel()
    const at = a && (layer.contains(a) || (!middle && bar?.contains(a))) && a !== layer ? a : null
    if (!at) return middle ? reach(centre.querySelector<HTMLElement>('.ks-bt.pr,.ks-x')) : beside ? first(pan) : reach(reachable(bar)[0])
    if (k === 'accept') return at.click()
    if (at instanceof HTMLInputElement && at.type === 'range' && (k === 'left' || k === 'right')) {
      if (k === 'right') at.stepUp()
      else at.stepDown()
      for (const name of ['input', 'change']) at.dispatchEvent(new Event(name, { bubbles: true }))
      return
    }
    // Un panneau est ouvert : la croix passe de l'un à l'autre, jamais au travers.
    const here = layer.contains(at) ? layer : bar
    if (here === bar && beside && k === (column ? 'right' : 'down')) return first(pan)
    const next = nearest(reachable(here).filter((x) => x !== at), at.getBoundingClientRect(), k)
    if (next) reach(next)
    else if (here === pan && k === (column ? 'left' : 'up')) reach(command(panel))
  }
  function leaveLevel() {
    if (middle) {
      if (middle.kind === 'shortcuts') onshortcuts(false)
    } else if (panel) closePanel()
    else closeBar()
  }

  /** Aussi appelée par l'app quand la page a le clavier et que rien n'y a le focus. */
  export function key(e: KeyboardEvent) {
    const a = document.activeElement as HTMLElement | null
    if (e.key === 'Escape') {
      if (!open && !middle) return
      e.preventDefault()
      return leaveLevel()
    }
    if (middle) {
      // Une touche tenue depuis l'image ne finit pas par choisir.
      if (e.repeat && e.key === 'Enter' && middleAt > 0) e.preventDefault()
      return trap(centre, e)
    }
    const d = ({ ArrowRight: 'right', ArrowDown: 'down', ArrowLeft: 'left', ArrowUp: 'up' } as Record<string, Direction>)[e.key]
    if (!d || !a || !bar?.contains(a)) return
    e.preventDefault()
    pad(d)
  }
  // Le tiroir se repousse vers la droite.
  let swipe: [number, number] | null = null
  const swiping = (e: PointerEvent) => (swipe = touch && !(e.target as Element).closest('input') ? [e.clientX, e.clientY] : null)
  function swiped(e: PointerEvent) {
    if (swipe && e.clientX - swipe[0] > 70 && Math.abs(e.clientY - swipe[1]) < 50) closeBar()
    swipe = null
  }
  const shortcutsAsked = () => onshortcuts(true)
</script>

{#snippet page()}
  {#if drawn === 'picture'}
    {#if facts.picture}<Picture facts={facts.picture} {narrow} {ask} {refuse} onclose={closePanel} />{:else}<PictureOther guest={facts.guestPicture} friend={facts.friendPicture} game={facts.consolePicture} {narrow} {ask} {refuse} onclose={closePanel} />{/if}
  {:else if drawn === 'sound' && facts.sound}<Sound facts={facts.sound} {ask} {refuse} onclose={closePanel} />
  {:else if drawn === 'controls'}<Controls facts={facts.controls} game={facts.consoleControls} {ask} {refuse} onclose={closePanel} onshortcuts={shortcutsAsked} />
  {:else if drawn === 'computer' && facts.computer}<Computer name={facts.bar.name} facts={facts.computer} sub={drawnSub} onsub={(p) => show('computer', p)} {ask} onclose={() => (sub = null, closePanel())} />
  {:else if drawn === 'stats' && facts.stats}<Stats facts={facts.stats} game={facts.bar.role === 'console'} {ask} onclose={closePanel} />
  {:else if drawn === 'share' && facts.share}<Share name={facts.bar.name} facts={facts.share} {ask} onclose={closePanel} />
  {:else if drawn === 'leave' && facts.leave}<Leave name={facts.bar.name} label={facts.bar.leave} facts={facts.leave} {ask} onclose={closePanel} />{/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="ks"
  class:relance={dim}
  class:padded
  class:natif={glass === 'native'}
  data-app={touch ? 'tactile' : undefined}
  data-theme="dark"
  data-tint={facts.bar.tint}
  data-link={facts.bar.link}
  bind:this={root}
  onkeydown={key}
  onpointermove={() => (padded = false)}
>
  <div class="ks-coupure" aria-hidden="true"><i></i></div>
  <!-- Fermé à la fin du geste : plus tôt, le doigt ou le bouton se lèverait sur l'image, et l'ordinateur recevrait un clic. -->
  {#if covers}<div class="ks-fond" onclick={closeBar} oncontextmenu={(e) => (e.preventDefault(), closeBar())}></div>{/if}
  {#if notice}
    {@const n = notice}
    <div class={n.ask ? `ks-demande ${n.ask.brief ? 'bref' : ''}` : `ks-avis la ${n.tone ?? ''} ${where}`} role={n.ask && n.buttons ? 'alertdialog' : 'status'} aria-label={n.ask ? n.title?.replace('{t}', '') : undefined} bind:this={note}>
    {#if n.ask}<Ask facts={n} onanswer={(run) => (endNotice(), run())} />
    {:else}
      {#if n.icon}<Ic name={n.icon} />{/if}
      <div>{#if n.title}<b>{n.title}</b>{/if}<span>{#if n.pads}<Combo text={n.text} keys={n.pads} {held} />{:else}{n.text}{/if}</span></div>
      {#each n.buttons ?? [] as b (b.label)}<Btn label={b.label} class={b.primary ? 'pr' : ''} onclick={() => press(noticeAt, () => (endNotice(), b.run()))} />{/each}
    {/if}
    </div>
  {/if}
  {#if barThere}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="ks-barre" class:col={column} class:dedans={touch && !!drawn} role={touch ? 'dialog' : 'toolbar'} aria-label={tx('session', touch && drawn ? NAMES[drawn] : 'common.sessionBar')} tabindex="-1" bind:this={bar} onpointerdown={swiping} onpointerup={swiped}>
      {#if !touch}<Bar facts={facts.bar} {column} {panel} onpanel={choose} {ask} {refuse} />{:else if drawn}{@render page()}{:else}<Menu facts={facts.bar} onpanel={show} onclose={closeBar} {ask} {refuse} />{/if}
    </div>
  {/if}
  {#if drawn && !touch}
    <section class="ks-pan" class:large={wide} aria-label={tx('session', NAMES[drawn])} data-p={drawn} bind:this={pan}>{@render page()}</section>
  {/if}
  {#if middle}
    {@const m = middle}
    <div class="ks-modal" data-m={m.kind} bind:this={centre} onclick={(e) => e.target === e.currentTarget && m.kind === 'shortcuts' && onshortcuts(false)}>
      {#if m.kind === 'shortcuts'}
        <div class="ks-carte ks-racc" role="dialog" aria-label={tx('session', 'common.shortcuts')}><Shortcuts facts={m.shortcuts} onclose={() => onshortcuts(false)} /></div>
      {:else}
        {@const c = m.card}
        <div class="ks-carte" role="alertdialog" aria-label={c.title}>
          <h2>{c.title}</h2>
          <p>{c.text}</p>
          {#if c.recording !== undefined}<p class="ks-tps"><Ic name="rond" /><span class="ks-m">{c.recording}</span></p>{/if}
          {#if c.left}
            <p class="ks-dec ks-m" class:tard={c.left.seconds <= 30} aria-hidden="true">{Math.floor(c.left.seconds / 60)}:{String(c.left.seconds % 60).padStart(2, '0')}</p>
            <i class="ks-jauge"><u style:transform="scaleX({c.left.seconds / c.left.of})"></u></i>
          {/if}
          {#if c.state}<p class="ks-essai" role="status">{c.state}</p>{/if}
          <div class="ks-pied">{#each c.buttons as b (b.label)}<Btn label={b.label} class={b.primary ? 'pr' : ''} onclick={() => press(middleAt, b.run)} />{/each}</div>
        </div>
      {/if}
    </div>
  {/if}
</div>
