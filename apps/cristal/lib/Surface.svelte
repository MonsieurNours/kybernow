<!--
  Tout ce qui s'ouvre : menu, feuille, dialogue. La surface naît de sa commande (`from`) et y repart
  (docs/mouvement.md) ; elle garde le clavier tant qu'elle est ouverte et le rend à sa commande.

  `open` passe à faux dès le geste : la surface se retire seule à la fin de sa fermeture, et repart d'où
  elle est si on la rouvre entre-temps. `veil` : la page derrière s'assombrit et ne répond plus ; sans
  voile, un clic à côté ferme aussi. Échap ferme, sauf `hold` (une question à laquelle il faut répondre).
-->
<script lang="ts">
  import { onDestroy, tick, type Snippet } from 'svelte'
  import { close, isCalm, open as front } from '../../../brand/v3/produits/web/mouvement.js'
  import { FOCUSABLE, step, trap } from './keys'

  let {
    open,
    onclose,
    role = 'dialog',
    label,
    from,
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
  }: {
    open: boolean
    onclose: () => void
    role?: 'dialog' | 'menu' | 'alertdialog'
    label?: string
    /** La commande d'où naît la surface, relue à la fermeture : la page derrière a pu se redessiner. */
    from?: () => Element | null | undefined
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
  let veilEl: HTMLElement | null = $state(null)
  let turn = 0

  $effect(() => {
    if (open) appear()
    else if (shown) leave()
  })
  onDestroy(() => turn++)

  async function appear() {
    const n = ++turn
    const fresh = !shown
    shown = true
    await tick()
    if (n !== turn || !el) return
    veilEl?.getAnimations().forEach((a) => a.cancel())
    if (fresh && !isCalm()) veilEl?.animate({ opacity: [0, 1] }, { duration: 180 })
    front(el, { from: from?.() ?? null, items, chamfer })
    const first = (focus ? el.querySelector<HTMLElement>(focus) : null) ?? el.querySelector<HTMLElement>(role === 'menu' ? '[role^=menuitem]:not([disabled])' : FOCUSABLE) ?? el
    first.focus({ preventScroll: true })
  }

  async function leave() {
    const n = ++turn
    const command = from?.()
    const inside = el?.contains(document.activeElement)
    if (inside) (back?.() ?? (command as HTMLElement | null))?.focus?.({ preventScroll: true })
    veilEl?.animate({ opacity: [Number(getComputedStyle(veilEl).opacity), 0] }, { duration: isCalm() ? 90 : 170, fill: 'forwards' })
    if (el) await close(el, { to: command ?? null, chamfer })
    if (n === turn) shown = false
  }

  function key(e: KeyboardEvent) {
    if (!el) return
    if (e.key === 'Escape' && !hold) {
      e.preventDefault()
      e.stopPropagation()
      onclose()
      return
    }
    trap(el, e)
    if (role !== 'menu' || !/^Arrow(Up|Down)$|^Home$|^End$/.test(e.key)) return
    e.preventDefault()
    e.stopPropagation()
    const all = [...el.querySelectorAll<HTMLButtonElement>('[role^=menuitem]')]
    const free = all.map((b) => !b.disabled)
    const at = all.indexOf(document.activeElement as HTMLButtonElement)
    const i = e.key === 'Home' ? step(free, -1, 1) : e.key === 'End' ? step(free, all.length, -1) : step(free, at, e.key === 'ArrowDown' ? 1 : -1)
    all[i]?.focus()
  }
</script>

{#if shown}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="veil" class:clear={!veil} bind:this={veilEl} inert={!open} onclick={() => !hold && onclose()}></div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="surface {cls}" {style} {role} aria-modal={role === 'menu' ? undefined : 'true'} aria-label={label} tabindex="-1" inert={!open} bind:this={el} onkeydown={key}>
    {@render children()}
  </div>
{/if}

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 20;
    background: rgb(5 7 10 / 0.58);
  }
  :global([data-theme='dark']) .veil {
    background: rgb(5 7 10 / 0.64);
  }
  .veil.clear {
    background: none;
  }
  .surface {
    position: absolute;
    z-index: 20;
    background: var(--kn-surface);
    color: var(--kn-text);
    border-radius: var(--kn-r-card);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    outline: none;
    text-shadow: none;
  }
  .surface[inert] {
    pointer-events: none;
  }
  @media (forced-colors: active) {
    .surface {
      border: 1px solid CanvasText;
    }
  }
</style>
