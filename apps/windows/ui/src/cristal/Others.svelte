<!-- La rangée du bas : les autres ordinateurs, par leur dernière image, ce qui est sur le réseau, et « Ajouter ou rejoindre ». -->
<script lang="ts" module>
  import type { DotState, Tint } from '$cristal'

  export type Tile = {
    id: string
    name: string
    state: string
    /** Sans voyant : en ligne, l'état suffit. */
    dot?: DotState
    picture: string | null
    tint: Tint
    off: boolean
    /** Une console : la stèle à la place du bloc. */
    console?: boolean
    pick: (from: HTMLElement) => void
  }
</script>

<script lang="ts">
  import { Button, Choice, Dot, Icon } from '$cristal'
  import { tx } from '$cristal/texts'
  import Thumb from './Thumb.svelte'

  let {
    tiles,
    lists,
    list,
    onlist,
    plusOpen,
    onplus,
    plus = $bindable(null),
  }: { tiles: Tile[]; lists: { value: string; label: string }[]; list: string; onlist: (v: string) => void; plusOpen: boolean; onplus: () => void; plus?: HTMLButtonElement | null } = $props()

  // Plus d'ordinateurs que de place : la molette fait défiler la rangée.
  function wheel(e: WheelEvent & { currentTarget: HTMLElement }) {
    if (!e.deltaX && e.deltaY) e.currentTarget.scrollLeft += e.deltaY
  }
</script>

<nav class="row" aria-label={tx('link', 'home.others')}>
  {#if lists.length > 1}<div class="lists"><Choice label={tx('link', 'home.others')} options={lists} value={list} onpick={onlist} /></div>{/if}
  <div class="tiles" onwheel={wheel}>
    {#each tiles as o (o.id)}
      <button type="button" onclick={(e) => o.pick(e.currentTarget)}>
        {#if o.console}<span class="pad"><Icon name="pad" /></span>{:else}<Thumb picture={o.picture} tint={o.tint} off={o.off} />{/if}
        <span><b>{o.name}</b><small><Dot state={o.dot ?? 'on'} />{o.state}</small></span>
      </button>
    {/each}
  </div>
  <span class="plus"><Button kind="bare" icon="plus" bind:el={plus} aria-haspopup="menu" aria-expanded={plusOpen} onclick={onplus}>{tx('link', 'titles.plus')}</Button></span>
</nav>

<style>
  .row {
    position: absolute;
    left: 40px;
    right: 28px;
    bottom: 20px;
    display: flex;
    align-items: center;
    gap: 26px;
    height: 72px;
  }
  .lists {
    flex: none;
  }
  .tiles {
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    /* L'ombre et le coin des vignettes ne se coupent pas au bord de la rangée qui défile. */
    padding: 14px 0;
  }
  .tiles > button {
    flex: none;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 8px 18px 8px 8px;
    border-radius: 14px;
    transition: background 0.2s;
  }
  .tiles > button:hover {
    background: color-mix(in srgb, var(--kn-surface) 70%, transparent);
  }
  .tiles > button:hover :global(.vg img) {
    transform: scale(1.03);
  }
  .tiles > button:focus-visible {
    outline-offset: -2px;
  }
  b {
    display: block;
    font-weight: 620;
    font-size: 16px;
    white-space: nowrap;
    max-width: 16em;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--kn-muted);
    font-size: 14.5px;
    margin-top: 2px;
    white-space: nowrap;
  }
  .pad {
    display: grid;
    place-items: center;
    width: 54px;
    height: 54px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--kn-surface) 70%, transparent);
    font-size: 22px;
  }
  .plus {
    margin-left: auto;
    flex: none;
  }
</style>
