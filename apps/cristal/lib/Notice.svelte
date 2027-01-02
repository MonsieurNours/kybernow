<!--
  Un mot bref en bas de la fenêtre. Un avis qui en remplace un autre change son texte sans rejouer l'entrée ;
  reçu pendant une fermeture, il revient d'où elle en est. Il ne prend aucun clic : ce qu'il couvre répond toujours. Toujours sur fond sombre, dans la teinte de l'endroit.
-->
<script lang="ts" module>
  import type { IconName } from '../../../brand/v3/produits/web/symboles.js'

  /** `ok` : l'avis reste jusqu'à ce bouton (« OK »). */
  export type NoticeText = { text: string; icon?: IconName; ok?: string; /** Distingue deux avis au même texte, l'un après l'autre. */ key?: number }
</script>

<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import { close, open } from '../../../brand/v3/produits/web/mouvement.js'
  import Button from './Button.svelte'
  import Icon from './Icon.svelte'
  import { hideNotice, showNotice } from './layer'

  let { notice, onend, ms = 3400 }: { notice: NoticeText | null; onend: () => void; ms?: number } = $props()

  let shown = $state<NoticeText | null>(null)
  let zone: HTMLElement
  let layerEl: HTMLElement
  let el: HTMLElement | null = $state(null)
  let tint = $state<string>()
  let turn = 0
  /** Son bouton arrive sous un appui déjà parti : rien pendant une demi-seconde, chaque fois qu'il apparaît. */
  let since = 0
  /** L'entrée a été jouée et la sortie n'a pas commencé. */
  let up = false

  $effect(() => {
    const next = notice
    untrack(() => (next ? say(next) : shown && hush()))
    if (!next || next.ok) return
    const timer = setTimeout(() => onend(), ms)
    return () => clearTimeout(timer)
  })
  onDestroy(() => {
    turn++
    if (layerEl) hideNotice(layerEl)
  })

  async function say(next: NoticeText) {
    const n = ++turn
    if (!up || shown?.ok !== next.ok || shown?.text !== next.text || shown?.key !== next.key) since = performance.now()
    shown = next
    tint = (zone.closest('[data-tint]') as HTMLElement | null)?.dataset.tint
    await tick()
    if (n !== turn || !el || up) return
    up = true
    showNotice(layerEl)
    open(el, { items: [] })
  }
  async function hush() {
    const n = ++turn
    up = false
    if (el) await close(el)
    if (n !== turn) return
    shown = null
    hideNotice(layerEl)
  }
</script>

<div data-kn-live bind:this={zone}>
  <!-- La zone vit toujours : un lecteur d'écran n'annonce qu'un changement dans une zone déjà là. -->
  <div class="kn-sr" role="status">{shown?.text ?? ''}</div>
  <div class="kn-layer say" popover="manual" data-theme="dark" data-tint={tint} aria-hidden={shown?.ok ? undefined : 'true'} bind:this={layerEl}>
    {#if shown}<p class:asks={!!shown.ok} bind:this={el}><Icon name={shown.icon ?? 'ok'} /><span aria-hidden="true">{shown.text}</span>{#if shown.ok}<Button size="small" onclick={() => performance.now() - since >= 500 && onend()}>{shown.ok}</Button>{/if}</p>{/if}
  </div>
</div>

<style>
  /* En haut de la page : cachée en bas, elle l'allongeait d'un point. */
  [role='status'] {
    left: 0;
    top: 0;
  }
  .kn-layer.say {
    pointer-events: none;
    z-index: 30;
  }
  p {
    position: absolute;
    box-sizing: border-box;
    margin: 0;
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
    border-radius: var(--kn-r-window);
    background: var(--kn-surface);
    color: var(--kn-text);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font-weight: 550;
    text-shadow: none;
  }
  .asks {
    padding-right: 8px;
    pointer-events: auto;
  }
  p :global(.kn-pic) {
    color: var(--kn-accent);
  }
  @media (forced-colors: active) {
    p {
      border: 1px solid CanvasText;
    }
  }
</style>
