<!--
  La Station depuis le client web : sa version, « Redémarrer la Station », « Mettre à jour la Station » quand une
  version s'installe depuis un appareil, et le compte de la session. Admin garde le reste.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button } from '$cristal'
  import { t } from '../lib/i18n/index.svelte'
  import { streamUser, type Info } from './backend'
  import { cancelConfirm, run, station } from './station.svelte'

  let { info }: { info: Info | null } = $props()

  let account = $state<string | null>(null)

  onMount(() => {
    streamUser(info?.stream_user)
      .then((user) => (account = user))
      .catch(() => {})
  })

  const st = $derived(info?.station ?? null)
  /** Station d'avant la 0.5.0 : ni version ni commandes pour les appareils. */
  const tooOld = $derived(!!info && !info.station)
  const restarting = $derived(station.running === 'restart' || !!st?.restarting)
  const updating = $derived(station.running === 'update' || !!st?.update.installing)
  const busy = $derived(restarting || updating)
  const canUpdate = $derived(!!st?.update.available && st.update.installable && !st.update.requires_setup)
</script>

{#if st}<div class="set"><div><b>{t('web.station.version', { version: st.version })}</b><p>{st.update.available && st.update.version ? t('web.station.available', { version: st.update.version }) : t('web.station.upToDate')}</p></div></div>{/if}
{#if tooOld}<p class="kn-second">{t('web.station.tooOld')}</p>{/if}
{#if busy}<p role="status">{t(restarting ? 'web.station.restarting' : 'web.station.updating')}</p>{/if}
{#if station.confirm}
  {@const c = station.confirm}
  <div role="alertdialog" aria-labelledby="station-confirm" aria-describedby="station-confirm-text">
    <b id="station-confirm">{t('web.station.connected', { device: c.device })}</b>
    <p id="station-confirm-text">{t(c.action === 'restart' ? 'web.station.cutRestart' : 'web.station.cutUpdate')}</p>
    <div class="acts"><Button size="small" onclick={() => run(c.action, true)}>{t(c.action === 'restart' ? 'web.station.restartAnyway' : 'web.station.updateAnyway')}</Button><Button size="small" kind="bare" onclick={cancelConfirm}>{t('web.station.cancel')}</Button></div>
  </div>
{/if}
{#if station.message}<p class="kn-error" role="alert">{station.message}</p>{/if}
<div class="set"><div><b>{t('web.station.openAdmin')}</b><p>{t('web.station.adminHelp')}</p></div><Button size="small" href="/">{t('web.station.openAdmin')}</Button></div>
{#if st}
  <div class="set"><div><b>{t('web.station.restart')}</b><p>{t('web.station.restartHelp')}</p></div><Button size="small" disabled={busy || !!station.confirm} onclick={() => run('restart')}>{t('web.station.restart')}</Button></div>
  {#if canUpdate && st.update.version}
    <div class="set"><div><b>{t('web.station.update')}</b><p>{t('web.station.updateHelp', { version: st.update.version })}</p></div><Button size="small" disabled={busy || !!station.confirm} onclick={() => run('update')}>{t('web.station.update')}</Button></div>
  {:else if st.update.available && st.update.requires_setup && st.update.version}<p class="kn-second">{t('web.station.requiresSetup', { version: st.update.version })}</p>{/if}
{/if}
{#if account}<dl class="facts"><div><dt>{t('web.station.account')}</dt><dd class="kn-code-text">{account}</dd></div></dl>{/if}
