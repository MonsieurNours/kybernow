<!-- Un détail qui se déplie sous sa ligne (docs/mouvement.md, « Déplier »). Replié, son contenu n'est ni lu ni atteint au clavier. -->
<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { expand } from '../../../brand/v3/produits/web/mouvement.js'

  let { open, id, children }: { open: boolean; id?: string; children: Snippet } = $props()
  let el: HTMLElement
  let last = untrack(() => open)

  $effect(() => {
    if (open === last) return
    last = open
    expand(el, open)
  })
</script>

<div bind:this={el} {id} hidden={untrack(() => !open)}>{@render children()}</div>
