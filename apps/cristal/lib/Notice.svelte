<!-- Un mot bref en bas de la page. Un avis qui en remplace un autre change son texte sans rejouer l'entrée. -->
<script lang="ts" module>
  import type { IconName } from '../../../brand/v3/produits/web/symboles.js'

  export type NoticeText = { text: string; icon?: IconName }
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { close, open } from '../../../brand/v3/produits/web/mouvement.js'
  import Icon from './Icon.svelte'

  let { notice, onend, ms = 3400 }: { notice: NoticeText | null; onend: () => void; ms?: number } = $props()

  let shown = $state<NoticeText | null>(null)
  let el: HTMLElement | null = $state(null)

  $effect(() => {
    const next = notice
    if (!next) {
      if (shown && el) close(el).then(() => !notice && (shown = null))
      return
    }
    const fresh = !shown
    shown = next
    if (fresh) tick().then(() => el && open(el, { items: [] }))
    const timer = setTimeout(onend, ms)
    return () => clearTimeout(timer)
  })
</script>

<!-- La zone vit toujours : un lecteur d'écran n'annonce qu'un changement dans une zone déjà là. -->
<div role="status">
  {#if shown}<p bind:this={el}><Icon name={shown.icon ?? 'ok'} /><span>{shown.text}</span></p>{/if}
</div>

<style>
  p {
    position: absolute;
    z-index: 30;
    left: 50%;
    bottom: 104px;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    width: max-content;
    max-width: calc(100% - 40px);
    padding: 10px 20px 10px 16px;
    border-radius: 12px;
    background: #0e141a;
    color: #e3edf0;
    box-shadow: inset 0 0 0 1px #2b3742;
    font-weight: 550;
    text-shadow: none;
  }
  p :global(.kn-pic) {
    color: #9a8cff;
  }
  :global([data-tint='glacier']) p :global(.kn-pic) {
    color: #5cc8e8;
  }
  @media (forced-colors: active) {
    p {
      border: 1px solid CanvasText;
    }
  }
</style>
