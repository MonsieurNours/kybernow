<!-- « Hors de chez vous ? » : l'ordinateur n'est pas sur ce réseau, un compte le retrouve d'où l'on est. -->
<script lang="ts">
  import { Button, Icon, Surface } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'

  let { name, signInLabel, onsignin, onsignup, onclose }: { name: string; signInLabel: string | null; onsignin: () => void; onsignup: () => void; onclose: () => void } = $props()
  const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
  let open = $state(true)
  function leave(then?: () => void) {
    if (!open) return
    open = false
    then?.()
    setTimeout(onclose, 380)
  }
</script>

<Surface {open} onclose={() => leave()} place="dialog" class="away-ask" labelledby="away-t">
  <div class="pass" aria-hidden="true"><Icon name="laptop" /><i></i><BlockThumb off /></div>
  <h2 id="away-t">{f('accountHint.awayFromHome')}</h2>
  <p>{f('accountHint.isntOnThisNetworkTo', { n: name })}</p>
  <div class="acts">
    <Button kind="primary" size="large" onclick={() => leave(onsignin)}>{signInLabel ?? f('account.connectAnAccount')}</Button>
    <Button size="large" onclick={() => leave(onsignup)}>{f('account.createAnAccount')}</Button>
    <Button kind="bare" onclick={() => leave()}>{f('accountHint.notNow')}</Button>
  </div>
</Surface>

<style>
  /* Les trois réponses tiennent sur une ligne. */
  :global(.at-dialog > .surface.away-ask) {
    width: min(640px, 100% - 40px);
  }
  .pass {
    display: flex;
    align-items: center;
    gap: 18px;
    margin-bottom: 20px;
    font-size: 40px;
    color: var(--kn-text-second);
  }
  .pass i {
    width: 60px;
    height: 2px;
    background: repeating-linear-gradient(90deg, var(--kn-line-strong) 0 6px, transparent 6px 12px);
  }
  .pass :global(.thumb) {
    font-size: 64px;
  }
  h2 {
    font-size: 29px;
    letter-spacing: -0.024em;
  }
  p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 26px;
  }
</style>
