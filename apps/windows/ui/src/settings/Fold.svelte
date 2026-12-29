<!-- Un détail qui se déplie en hauteur sous son réglage. Fermé, il n'existe plus. -->
<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import { expand } from '../../../../../brand/v3/produits/web/mouvement.js'

  let { open, children }: { open: boolean; children: Snippet } = $props()
  let el: HTMLElement | null = $state(null)
  let there = $state(false)
  let first = true
  $effect(() => {
    const on = open
    // Déjà ouvert avec la page : il ne rejoue pas son entrée.
    const quiet = first
    first = false
    if (on) {
      there = true
      if (!quiet) void tick().then(() => el && expand(el, true))
    } else if (el) void expand(el, false).then(() => !open && (there = false))
  })
</script>

{#if there}<div class="fold" data-pli bind:this={el}>{@render children()}</div>{/if}
