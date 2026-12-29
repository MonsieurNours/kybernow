<!-- « Retrouvez vos ordinateurs partout » : l'invitation au compte, dans la rangée du bas. Tout le cadre connecte ; la croix la range. -->
<script lang="ts">
  import { Icon } from '$cristal'
  import { tx } from '$cristal/texts'

  let { last, disabled = false, onsignin, onclose }: {
    /** Elle est déjà revenue une fois : « Ne plus afficher ». */
    last: boolean
    disabled?: boolean
    onsignin: () => void
    onclose: () => void
  } = $props()
  const f = (k: string) => tx('link', `start.${k}`)
  const close = $derived(f(last ? 'accountHint.dontShowAgain' : 'common.close'))
</script>

<section>
  <button type="button" class="go" {disabled} onclick={onsignin}><Icon name="accounts" /><span><b>{f('accountHint.findYourComputersEverywhere')}</b><small>{f('accountHint.onAllYourDevicesEven')}</small></span></button>
  <button type="button" class="x" aria-label={close} title={close} onclick={onclose}><Icon name="non" /></button>
</section>

<style>
  section {
    display: flex;
    flex: none;
    align-items: center;
    margin-left: auto;
    border-radius: 12px;
    background: color-mix(in srgb, var(--kn-surface) 80%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--kn-accent) 55%, transparent);
    text-shadow: none;
  }
  .go {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 62px;
    padding: 8px 4px 8px 18px;
    border-radius: 12px;
    text-align: left;
  }
  .go :global(.kn-pic) {
    font-size: 19px;
    color: var(--kn-accent);
  }
  b,
  small {
    display: block;
    white-space: nowrap;
  }
  b {
    font-size: 15.5px;
    font-weight: 620;
  }
  small {
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .x {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 8px;
    font-size: 14px;
    color: var(--kn-text-second);
  }
  .x:hover {
    background: color-mix(in srgb, var(--kn-text) 9%, transparent);
  }
</style>
