<!-- « Menu de session » : la barre ou le bouton flottant, deux aperçus qui s'animent sous la souris et au clavier. -->
<script lang="ts">
  import { page } from './page.svelte'
  import { HALF_BOTTOM, HALF_TOP } from './scenes'

  let { button, picture, onpick }: { button: boolean; picture: string | null; onpick: (button: boolean) => void } = $props()
  const T = page.text
  let group: HTMLElement
  function key(e: KeyboardEvent) {
    if (!['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp'].includes(e.key)) return
    e.preventDefault()
    onpick(!button)
    group.querySelectorAll<HTMLElement>('button')[button ? 0 : 1].focus()
  }
</script>

{#snippet mark(x: number, y: number, k: number)}<g transform="translate({x} {y}) scale({k})"><path d={HALF_TOP} fill="#E3EDF0" /><path d={HALF_BOTTOM} fill="var(--kn-fill)" /></g>{/snippet}
{#snippet line(x: number, y: number, w: number, c = '')}<path class="e-t {c}" d="M{x} {y}h{w}" />{/snippet}
{#snippet column(x: number, c: string)}
  <g class="e-col {c}">
    <path class="e-v" d="M{x} 20h112v106l-10 10h-102z" /><path class="e-l" d="M{x} 46h112" />
    {@render line(x + 12, 33, 46)}{@render line(x + 84, 33, 14, 'ok')}
    {#each [62, 82, 102] as y (y)}{@render line(x + 12, y, 9)}{@render line(x + 30, y, 38 + (y % 19))}{/each}
    {@render line(x + 12, 122, 34, 'q')}
  </g>
{/snippet}
{#snippet pointer()}<path class="e-cur" d="M0 0l13 10.5-6.5.3-3.3 5.7z" />{/snippet}

<div class="rg-modes" role="radiogroup" aria-label={T('setting.menu.label')} tabindex="-1" bind:this={group} onkeydown={key} style:--rg-picture={picture ? `url("${picture}")` : 'none'}>
  {#each [0, 1] as k (k)}
    <button type="button" role="radio" aria-checked={button === !!k} tabindex={button === !!k ? 0 : -1} onclick={() => onpick(!!k)}>
      <span class="rg-ecr m{k}" aria-hidden="true">
        <svg viewBox="0 0 440 168" preserveAspectRatio="xMidYMin slice">
          {#if k}
            {@render column(52, 'g')}{@render column(276, 'd')}
            <g class="e-btn"><path class="e-v" d="M0 6a6 6 0 0 1 6-6h16a6 6 0 0 1 6 6v16a6 6 0 0 1-6 6h-16a6 6 0 0 1-6-6z" />{@render mark(6, 6, 0.34)}<circle class="e-rec" cx="28" cy="1" r="4" /></g>
          {:else}
            <g class="e-bar">
              <path class="e-v" d="M52 0h336v24l-10 10h-326z" />{@render mark(62, 8, 0.38)}{@render line(88, 17, 50)}{@render line(150, 17, 14, 'ok')}<path class="e-c" d="M190 0l-34 34" />
              {#each [0, 1, 2, 3] as j (j)}{@render line(204 + j * 34, 17, 8)}{@render line(216 + j * 34, 17, 14)}{/each}{@render line(346, 17, 26, 'q')}
            </g>
          {/if}
          {@render pointer()}
        </svg>
      </span>
      <b><i></i>{T(`value.menu.${k}`)}</b><span>{T(`menuT.${k}`)}</span>
    </button>
  {/each}
</div>
