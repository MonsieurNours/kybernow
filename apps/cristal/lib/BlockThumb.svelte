<!-- Le bloc en petit, une image fixe : listes, cartes, coins de vignettes (docs/plongee.md, règle 4). Sa taille : la police. -->
<script lang="ts" module>
  /** Les images du bloc et de la stèle, reliées par Vite : une adresse par nom de docs/plongee.md. */
  const found = {
    ...import.meta.glob('../../../brand/v3/produits/plongee/images/*.webp', { eager: true, query: '?url', import: 'default' }),
    ...import.meta.glob('../../../brand/v3/produits/plongee/textures/960/*.webp', { eager: true, query: '?url', import: 'default' }),
    ...import.meta.glob('../../../brand/v3/produits/stele/*.webp', { eager: true, query: '?url', import: 'default' }),
  } as Record<string, string>
  const byName = new Map(
    Object.entries(found).map(([path, url]) => {
      const file = path.split('/').pop()!.replace(/\.webp$/, '')
      const kind = path.includes('/textures/') ? 'textures' : path.includes('/stele/') ? 'stele' : 'images'
      return [`${kind}/${file}`, url]
    }),
  )
  /** « textures/g-cle », « images/p-spectre-nuit », « stele/d-rubis-nuit » : ce que demande `BlockView`. */
  export const blockUrl = (name: string): string => byName.get(name) ?? ''
</script>

<script lang="ts">
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'

  let { tint = 'spectre', off = false, class: cls = '' }: { tint?: Tint; off?: boolean; class?: string } = $props()
  const name = $derived(off ? 'eteint' : tint)
</script>

<i class="thumb {cls}" aria-hidden="true" style:--day="url({blockUrl(`images/p-${name}-jour`)})" style:--night="url({blockUrl(`images/p-${name}-nuit`)})"></i>

<style>
  .thumb {
    display: inline-block;
    flex: none;
    width: 1em;
    height: 1em;
    background: var(--day) center/contain no-repeat;
  }
  :global([data-theme='dark']) .thumb {
    background-image: var(--night);
  }
</style>
