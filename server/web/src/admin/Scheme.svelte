<!-- Un petit dessin au trait devant un réglage, 132 × 84 (docs/refonte-0.90/cristal/schemas.js). `on` : le réglage est allumé. -->
<script lang="ts">
  let { name, on = false }: { name: 'password' | 'remote' | 'accounts' | 'blocked' | 'restart' | 'displays' | 'rollback' | 'log'; on?: boolean } = $props()
</script>

{#snippet door(open: boolean)}<path class="s-c" d="M48 6h36v68H48z" /><path class={open ? 's-l' : 's-n'} d="M53 11h26v63H53z" />{/snippet}
{#snippet shut()}<path class="s-plein" d="M53 11h26v63H53z" />{/snippet}
{#snippet person(x: number)}<g class="s-p" class:off={!on}><circle cx={x} cy="56" r="4.6" /><path d="M{x - 8} 73v-4a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v4z" /></g>{/snippet}

<svg class="schema" viewBox="0 0 132 84" aria-hidden="true">
  {#if name === 'password'}
    {@render door(false)}{@render shut()}
    <g transform="translate(57 30)"><path class="s-t s-fond" d="M3 9V6a6 6 0 0 1 12 0v3" /><path class="s-serrure" d="M0 9h18v14H0z" /></g><path class="s-t" d="M8 74h116" />
  {:else if name === 'remote'}
    {@render door(on)}{#if !on}{@render shut()}{/if}
    <path class="s-c" d="M104 34h14v26h-14z" /><path class={on ? 's-l' : 's-n'} d="M106 37h10v19h-10z" />{#if on}<path class="s-f" d="M102 47H82" />{/if}<path class="s-t" d="M8 74h116" />
  {:else if name === 'accounts'}
    {@render door(on)}{#if !on}{@render shut()}{/if}{@render person(108)}{@render person(24)}<path class="s-t" d="M8 74h116" />
  {:else if name === 'blocked'}
    {#each { length: 10 } as _, i (i)}<path class="s-v" d="M{20 + (i % 5) * 19} {22 + (i > 4 ? 22 : 0)}h13v13h-13z" />{/each}
  {:else if name === 'restart'}
    <path class="s-t" d="M88 42a22 22 0 1 1-6.5-15.5M88 18v11H77" />
  {:else if name === 'displays'}
    <g transform="translate(30 14)"
      ><path class="s-c" d="M0 0h72v46H0z" /><path class="s-l" d="M2.5 2.5h67v41H2.5z" /><g transform="translate(25 13) scale(.42)"
        ><path class="s-m1" d="M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z" /><path class="s-m2" d="M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z" /></g
      ><path class="s-c" d="M33 46h6v5h6v2.5h-18v-2.5h6z" /></g
    >
  {:else if name === 'rollback'}
    <path class="s-v" d="M66 20h44v44H66z" /><path class="s-so" d="M22 20h44v44H22z" /><path class="s-t" d="M92 74H34M42 67l-8 7 8 7" />
  {:else}
    <path class="s-c" d="M40 8h52v68H40z" /><path class="s-t" d="M48 20h36M48 30h28M48 40h36M48 50h20M48 60h32" />
  {/if}
</svg>
