<!-- Un navigateur ne joue le son qu'après un geste : ce bouton le demande. -->
<script lang="ts">
  import { tx } from '$cristal/texts'
  import { ICONS } from '../../../../brand/v3/produits/web/symboles.js'
  import { isTouch } from './device'

  let { onclick }: { onclick: () => void } = $props()
</script>

<div class="ks" data-app={isTouch ? 'tactile' : undefined} data-theme="dark"><button type="button" class="ks-sonb" onpointerdown={(e) => e.preventDefault()} {onclick}><svg class="ks-ic" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.muet} /></svg><span>{tx('session', isTouch ? 'web.tapForSound' : 'web.clickForSound')}</span></button></div>
