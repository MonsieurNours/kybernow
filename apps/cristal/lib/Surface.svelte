<!--
  Tout ce qui s'ouvre : menu, feuille, dialogue. La surface naît de sa commande (`from`) et y repart
  (docs/mouvement.md) ; elle garde le clavier tant qu'elle est ouverte et le rend à sa commande.

  Elle se montre dans la couche supérieure du navigateur : une page longue, un conteneur qui découpe ou qui
  défile n'y changent rien. `place` la pose : `dialog` au milieu (feuille en bas sur un téléphone), `menu` à
  côté de sa commande, `sheet` en bas ; sans `place`, `class` et `style` le font, dans le repère de la fenêtre.
  Trop haute, elle défile.

  `open` passe à faux dès le geste : la surface se retire seule à la fin de sa fermeture, et repart d'où
  elle est si on la rouvre entre-temps. La page derrière ne répond plus. `veil` : elle s'assombrit aussi ;
  avec ou sans, un clic à côté ferme. Échap ferme, sauf `hold` (une question à laquelle il faut répondre).
-->
<script lang="ts">
  import { onDestroy, tick, untrack, type Snippet } from 'svelte'
  import { close, isCalm, open as front } from '../../../brand/v3/produits/web/mouvement.js'
  import { focusable, step, trap } from './keys'
  import { beside, hide, take } from './layer'

  type Named = { label: string; labelledby?: undefined } | { label?: undefined; labelledby: string }

  let {
    open,
    onclose,
    role = 'dialog',
    label,
    labelledby,
    describedby,
    from,
    place,
    veil = true,
    hold = false,
    focus,
    items,
    chamfer = 0,
    back,
    class: cls = '',
    style,
    el = $bindable(null),
    children,
  }: Named & {
    open: boolean
    onclose: () => void
    role?: 'dialog' | 'menu' | 'alertdialog'
    describedby?: string
    /** La commande d'où naît la surface, relue à la fermeture : la page derrière a pu se redessiner. */
    from?: () => Element | null | undefined
    place?: 'dialog' | 'menu' | 'sheet'
    veil?: boolean
    hold?: boolean
    /** Ce qui reçoit le focus à l'ouverture ; sans lui, la première commande. */
    focus?: string
    /** Ce que le front révèle ; sans lui, les enfants de la surface. */
    items?: string
    chamfer?: number
    /** Où rendre le focus, si ce n'est pas à la commande. */
    back?: () => HTMLElement | null | undefined
    class?: string
    style?: string
    el?: HTMLElement | null
    children: Snippet
  } = $props()

  let shown = $state(false)
  let layerEl: HTMLElement | null = $state(null)
  let veilEl: HTMLElement | null = $state(null)
  let turn = 0
  /** Ce qui avait le focus avant l'ouverture : il y revient si la commande n'est plus là. */
  let before: Element | null = null
  let release: (() => void) | null = null

  $effect(() => {
    if (open) untrack(appear)
    else untrack(() => shown && leave())
  })
  onDestroy(() => {
    turn++
    free()
  })

  function free() {
    release?.()
    release = null
  }

  async function appear() {
    const n = ++turn
    const fresh = !shown
    if (fresh) before = document.activeElement
    shown = true
    await tick()
    if (n !== turn || !el || !layerEl) return
    release ??= take(layerEl, { surface: el, key })
    pose()
    veilEl?.getAnimations().forEach((a) => a.cancel())
    if (fresh && !isCalm()) veilEl?.animate({ opacity: [0, 1] }, { duration: 180 })
    front(el, { from: from?.() ?? null, items, chamfer })
    const menu = role === 'menu' ? [...el.querySelectorAll<HTMLElement>('[role^=menuitem]:not([disabled])')] : null
    const first = (focus ? el.querySelector<HTMLElement>(focus) : null) ?? (menu ? (menu.find((x) => x.ariaChecked === 'true') ?? menu[0]) : focusable(el)[0]) ?? el
    first.focus({ preventScroll: true })
  }

  /** Rend le focus s'il est encore dans la surface, ou perdu ; jamais si la page l'a déjà mis ailleurs. */
  function giveBack() {
    const now = document.activeElement
    if (now && now !== document.body && !layerEl?.contains(now)) return
    for (const to of [back?.(), from?.(), before]) {
      if (!(to instanceof HTMLElement || to instanceof SVGElement) || !to.isConnected || to === document.body) continue
      to.focus({ preventScroll: true })
      if (document.activeElement === to) return
    }
  }

  async function leave() {
    const n = ++turn
    const command = from?.()
    free()
    giveBack()
    veilEl?.animate({ opacity: [Number(getComputedStyle(veilEl).opacity), 0] }, { duration: isCalm() ? 90 : 170, fill: 'forwards' })
    if (el) await close(el, { to: command ?? null, chamfer })
    if (n !== turn) return
    if (layerEl) hide(layerEl)
    shown = false
  }

  function pose() {
    if (!el || !layerEl) return
    layerEl.style.removeProperty('--kn-place-h')
    const r = el.getBoundingClientRect()
    const k = r.width / el.offsetWidth || 1
    const command = place === 'menu' ? from?.() : null
    if (!command) {
      // Posée par l'appelant : ce qui dépasserait de la fenêtre défile.
      const room = r.top < 0 ? r.bottom - 8 : r.bottom > innerHeight ? innerHeight - r.top - 8 : 0
      if (!place && room > 0) layerEl.style.setProperty('--kn-place-h', `${room / k}px`)
      return
    }
    const at = beside(command.getBoundingClientRect(), { width: el.offsetWidth * k, height: el.offsetHeight * k }, { width: innerWidth, height: innerHeight })
    layerEl.style.setProperty('--kn-place-x', `${at.x / k}px`)
    layerEl.style.setProperty('--kn-place-y', `${at.y / k}px`)
    layerEl.style.setProperty('--kn-place-h', `${at.height / k}px`)
  }

  /** Un clic à côté ferme ; un clic trop vif, là où le front n'est pas encore passé, non. */
  function aside(e: MouseEvent) {
    const r = el?.getBoundingClientRect()
    const within = r && e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom
    if (!hold && !within) onclose()
  }

  function key(e: KeyboardEvent) {
    if (!el || !open) return
    if (e.key === 'Escape' && !hold) {
      e.preventDefault()
      e.stopPropagation()
      onclose()
      return
    }
    if (role === 'menu' && e.key === 'Tab') {
      // Un menu n'a pas de tabulation : elle le ferme et continue depuis sa commande.
      e.stopPropagation()
      free()
      giveBack()
      onclose()
      return
    }
    trap(el, e)
    if (role !== 'menu' || !/^Arrow(Up|Down)$|^Home$|^End$/.test(e.key)) return
    e.preventDefault()
    e.stopPropagation()
    const all = [...el.querySelectorAll<HTMLButtonElement>('[role^=menuitem]')]
    const can = all.map((b) => !b.disabled)
    const at = all.indexOf(document.activeElement as HTMLButtonElement)
    const i = e.key === 'Home' ? step(can, -1, 1) : e.key === 'End' ? step(can, all.length, -1) : e.key === 'ArrowDown' ? step(can, at, 1) : step(can, at < 0 ? all.length : at, -1)
    all[i]?.focus()
  }
</script>

<svelte:window onresize={() => open && pose()} onscrollcapture={() => open && pose()} />

{#if shown}
  <div class="kn-layer {role === 'menu' ? 'menus' : ''} {place ? `at-${place}` : ''}" popover="manual" inert={!open} bind:this={layerEl}>
    <!-- Un clic à côté ne prend pas le focus : la commande le retrouve. -->
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="veil" class:clear={!veil} bind:this={veilEl} onpointerdown={(e) => e.preventDefault()} onmousedown={(e) => e.preventDefault()} onclick={aside}></div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="surface {cls}" {style} {role} aria-modal={role === 'menu' ? undefined : 'true'} aria-label={label} aria-labelledby={labelledby} aria-describedby={describedby} tabindex="-1" bind:this={el} onkeydown={key}>
      {@render children()}
    </div>
  </div>
{/if}

<style>
  .veil {
    position: absolute;
    inset: 0;
    background: var(--kn-veil);
  }
  .veil.clear {
    background: none;
  }
  .surface {
    position: absolute;
    max-width: 100%;
    max-height: var(--kn-place-h, 100%);
    overflow: auto;
    overscroll-behavior: contain;
    background: var(--kn-surface);
    color: var(--kn-text);
    border-radius: var(--kn-r-card);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    outline: none;
    text-shadow: none;
  }
  /* Le front découpe le menu : son ombre est sur la couche. */
  .menus {
    filter: drop-shadow(var(--kn-menu-shadow));
  }
  .at-menu > .surface {
    left: var(--kn-place-x, 0);
    top: var(--kn-place-y, 0);
    max-width: calc(100% - 16px);
  }
  .menus > .surface {
    padding: 6px;
  }
  .at-dialog > .surface {
    inset: 0;
    margin: auto;
    width: min(560px, 100% - 40px);
    height: fit-content;
    max-height: calc(100% - 40px);
    padding: 34px 36px 28px;
  }
  .at-sheet > .surface {
    inset: auto 0 0;
    max-height: calc(100% - 24px);
    border-radius: 24px 24px 0 0;
    padding: 34px 22px max(36px, env(safe-area-inset-bottom));
  }
  @media (max-width: 600px) {
    .at-dialog > .surface {
      inset: auto 0 0;
      margin: 0;
      width: 100%;
      max-height: calc(100% - 24px);
      border-radius: 24px 24px 0 0;
      padding: 34px 22px max(36px, env(safe-area-inset-bottom));
    }
  }
  @media (forced-colors: active) {
    .surface {
      border: 1px solid CanvasText;
    }
  }
</style>
