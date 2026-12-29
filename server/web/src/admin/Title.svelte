<!-- Le titre d'une page, sa phrase, et son action à droite. -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, text = '', children }: { title: string; text?: string; children?: Snippet } = $props()
</script>

<header class="w-tit">
  <div>
    <h1>{title}</h1>
    {#if text}<p>{text}</p>{/if}
  </div>
  {#if children}<div class="act">{@render children()}</div>{/if}
</header>
