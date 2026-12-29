<!--
  Ce qui reste sur l'image quand la barre est fermée : les témoins, les trois chiffres épinglés, le bouton
  flottant, et le mur d'une partie dont la console protège l'image (`wall`). Pour une page qui les dessine elle-même (client web, vitrine) ; l'app
  Windows les trace dans l'image, sans page au-dessus.
-->
<script lang="ts">
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'
  import Face from './Face.svelte'
  import Ic from './Ic.svelte'

  export type Sign = { icon: string; tone?: 'rec' | 'averti'; label: string; time?: string }

  let {
    signs,
    pinned,
    tint,
    button,
    open = false,
    wall,
    touch = false,
  }: { signs: Sign[]; pinned?: string[]; tint: Tint | 'rubis'; button?: { left: number; top: number; right: boolean; far: boolean }; open?: boolean; wall?: string; touch?: boolean } = $props()
</script>

<div class="ks" data-app={touch ? 'tactile' : undefined} data-theme="dark" data-tint={tint}>
  {#if button}
    <div class="ks-bouton" class:inv={open} data-coin={button.far ? 'hg' : 'bd'} data-cote={button.right ? 'g' : 'd'} style:left="{button.left}px" style:top="{button.top}px">
      <Face {signs} {tint} />
    </div>
  {:else}
    <div class="ks-temoins">
      {#if !open}
        {#each signs.filter((s) => s.tone !== 'averti') as s (s.icon)}
          {#if s.tone === 'rec'}<span class="rec"><Ic name="rond" />{s.label}{#if s.time}{' '}<b class="ks-m">{s.time}</b>{/if}</span>{:else}<span aria-label={s.label}><Ic name={s.icon} /></span>{/if}
        {/each}
      {/if}
    </div>
  {/if}
  {#if wall}<div class="ks-mur"><p><Ic name="oeil" />{wall}</p></div>{/if}
  {#if pinned}<div class="ks-epingle">{#each pinned as p, i (i)}<span class="ks-m">{p}</span>{/each}</div>{/if}
</div>
