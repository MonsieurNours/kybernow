<!-- « Vous recevez » : ce qui arrive vraiment ; un trait avance tant que l'image se relance. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'

  let { parts, restarting, line = false }: { parts: string[]; restarting: boolean; line?: boolean } = $props()
  const title = $derived(tx('session', restarting ? 'common.thePictureIsRestarting' : 'common.youReceive'))
</script>

{#if line}
  <p class="ks-rl" class:encours={restarting}><span class="kn-sr">{tx('session', 'common.youReceive')} </span>{restarting ? title : parts.join(' · ')}</p>
{:else}
  <div class="ks-recu" class:encours={restarting}><h3>{title}</h3><p>{#each parts as p, i (i)}<span>{p}</span>{/each}</p></div>
{/if}
