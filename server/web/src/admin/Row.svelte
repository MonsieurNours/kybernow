<!-- Un réglage dans une liste : son nom, ce qu'il fait, sa commande à droite. `notes` : ce qui vaut en ce moment. -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, text = '', notes = [], id, children, below }: { title: string; text?: string; notes?: (string | false | null | undefined)[]; id?: string; children?: Snippet; /** Sous le texte : une question, un champ. */ below?: Snippet } = $props()
</script>

<li>
  <div>
    <b {id}>{title}</b>
    {#if text}<small>{text}</small>{/if}
    {#each notes.filter(Boolean) as n, i (i)}<small>{n}</small>{/each}
    {@render below?.()}
  </div>
  {@render children?.()}
</li>
