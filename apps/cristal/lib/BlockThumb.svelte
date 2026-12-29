<!--
  Le bloc en petit, une image fixe : listes, cartes, coins de vignettes (docs/plongee.md, règle 4). Sa taille :
  la police. En Rubis, la teinte des consoles : la stèle. Le jour ou la nuit : le thème de l'endroit.
-->
<script lang="ts" module>
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'

  const found = {
    ...import.meta.glob('../../../brand/v3/produits/plongee/images/p-*.webp', { eager: true, query: '?url', import: 'default' }),
    ...import.meta.glob('../../../brand/v3/produits/stele/petite-*.webp', { eager: true, query: '?url', import: 'default' }),
  } as Record<string, string>
  const byName = new Map(Object.entries(found).map(([path, url]) => [path.split('/').pop()!.replace(/\.webp$/, ''), url]))
</script>

<script lang="ts">
  let { tint = 'spectre', off = false, class: cls = '' }: { tint?: Tint | 'rubis'; off?: boolean; class?: string } = $props()
  const name = $derived(tint === 'rubis' ? `petite-${off ? 'eteinte' : 'allumee'}` : `p-${off ? 'eteint' : tint}`)
</script>

<i class="thumb {cls}" class:stele={tint === 'rubis'} aria-hidden="true" style:--day="url({byName.get(`${name}-jour`)})" style:--night="url({byName.get(`${name}-nuit`)})"></i>

<style>
  /* La stèle est debout. */
  .stele.thumb {
    width: 0.6em;
  }
  .thumb {
    --in-day: var(--kn-when-light) var(--day);
    --in-night: var(--kn-when-dark) var(--night);
    display: inline-block;
    flex: none;
    width: 1em;
    height: 1em;
    background: var(--in-day, var(--in-night)) center/contain no-repeat;
  }
</style>
