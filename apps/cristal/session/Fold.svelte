<!-- Un détail qui se déplie sous sa ligne, et se replie avant de partir (docs/mouvement.md, « Déplier »). -->
<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte'
  import { expand } from '../../../brand/v3/produits/web/mouvement.js'

  let { open, children }: { open: boolean; children: Snippet } = $props()
  let el: HTMLElement | undefined = $state()
  /** Monté tant qu'il se voit : replié, il n'existe plus (la feuille compte sur les lignes voisines). */
  let there = $state(untrack(() => open))
  let first = true
  let turn = 0

  $effect(() => {
    const on = open
    untrack(() => {
      if (first) return
      const n = ++turn
      if (on && !there) there = true
      else if (el) void expand(el, on).then(() => n === turn && !on && (there = false))
    })
  })
  // Il vient de naître après un geste : il se déplie.
  $effect(() => {
    if (el && untrack(() => !first && open)) void expand(el, true)
  })
  onMount(() => void (first = false))
</script>

{#if there}<div class="pl" bind:this={el}>{@render children()}</div>{/if}
