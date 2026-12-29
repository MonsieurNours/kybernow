<!-- Une ligne d'un panneau : son nom, sa phrase, et sa commande à droite (ou dessous, `wide`). -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, help = '', class: cls = '', children }: { title: string; help?: string; class?: string; children?: Snippet } = $props()
</script>

<div class="ks-l {cls}">
  <div><b>{title}</b>{#if help}<p>{help}</p>{/if}</div>
  {#if children}<div class="ks-c">{@render children()}</div>{/if}
</div>
