<!--
  Un choix parmi quelques valeurs. Le repère glisse d'une valeur à l'autre (docs/mouvement.md, « Repère ») ;
  les flèches choisissent, une seule tabulation pour le groupe. Un choix impossible reste visible, barré :
  les flèches y passent sans le prendre, et sa raison (`why`) se montre au clavier comme à la souris.
  Trop étroit, le texte passe à la ligne, puis le groupe.
-->
<script lang="ts" generics="T extends string | number">
  import { onDestroy, tick } from 'svelte'
  import { marker } from '../../../brand/v3/produits/web/mouvement.js'
  import { beside, hide, show } from './layer'

  let {
    label,
    options,
    value,
    onpick,
    wide = false,
    labelledby,
    describedby,
    disabled = false,
  }: {
    label?: string
    labelledby?: string
    /** La raison d'un groupe `disabled`, écrite à côté par l'appelant. */
    describedby?: string
    options: { value: T; label: string; why?: string }[]
    /** Aucune valeur choisie : `null`. */
    value: T | null
    onpick: (v: T) => void
    wide?: boolean
    disabled?: boolean
  } = $props()

  let group: HTMLElement | undefined = $state()
  let tip: HTMLElement | undefined = $state()
  let why = $state('')
  const free = $derived(options.map((o) => !o.why && !disabled))
  const at = $derived(options.findIndex((o) => o.value === value))
  /** La valeur qui reçoit la tabulation : la choisie, sinon la première possible, sinon la première (un groupe impossible se lit aussi). */
  const stop = $derived(at >= 0 ? at : Math.max(0, free.indexOf(true)))

  $effect(() => {
    void options.map((o) => o.label).join()
    const el = at < 0 ? null : (group?.querySelectorAll<HTMLElement>('[role=radio]')[at] ?? null)
    if (!group) return
    fit(group)
    if (el) marker(group, el, true)
    else group.querySelector(':scope > .kn-marker')?.remove()
  })
  /** Mesuré sans retour à la ligne : le groupe ne passe sur deux rangs que si les mots n'y tiennent plus. */
  function fit(g: HTMLElement) {
    g.classList.remove('rows')
    g.classList.toggle('rows', g.scrollWidth > g.clientWidth + 1)
  }
  // Le groupe ou un de ses choix change de taille (fenêtre, police arrivée, le groupe gardant sa largeur) : le repère
  // suit, sans glisser.
  $effect(() => {
    void options.length
    if (!group) return
    const g = group
    const seen = new ResizeObserver(() => {
      fit(g)
      const el = g.querySelector<HTMLElement>('[aria-checked=true]')
      if (!el) return
      g.querySelector(':scope > .kn-marker')?.remove()
      marker(g, el, true)
    })
    for (const el of [g, ...g.querySelectorAll('[role=radio]')]) seen.observe(el)
    return () => seen.disconnect()
  })

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape' && why) {
      // Échap range d'abord la raison, pas la surface qui porte le choix.
      e.stopPropagation()
      hush()
      return
    }
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d || !group) return
    e.preventDefault()
    e.stopPropagation()
    const items = [...group.querySelectorAll<HTMLElement>('[role=radio]')]
    const from = items.indexOf(document.activeElement as HTMLElement)
    const i = (((from < 0 ? stop : from) + d) % items.length + items.length) % items.length
    items[i]?.focus()
    if (free[i]) onpick(options[i].value)
  }

  let turn = 0
  let command: HTMLElement | null = null
  async function tell(e: Event, reason?: string) {
    const n = ++turn
    if (!reason) return
    command = e.currentTarget as HTMLElement
    why = reason
    await tick()
    if (n !== turn || !tip) return
    show(tip)
    follow()
  }
  /** La raison reste à côté de son choix, page qui défile comprise. */
  function follow() {
    if (!tip || !command) return
    const { x, y } = beside(command.getBoundingClientRect(), { width: tip.offsetWidth, height: tip.offsetHeight }, { width: innerWidth, height: innerHeight }, 6)
    tip.style.left = `${x}px`
    tip.style.top = `${y}px`
  }
  function hush() {
    turn++
    if (tip) hide(tip)
    why = ''
  }
  onDestroy(hush)
</script>

<svelte:window onscrollcapture={() => why && follow()} />

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="choice" class:wide class:none={disabled} role="radiogroup" aria-label={label} aria-labelledby={labelledby} aria-describedby={describedby} aria-disabled={disabled || undefined} bind:this={group} onkeydown={key}>
  {#each options as o, i (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={i === at}
      aria-disabled={!free[i] || undefined}
      tabindex={i === stop ? 0 : -1}
      class:off={!!o.why}
      onclick={() => free[i] && onpick(o.value)}
      onfocus={(e) => tell(e, o.why)}
      onpointerenter={(e) => tell(e, o.why)}
      onblur={() => why && hush()}
      onpointerleave={() => why && hush()}>{o.label}{#if o.why}<span class="kn-sr">, {o.why}</span>{/if}</button
    >
  {/each}
</div>
{#if options.some((o) => o.why)}<span class="tip" popover="manual" aria-hidden="true" bind:this={tip}>{why}</span>{/if}

<style>
  .choice {
    display: flex;
    max-width: 100%;
    padding: var(--kn-choice-padding);
    border-radius: var(--kn-r-group);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  button {
    flex: 1 1 auto;
    min-height: 44px;
    padding: 0 14px;
    border-radius: var(--kn-r-control);
    font-size: 14.5px;
    font-weight: 550;
    text-align: center;
    white-space: nowrap;
    color: var(--kn-muted);
    transition: color var(--kn-t-hover);
  }
  .wide button {
    flex-basis: 0;
  }
  button:hover,
  button[aria-checked='true'] {
    color: var(--kn-text);
  }
  .choice.none button,
  .off,
  .off:hover {
    color: var(--kn-faint);
    cursor: not-allowed;
  }
  .off {
    text-decoration: line-through 1px;
  }
  .choice:global(.rows) {
    flex-wrap: wrap;
  }
  @media (max-width: 600px) {
    button {
      padding: 0 5px;
      white-space: normal;
      line-height: 1.15;
    }
  }
  .tip {
    position: fixed;
    inset: auto;
    z-index: 30;
    width: max-content;
    max-width: min(320px, 100vw - 16px);
    margin: 0;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--kn-r-row);
    background: var(--kn-surface);
    color: var(--kn-text);
    font-size: 14.5px;
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    pointer-events: none;
  }
  /* Un navigateur sans `popover` : rien à cacher quand il n'y a rien à dire. */
  .tip:empty {
    display: none;
  }
  .choice > :global(.kn-marker) {
    border-radius: var(--kn-r-control);
    background: var(--kn-choice-active);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  @media (forced-colors: active) {
    .choice {
      border: 1px solid CanvasText;
    }
    .choice > :global(.kn-marker) {
      display: none;
    }
    button[aria-checked='true'] {
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }
    .off,
    .choice.none button {
      color: GrayText;
    }
    .tip {
      border: 1px solid CanvasText;
    }
  }
</style>
