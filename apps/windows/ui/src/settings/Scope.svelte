<!-- Pour qui vaut un réglage : le demi-carré de cet appareil, ou celui de l'ordinateur (tous les appareils). -->
<script lang="ts">
  import { HALF_BOTTOM, HALF_TOP } from './scenes'

  let { computer }: { computer: boolean } = $props()
</script>

<svg class="o-por" viewBox="-1 -1 50 50" aria-hidden="true"><path class:on1={computer} d={HALF_TOP} /><path class:on2={!computer} d={HALF_BOTTOM} /></svg>
