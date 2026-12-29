<script lang="ts">
  import { Button, Dot } from '$cristal'
  import { tx } from './texts'
  import { host, send } from './bridge'
  import { allGranted, app, toDevice } from './state.svelte'

  const T = (key: string, vars = {}) => tx('installer', `done.${key}`, vars)
  const lead = $derived(app.device ? T('text', { appareil: app.device }) : app.asIs ? tx('installer', 'station.installer.yourDevicesReconnectWithNothing') : T('noDevice'))
  function account() {
    app.accountOnly = true
    app.access = ''
    app.screen = 'access'
  }
</script>

<h1 tabindex="-1">{T('title')}</h1>
<p class="i-lead">{lead}</p>
<div class="i-act">
  {#if app.needReboot}
    <Button kind="primary" size="large" disabled={app.passwordWait} onclick={() => send({ cmd: 'reboot', resume: false })}>{T('rebootNow')}</Button>
    <Button size="large" disabled={app.passwordWait} onclick={() => send({ cmd: 'close' })}>{T('finish')}</Button>
  {:else}
    <Button kind="primary" size="large" disabled={app.passwordWait} onclick={() => send({ cmd: 'close' })}>{T('finish')}</Button>
    <Button size="large" icon="plus" onclick={toDevice}>{T('add')}</Button>
  {/if}
</div>
{#if app.passwordWait}<p class="i-wait" aria-live="polite"><Dot state="waiting" /> {tx('installer', 'access.local.saving')}</p>{/if}
{#if app.needReboot}<p class="i-note">{T('reboot')}</p>{/if}
{#if host.mac && !allGranted()}<p class="i-note">{tx('installer', 'permissions.missing')}</p>{/if}
{#if app.options.startWithWindows}<p class="i-note kn-second">{T(host.mac ? 'menubar' : 'tray')}</p>{/if}
{#if app.asIs && !app.existing?.attached && app.account !== 'ok'}
  <div class="i-act"><Button kind="bare" onclick={account}>{tx('installer', 'access.account.button')}</Button></div>
{/if}
