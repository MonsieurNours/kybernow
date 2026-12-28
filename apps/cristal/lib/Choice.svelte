<!--
  Un choix parmi quelques valeurs. Le repère glisse d'une valeur à l'autre (docs/mouvement.md, « Repère ») ;
  les flèches choisissent, une seule tabulation pour le groupe. Un choix impossible reste visible, barré,
  avec sa raison (`why`).
-->
<script lang="ts" generics="T extends string | number">
  import { marker } from '../../../brand/v3/produits/web/mouvement.js'
  import { step } from './keys'

  let {
    label,
    options,
    value,
    onpick,
    wide = false,
    labelledby,
    disabled = false,
  }: {
    label?: string
    labelledby?: string
    options: { value: T; label: string; why?: string }[]
    /** Aucune valeur choisie : `null`. */
    value: T | null
    onpick: (v: T) => void
    wide?: boolean
    disabled?: boolean
  } = $props()

  let group: HTMLElement | undefined = $state()
  const free = $derived(options.map((o) => !o.why && !disabled))
  const at = $derived(options.findIndex((o) => o.value === value))
  /** La valeur qui reçoit la tabulation : la choisie, sinon la première possible. */
  const stop = $derived(at >= 0 && free[at] ? at : free.indexOf(true))

  $effect(() => {
    void options.map((o) => o.label).join()
    const el = at < 0 ? null : (group?.querySelectorAll<HTMLElement>('[role=radio]')[at] ?? null)
    if (!group) return
    if (el) marker(group, el)
    else group.querySelector(':scope > .kn-marker')?.remove()
  })
  // Le groupe change de taille (fenêtre, police arrivée) : le repère suit, sans glisser.
  $effect(() => {
    if (!group) return
    const g = group
    const seen = new ResizeObserver(() => {
      const el = g.querySelector<HTMLElement>('[aria-checked=true]')
      if (!el) return
      g.querySelector(':scope > .kn-marker')?.remove()
      marker(g, el)
    })
    seen.observe(g)
    return () => seen.disconnect()
  })

  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d || !group) return
    e.preventDefault()
    e.stopPropagation()
    const items = [...group.querySelectorAll<HTMLElement>('[role=radio]')]
    const i = step(free, items.indexOf(document.activeElement as HTMLElement), d)
    if (i < 0) return
    items[i].focus()
    onpick(options[i].value)
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="choice" class:wide role="radiogroup" aria-label={label} aria-labelledby={labelledby} bind:this={group} onkeydown={key}>
  {#each options as o, i (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={i === at}
      aria-disabled={!free[i]}
      tabindex={i === stop ? 0 : -1}
      title={o.why}
      class:off={!free[i]}
      onclick={() => free[i] && onpick(o.value)}>{o.label}{#if o.why}<span class="kn-sr">, {o.why}</span>{/if}</button
    >
  {/each}
</div>

<style>
  .choice {
    display: flex;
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
  .off,
  .off:hover {
    color: var(--kn-faint);
    text-decoration: line-through;
    cursor: default;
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
  }
</style>
