<!-- Un choix, sur le verre : le repère glisse, les flèches choisissent, un choix impossible reste barré et dit pourquoi. -->
<script lang="ts" generics="T extends string | number">
  import type { Snippet } from 'svelte'
  import { marker } from '../../../brand/v3/produits/web/mouvement.js'
  import { step } from '../lib/keys'
  import type { Option } from './facts'

  let {
    label,
    options,
    value,
    onpick,
    refuse,
    class: cls = 'ks-seg',
    item,
    markClass,
  }: {
    label: string
    options: Option<T>[]
    value: T | null
    onpick: (v: T) => void
    /** Un clic sur un choix impossible : l'app dit pourquoi dans un avis. */
    refuse?: (why: string) => void
    class?: string
    item?: Snippet<[Option<T>, number]>
    markClass?: (o: Option<T>) => string
  } = $props()

  let group: HTMLElement
  const at = $derived(options.findIndex((o) => o.value === value))
  const free = $derived(options.map((o) => !o.why))
  const stop = $derived(at >= 0 ? at : free.indexOf(true))

  /** Le repère sous le choix fait ; sans glisser quand c'est la place qui a changé. */
  function mark(still = false) {
    const el = group.querySelectorAll<HTMLElement>('[role=radio]')[at]
    if (!el || still) group.querySelector(':scope > .kn-marker')?.remove()
    if (el?.offsetWidth) marker(group, el)
  }
  $effect(() => {
    void options.map((o) => o.label).join()
    void at
    mark()
  })
  // Une police qui arrive change la largeur d'un choix sans changer celle du groupe.
  $effect(() => {
    void options.length
    const seen = new ResizeObserver(() => mark(true))
    seen.observe(group)
    for (const el of group.querySelectorAll('[role=radio]')) seen.observe(el)
    return () => seen.disconnect()
  })

  const pick = (o: Option<T>) => (o.why ? refuse?.(o.why) : onpick(o.value))
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d) return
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
<div class={cls} role="radiogroup" aria-label={label} bind:this={group} onkeydown={key}>
  {#each options as o, i (o.value)}
    <button type="button" role="radio" class={markClass?.(o)} aria-checked={i === at} aria-disabled={o.why ? 'true' : undefined} title={o.why} tabindex={i === stop ? 0 : -1} onclick={() => pick(o)}
      >{#if item}{@render item(o, i)}{:else}{o.label}{/if}</button
    >
  {/each}
</div>
