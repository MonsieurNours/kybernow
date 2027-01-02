<!--
  La page des commandes en session (bar.html) : une fenêtre transparente que l'app pose sur toute l'image, et
  dont elle ne garde que ce que la page dessine (`bar_shape`) ; à côté, la souris va à l'ordinateur. Le flou du
  verre et les témoins sont tracés par l'app dans l'image : barre fermée, cette page dort.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { SessionDeck } from '$cristal/session'
  import { invoke, listen } from '../lib/api'
  import AsDisplay from './AsDisplay.svelte'
  import { Desk } from './desk.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { drawButton, drawButtonSigns, drawPinned, drawSigns, type Face, type Sign } from './signs'

  const desk = new Desk()
  let deck: SessionDeck
  const facts = $derived(desk.facts)

  // ── Ce que la page occupe ─────────────────────────────────────────────────
  type Spot = { x: number; y: number; width: number; height: number }
  const spot = (r: DOMRect): Spot => ({ x: r.x, y: r.y, width: r.width, height: r.height })
  let told = ''
  let quiet = 0
  /** Le verre au repos seulement : pendant un geste, la page le peint plus dense (session.css). */
  function shape(s?: { full: boolean; parts: DOMRect[] }) {
    if (s) last = s
    if (!last) return
    const glass = [...document.querySelectorAll<HTMLElement>('.ks-barre,.ks-pan,.ks-avis,.ks-carte')]
      .filter((e) => !e.inert && !('knFront' in e.dataset) && !e.getAnimations().length)
      .map((e) => {
        const c = getComputedStyle(e)
        const notice = e.classList.contains('ks-avis')
        return {
          ...spot(e.getBoundingClientRect()),
          cut: notice ? 12 : e.classList.contains('ks-carte') ? 22 : 16,
          radii: [c.borderTopLeftRadius, c.borderTopRightRadius, c.borderBottomRightRadius, c.borderBottomLeftRadius].map((v) => parseFloat(v) || 0),
        }
      })
    const bar = document.querySelector<HTMLElement>('.ks-barre:not(.col)')
    const now = { full: last.full, parts: last.parts.map(spot), glass, bar: bar?.offsetWidth ?? null }
    const key = JSON.stringify(now)
    if (key !== told) {
      told = key
      void invoke('bar_shape', { shape: now })
    }
    // Un geste court encore : on relit quand il finit.
    clearTimeout(quiet)
    if (document.querySelector('[data-kn-front]') || document.getAnimations().some((a) => a.playState === 'running' && a.effect?.getComputedTiming().iterations !== Infinity)) quiet = window.setTimeout(() => shape(), 60)
  }
  let last: { full: boolean; parts: DOMRect[] } | null = null

  function idle() {
    last = null
    told = ''
    clearTimeout(quiet)
    void invoke('bar_hide', { id: desk.id, focus: document.hasFocus() })
  }

  // ── La barre repart quand le pointeur la quitte ───────────────────────────
  let leaving = 0
  let over = false
  function enter() {
    over = true
    clearTimeout(leaving)
  }
  function leave() {
    over = false
    clearTimeout(leaving)
    leaving = window.setTimeout(() => {
      // Jamais panneau ouvert, ni en colonne, ni pendant qu'on s'en sert au clavier.
      if (over || !deck.isOpen() || deck.current() || desk.handle || document.activeElement?.matches(':focus-visible')) return
      deck.closeBar()
    }, 400)
  }

  // ── Les témoins, les chiffres et le bouton, tracés par l'app dans l'image ──
  const pinned = $derived(desk.figuresPinned)
  const drawn = new Map<string, string>()
  $effect(() => {
    for (const id of Object.keys(desk.live)) {
      const signs = desk.signsOf(id)
      const figures = id === desk.id ? pinned : null
      const key = JSON.stringify([signs, figures])
      if (drawn.get(id) === key) continue
      drawn.set(id, key)
      void trace(id, signs, figures, () => drawn.get(id) === key)
    }
    for (const id of drawn.keys()) if (!(id in desk.live)) drawn.delete(id)
  })
  const faces = new Map<string, Promise<Face>>()
  async function trace(id: string, signs: Sign[], figures: string[] | null, still: () => boolean) {
    // La session n'a pas encore sa fenêtre : l'app rend 0, on repasse à sa première image.
    const { scale, button } = await invoke<{ scale: number; button: boolean }>('bar_scale', { id })
    if (!scale || !still()) return void (scale || drawn.delete(id))
    const own = signs.filter((s) => s.tone !== 'averti')
    // Avec le bouton flottant, les signes lui sont accolés.
    const [a, b] = await Promise.all([own.length && !button ? drawSigns(own, scale) : null, figures ? drawPinned(figures, scale) : null])
    if (!still()) return
    void invoke('bar_signs', { id, signs: a, pinned: b })
    if (!button) return
    const tint = tintOf(id) === 'glacier' ? 'glacier' : 'spectre'
    const face = `${tint} ${scale}`
    if (!faces.has(face)) faces.set(face, drawButton(tint, scale))
    const { plates, mark } = await faces.get(face)!
    if (still()) void invoke('bar_button', { id, plates, mark, signs: signs.length ? drawButtonSigns(signs, scale) : null })
  }
  // Un enregistrement compte les secondes, même page endormie.
  $effect(() => {
    if (!Object.values(desk.live).some((v) => v.recording?.active)) return
    const t = setInterval(() => (desk.now = Date.now()), 1000)
    return () => clearInterval(t)
  })
  /** Tout se redessine : première image, menu de session changé, autre échelle d'écran. */
  const again = (id: string) => {
    drawn.delete(id)
    desk.now = Date.now()
    desk.touch(id)
  }

  /** La page a le clavier sans que rien n'y ait le focus (un clic à côté d'une commande) : Échap ferme quand même. */
  function keydown(e: KeyboardEvent) {
    desk.stay()
    if (e.target === document.body && !e.defaultPrevented) deck.key(e)
    if (!e.defaultPrevented) void desk.key(e)
  }

  let wasOpen = false
  function changed(s: { full: boolean; parts: DOMRect[] }) {
    const open = deck.isOpen()
    desk.looks(open && deck.current() === 'computer' && !desk.near)
    // Refermée : le clavier revient à la session sans attendre la fin du geste.
    if (wasOpen && !open && !desk.card) void invoke('bar_closed', { id: desk.id, focus: document.hasFocus() })
    wasOpen = open
    shape(s)
  }

  onMount(() => {
    desk.deck = {
      openBar: (p) => deck.openBar(p),
      closeBar: () => deck.closeBar(),
      show: (p) => deck.show(p),
      isOpen: () => deck.isOpen(),
      current: () => deck.current(),
      notify: (n, after) => deck.notify(n, after),
      endNotice: (only) => deck.endNotice(only),
      pad: (k) => deck.pad(k),
    }
    const stop = desk.start()
    const close = listen<string>('bar-close', (id) => id === desk.id && deck.closeBar())
    const signs = listen<string>('bar-again', again)
    const moved = () => shape()
    // Dessinée une fois, polices comprises : l'app peut l'endormir.
    void document.fonts.ready.then(() => requestAnimationFrame(() => requestAnimationFrame(() => void invoke('bar_ready'))))
    addEventListener('resize', moved)
    return () => {
      stop()
      removeEventListener('resize', moved)
      void close.then((f) => f())
      void signs.then((f) => f())
    }
  })
</script>

<!-- Un geste ici, que la session ne voit pas : la personne est là. Jamais un simple mouvement, qui peut trembler. -->
<svelte:window onkeydown={keydown} onpointerdown={desk.stay} onwheel={desk.stay} />
<svelte:document onmouseenter={enter} onmouseleave={leave} onmousemove={enter} />

{#if desk.near && !desk.card}
  <AsDisplay {...desk.near} stirred={desk.stirred} onstop={desk.stopDisplay} onrect={(r) => shape({ full: false, parts: r ? [r] : [] })} onidle={idle} />
{/if}

<SessionDeck
  bind:this={deck}
  {facts}
  ask={desk.ask}
  card={desk.card}
  shortcuts={desk.sheet}
  onshortcuts={desk.shortcuts}
  dim={desk.dim}
  handle={desk.handle}
  glass="native"
  onshape={changed}
  onidle={idle}
/>
