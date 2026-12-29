<!-- Une ligne à interrupteur. Impossible, elle garde sa place et dit pourquoi ; un clic le redit dans un avis. -->
<script lang="ts">
  import type { Flip } from './facts'

  let { title, flip, onflip, refuse, named = title }: { title: string; flip: Flip; onflip: (on: boolean) => void; refuse?: (why: string) => void; named?: string } = $props()
</script>

<div class="ks-l sw" class:non={!!flip.why} class:averti={flip.warn}>
  <div><b>{title}</b>{#if flip.why || flip.help}<p>{flip.why || flip.help}</p>{/if}</div>
  <div class="ks-c">
    <button type="button" class="ks-sw" role="switch" aria-checked={flip.on} aria-label={named} aria-disabled={flip.why ? 'true' : undefined} onclick={() => (flip.why ? refuse?.(flip.why) : onflip(!flip.on))}><i></i></button>
  </div>
</div>
