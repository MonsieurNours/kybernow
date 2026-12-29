<!-- Les pages hors de la première installation, et la dernière : l'app s'ouvre. -->
<script lang="ts">
  import { Button, Dot, Icon, Toggle } from '$cristal'
  import { lang } from '$cristal/texts'
  import { send } from './bridge'
  import { app, check, retry, short, uninstall, update } from './state.svelte'
  import { s, t } from './texts'

  const b = short(app.version)
  const task = $derived(app.percent < 84 ? 'copyingFiles' : app.percent < 96 ? 'startMenuAndPairingLinks' : 'addingItToYourInstalled')
  const mb = (n: number) => Math.round(n / 1e6)
  const close = () => send({ cmd: 'close' })
  const NEWS = { fr: 'https://www.kybernow.app/nouveautes/', en: 'https://www.kybernow.app/en/whats-new/' }
</script>

{#if app.screen === 'last'}
  <h1 tabindex="-1">{app.finished ? s('installProgress.kybernowLinkIsInstalled') : t('installing')}</h1>
  <p class="lead">{t('opens_soon')}</p>
  {#if app.finished}<p class="wait"><Dot /> <span>{s('found.openKybernowLink')}</span></p>
  {:else}<div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(app.percent)} aria-label={s(`installProgress.${task}`)}><i style:scale="{app.percent / 100} 1"></i></div><p class="note" aria-live="polite">{s(`installProgress.${task}`)}</p>{/if}
{:else if app.screen === 'update'}
  <h1 tabindex="-1">{s('upgrade.aNewVersionIsAvailable')}</h1>
  <p class="lead">{s('upgrade.youreMovingFromVersionTo', { a: short(app.existing ?? ''), b })}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={() => update()}>{s('upgrade.update')}</Button><Button kind="bare" onclick={() => send({ cmd: 'openUrl', url: NEWS[lang()] })}>{s('upgrade.whatsNew')}</Button></div>
{:else if app.screen === 'older'}
  <h1 tabindex="-1">{t('older.title')}</h1>
  <p class="lead">{t('older.text', { a: short(app.existing ?? ''), b })}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={close}>{t('older.keep', { a: short(app.existing ?? '') })}</Button><Button kind="bare" onclick={() => update()}>{t('older.install', { b })}</Button></div>
{:else if app.screen === 'progress'}
  <h1 tabindex="-1">{s('upgrade.updating')}</h1>
  <p class="lead">{app.repair ? s('alreadyInstalled.putsTheFilesAndShortcuts') : s('upgrade.kybernowLinkWillReopenIn')}</p>
  <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(app.percent)} aria-label={s('upgrade.updating')}><i style:scale="{app.percent / 100} 1"></i></div>
  <p class="note" aria-live="polite">{s(`installProgress.${task}`)}</p>
{:else if app.screen === 'finished'}
  <h1 tabindex="-1">{app.repair ? s('alreadyInstalled.kybernowLinkIsRepaired') : s('upgrade.kybernowLinkIsInPlace', { b })}</h1>
  <p class="lead">{s('upgrade.yourComputersAndTheirSettings')}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={() => send({ cmd: 'launch' })}>{s('found.openKybernowLink')}</Button><Button kind="bare" onclick={close}>{s('upgrade.close')}</Button></div>
{:else if app.screen === 'installed'}
  <h1 tabindex="-1">{s('alreadyInstalled.kybernowLinkIsAlreadyInstalled', { b })}</h1>
  <p class="lead">{s('alreadyInstalled.whatWouldYouLikeTo')}</p>
  <div class="rows">
    <section class="single"><button type="button" class="other" onclick={() => ((app.repair = true), update())}><span><b>{s('alreadyInstalled.repair')}</b><small>{s('alreadyInstalled.putsTheFilesAndShortcuts')}</small></span><Icon name="suite" /></button></section>
    <section class="single"><button type="button" class="other" onclick={() => (app.screen = 'uninstall')}><span><b>{s('alreadyInstalled.uninstall')}</b><small>{s('alreadyInstalled.youChooseWhatThisPc')}</small></span><Icon name="suite" /></button></section>
  </div>
{:else if app.screen === 'uninstall'}
  <h1 tabindex="-1">{s('uninstall.uninstallKybernowLink')}</h1>
  <p class="lead">{s('uninstall.theAppAndItsShortcuts')}</p>
  <div class="setting"><div><b id="u-keep">{s('uninstall.keepYourComputersAndSettings')}</b><small id="u-help">{s(app.keep ? 'uninstall.theyllBeThereIfYou' : 'uninstall.yourListOfComputersTheir')}</small></div><Toggle labelledby="u-keep" describedby="u-help" on={app.keep} disabled={app.removing} onchange={(on) => (app.keep = on)} /></div>
  <div class="acts"><Button size="large" class="danger" disabled={app.removing} onclick={uninstall}>{s('uninstall.uninstall')}</Button><Button kind="bare" disabled={app.removing} onclick={() => (app.screen = 'installed')}>{s('uninstall.back')}</Button></div>
{:else if app.screen === 'removed'}
  <h1 tabindex="-1">{s('uninstall.kybernowLinkHasBeenUninstalled')}</h1>
  <p class="lead">{s(app.keep ? 'uninstall.yourComputersAndSettingsAre' : 'uninstall.nothingFromKybernowLinkIs')}</p>
  <div class="acts"><Button size="large" onclick={close}>{s('upgrade.close')}</Button></div>
{:else if app.screen === 'open'}
  <h1 tabindex="-1">{s('appOpen.kybernowLinkIsOpen')}</h1>
  <p class="lead">{t('update_closes')}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={() => update(true)}>{s('appOpen.closeAndUpdate')}</Button><Button kind="bare" onclick={close}>{s('appOpen.later')}</Button></div>
{:else if app.screen === 'stuck'}
  <h1 tabindex="-1">{s('appOpen.kybernowLinkWontClose')}</h1>
  <p class="lead">{s('appOpen.quitItFromItsIcon')}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={retry}>{s('diskSpace.tryAgain')}</Button><Button kind="bare" onclick={close}>{s('appOpen.later')}</Button></div>
{:else if app.screen === 'space'}
  <h1 tabindex="-1">{s('diskSpace.thereIsntEnoughSpace')}</h1>
  <p class="lead">{s('diskSpace.kybernowLinkNeedsMbThere', { a: mb(app.needed), b: mb(app.free) }).replace('C:', app.drive)}</p>
  <div class="room"><div><span>{s('diskSpace.freeSpaceOnC').replace('C:', app.drive)}</span><b>{mb(app.free)} / {mb(app.needed)} {lang() === 'fr' ? 'Mo' : 'MB'}</b></div><p><i style:width="{Math.min(100, (app.free / app.needed) * 100)}%"></i></p></div>
  <div class="acts"><Button kind="primary" size="large" disabled={!app.checked} onclick={check}>{s('diskSpace.tryAgain')}</Button><Button kind="bare" size="large" onclick={close}>{s('upgrade.close')}</Button></div>
  <p class="note">{s('diskSpace.nothingHasBeenCopied')}</p>
{:else}
  <h1 tabindex="-1">{t('failed.title')}</h1>
  <p class="lead">{t(app.existing ? 'failed.kept' : 'failed.text')}</p>
  {#if app.failure?.message}<p class="note">{t('failed.reason', { reason: app.failure.message })}</p>{/if}
  <div class="acts"><Button kind="primary" size="large" onclick={retry}>{s('diskSpace.tryAgain')}</Button><Button kind="bare" onclick={close}>{s('upgrade.close')}</Button></div>
{/if}

<style>
  .room {
    margin-top: 26px;
  }
  .room div {
    display: flex;
    justify-content: space-between;
    font-size: 15px;
    color: var(--kn-text-second);
  }
  .room b {
    font: 500 12.5px/18.5px var(--kn-font-mono);
    color: var(--kn-text);
  }
  .room p {
    height: 8px;
    margin-top: 9px;
    border-radius: 4px;
    overflow: hidden;
    background: var(--kn-line);
  }
  .room i {
    display: block;
    height: 100%;
    background: var(--kn-warn);
  }
</style>
