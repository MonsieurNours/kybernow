<!-- Tous les raccourcis, au centre de l'image. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import Combo from './Combo.svelte'
  import type { ShortcutFacts, ShortcutSection } from './facts'
  import Ic from './Ic.svelte'

  let { facts, onclose }: { facts: ShortcutFacts; onclose: () => void } = $props()
</script>

{#snippet part(p: ShortcutSection)}
  <section>
    <h3>{p.title}</h3>
    {#if p.text}<p>{p.text}</p>{/if}
    <ul>{#each p.items as i (i.label)}<li><kbd class:k={!!i.pads}>{#if i.pads}<Combo text={'{c}'} keys={i.pads} />{:else}{i.keys}{/if}</kbd><span>{i.label}</span></li>{/each}</ul>
  </section>
{/snippet}

<header class="ks-tete"><h2>{tx('session', 'common.shortcuts')}</h2><button type="button" class="ks-x" aria-label={tx('session', 'raccourcis.closeShortcuts')} onclick={onclose}><Ic name="non" /></button></header>
<div class="ks-corps">{#each facts.left as p (p.title)}{@render part(p)}{/each}<div>{#each facts.right as p (p.title)}{@render part(p)}{/each}</div></div>
