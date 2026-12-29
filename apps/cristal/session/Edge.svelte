<!-- Le trait du bord haut, pour une page qui le porte elle-même : il se montre quand le pointeur bouge ; un clic ouvre la barre. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'

  let { shown, onopen }: { shown: boolean; onopen: () => void } = $props()
</script>

<div class="ks" data-theme="dark"><button type="button" class="ks-fente" class:la={shown} aria-label={tx('session', 'common.openTheSessionBar')} onclick={onopen}><i></i></button></div>
