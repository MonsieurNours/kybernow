<!-- Une question de la Station avant un changement qui a des suites : ses mots, et « Désactiver » ou « Annuler ». -->
<script lang="ts">
  import { Button, Surface } from '$cristal'
  import { t } from '../lib/i18n/index.svelte'

  let { text, onyes, onclose }: { text: string; onyes: () => void; onclose: () => void } = $props()
  let open = $state(true)
  function leave(yes: boolean) {
    if (!open) return
    open = false
    if (yes) onyes()
    setTimeout(onclose, 400)
  }
</script>

<Surface {open} onclose={() => leave(false)} role="alertdialog" place="dialog" class="rg-ask" label={t('settings.are_you_sure')} describedby="rg-ask" focus="[data-no]">
  <p id="rg-ask">{text}</p>
  <div class="rg-bts"><Button kind="primary" onclick={() => leave(true)}>{t('settings.turn_off')}</Button><Button data-no onclick={() => leave(false)}>{t('common.cancel')}</Button></div>
</Surface>
