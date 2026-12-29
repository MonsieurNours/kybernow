<!-- La poignée au toucher, au bord droit, en deux moitiés : le menu, et le clavier. Elle glisse le long du bord. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import type { Tint } from '../../../brand/v3/produits/web/symboles.js'
  import Ic from './Ic.svelte'

  let {
    tint,
    keyboard,
    high = false,
    hidden = false,
    onopen,
    onkeyboard,
    el = $bindable(null),
  }: { tint: Tint; keyboard?: boolean; /** Tout en haut : le clavier de l'appareil est ouvert. */ high?: boolean; hidden?: boolean; onopen: () => void; onkeyboard: () => void; el?: HTMLElement | null } = $props()

  let top: number | null = $state(null)
  let drag: { id: number; y: number; top: number } | null = null
  let dragged = false
  function down(e: PointerEvent) {
    dragged = false
    drag = { id: e.pointerId, y: e.clientY, top: el!.offsetTop }
  }
  function move(e: PointerEvent) {
    if (e.pointerId !== drag?.id) return
    const dy = e.clientY - drag.y
    if (!dragged && Math.abs(dy) <= 6) return
    if (!dragged) el!.setPointerCapture(e.pointerId)
    dragged = true
    top = Math.max(8, Math.min(el!.parentElement!.clientHeight - el!.offsetHeight - 8, drag.top + dy))
  }
  const up = () => (drag = null)
  /** Après un glissement, le doigt levé n'ouvre rien. */
  const press = (act: () => void) => () => (dragged ? (dragged = false) : act())
</script>

<div class="ks" data-app="tactile" data-theme="dark" data-tint={tint}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ks-poignee" class:haut={high} hidden={hidden} style:top={top !== null && !high ? `${top}px` : null} style:margin-top={top !== null ? '0' : null} bind:this={el} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
    <button type="button" aria-label={tx('session', 'common.openTheSessionBar')} onclick={press(onopen)}><Ic name="retour" /></button>
    {#if keyboard !== undefined}<button type="button" aria-label={tx('session', 'common.keyboard')} aria-pressed={keyboard} onclick={press(onkeyboard)}><Ic name="clavier" /></button>{/if}
  </div>
</div>
