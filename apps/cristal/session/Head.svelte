<!-- L'en-tête d'un panneau : retour dans une page, titre, ce qui l'accompagne, croix. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { tx } from '../lib/texts.svelte'
  import Ic from './Ic.svelte'

  let { title, onclose, onback, line, children }: { title: string; onclose: () => void; onback?: () => void; line?: Snippet; children?: Snippet } = $props()
</script>

<header class="ks-tete">
  {#if onback}<button type="button" class="ks-x" aria-label={tx('session', 'common.back')} onclick={onback}><Ic name="retour" /></button>{/if}
  {#if line}<div class="ks-ts"><h2>{title}</h2>{@render line()}</div>{:else}<h2>{title}</h2>{/if}
  {@render children?.()}
  <button type="button" class="ks-x" aria-label={tx('session', 'common.close')} onclick={onclose}><Ic name="non" /></button>
</header>
