<!-- Le dessin du bouton flottant et ses signes. -->
<script lang="ts">
  import Mark from '../lib/Mark.svelte'
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'
  import Ic from './Ic.svelte'
  import type { Sign } from './Signs.svelte'
  import Stele from './Stele.svelte'

  let { signs, tint }: { signs: Sign[]; tint: Tint | 'rubis' } = $props()
</script>

<i class="bf"></i>{#if tint === 'rubis'}<Stele class="sym" />{:else}<Mark class="sym" {tint} />{/if}
<span class="ks-bs">{#each signs as s (s.icon)}<i class={s.tone ?? ''}><Ic name={s.icon} /></i>{/each}</span>
