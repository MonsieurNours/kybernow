<!-- La session d'écran est finie : la clé de nouveau, si elle peut encore ouvrir ; « Vos ordinateurs » chez le relais. -->
<script lang="ts">
  import { Button } from '$cristal'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { canReopen, START, type ScreenEnd } from './screen.svelte'

  let { end }: { end: ScreenEnd } = $props()
  const key = $derived(canReopen(end.code))
</script>

{#if key}<Button kind="primary" size="large" href={`${START}?lang=${i18n.lang}`}>{t('cristal.fromRelay.useKey')}</Button>{/if}
{#if end.again}<Button kind={key ? 'outline' : 'primary'} size="large" href={end.again} rel="noreferrer">{t('cristal.fromRelay.computers')}</Button>{/if}
