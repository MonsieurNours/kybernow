<!-- La connexion à côté du bloc : le nom, les trois étapes, « Annuler ». Tout reste visible tant que l'image n'est pas là (docs/plongee.md, règle 1). -->
<script lang="ts">
  import { Button } from '$cristal'
  import { tx } from '$cristal/texts'
  import type { Steps as StepsModel } from '../../../../../brand/v3/produits/web/etapes.js'
  import Steps from './Steps.svelte'

  let {
    name,
    sub,
    steps,
    first,
    titles = false,
    journey = false,
    stele = false,
    cancellable = true,
    side = null,
    oncancel,
    onstep,
    onwake,
  }: {
    name: string
    /** « Sur {ordinateur} » quand le nom est celui d'un titre. */
    sub?: string
    steps: StepsModel
    first?: string
    titles?: boolean
    /** Depuis une page à côté du bloc (après un échec, un ajout) : la connexion garde sa mise en page. */
    journey?: boolean
    /** Une console : à côté de sa stèle. */
    stele?: boolean
    cancellable?: boolean
    /** Le bloc est à cheval sur ce bord (écran en plus) : le texte prend le côté libre. */
    side?: 'left' | 'right' | null
    oncancel: () => void
    onstep?: (n: number, of: number) => void
    onwake?: (wake: () => void) => void
  } = $props()
</script>

<div class="connecting" class:acts={journey} class:titles class:journey class:stele class:free={side === 'right'}>
  <b class="name">{name}</b>
  {#if sub}<small>{sub}</small>{/if}
  <Steps {steps} {first} {onstep} {onwake} />
  <Button size={journey ? 'large' : 'normal'} disabled={!cancellable} onclick={oncancel}>{tx('link', 'connection.cancel')}</Button>
</div>

<style>
  .connecting {
    position: absolute;
    left: calc(var(--left) * 1px + 590px);
    top: calc(var(--top) * 1px + 214px);
    width: 640px;
  }
  .titles {
    left: calc(var(--left) * 1px + 474px);
    top: calc(var(--top) * 1px + 132px);
    width: 760px;
  }
  .stele {
    left: calc(var(--left) * 1px + 536px);
    top: calc(var(--top) * 1px + 206px);
    width: 704px;
  }
  .free {
    left: calc(var(--left) * 1px + 96px);
  }
  .name {
    display: block;
    font-size: 30px;
    font-weight: 640;
    font-stretch: 125%;
    letter-spacing: -0.02em;
    overflow-wrap: anywhere;
  }
  .journey {
    left: calc(var(--left) * 1px + 566px);
    top: 64px;
    bottom: 24px;
    width: 650px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: flex-start;
  }
  .journey .name {
    font-size: 44px;
    letter-spacing: -0.028em;
    line-height: 1.04;
    margin-left: -0.03em;
  }
  .journey > :global(.steps) {
    margin: 20px 0 0;
  }
  .journey > :global(.kn-bt) {
    margin-top: 12px;
  }
  .connecting > small {
    display: block;
    margin-top: 4px;
    color: var(--kn-muted);
  }
</style>
