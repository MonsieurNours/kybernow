<!-- Les écrans hors du parcours : blocage, Station en place, copie seule, échec, retrait (portail.js, « inst »). -->
<script lang="ts">
  import { Button, Dot, Expand, Icon, Toggle } from '$cristal'
  import { lang, tx } from './texts'
  import { host, mode, send, type Permission } from './bridge'
  import { allGranted, app, begin, check, DOWNLOAD, holding, permissionsDone, phase, phases, remove, retry } from './state.svelte'

  const S = (key: string, vars = {}) => tx('installer', `station.installer.${key}`, vars)
  const I = (key: string, vars = {}) => tx('installer', key, vars)
  let detail = $state(false)

  /** La copie, dite en quatre lignes ; une étape de la fin s'ajoute si c'est elle qui s'est arrêtée. */
  const LINES = $derived(host.mac ? phases().map((p) => ({ text: () => I(`progress.${p.id}`), tasks: p.tasks })) : [
    { text: () => S('kyberEngine'), tasks: ['files', 'service'] },
    { text: () => S('certificateOfThisComputer'), tasks: ['cert'] },
    { text: () => S('virtualDisplay'), tasks: ['vdd'] },
    { text: () => S('controllersAndSound'), tasks: ['gamepad', 'audio', 'micro'] },
  ])
  const lines = $derived.by(() => {
    if (host.mac) return LINES
    const extra = [
      { text: () => I('progress.tasks.firewall'), tasks: ['firewall'] },
      { text: () => I('progress.tasks.start'), tasks: ['admin', 'finish'] },
    ].filter((l) => phase(l.tasks) === 'failed')
    return [...LINES, ...extra]
  })
  const why = $derived.by(() => {
    const f = app.failure
    if (!f) return { title: '', text: '' }
    if (f.task === 'uninstall') return { title: I('removal.failed'), text: host.mac ? f.message : '' }
    if (f.task === 'updating') return { title: I('errors.updating.title'), text: I('errors.updating.text') }
    if (f.task === 'damaged') return { title: I('errors.damaged.title'), text: I('errors.damaged.text') }
    if (f.task === 'disk') return { title: S('theInstallationStopped'), text: f.message }
    if (f.reboot && f.task === 'vdd') return { title: S('theInstallationStopped'), text: S('theVirtualDisplayCouldntBe') }
    // Sur Mac, l'installateur dit déjà la raison en clair (mot de passe annulé, port muet).
    if (host.mac) return { title: S('theInstallationStopped'), text: f.message }
    return { title: S('theInstallationStopped'), text: I(f.task === 'files' ? 'errors.install.text' : 'errors.install.other') }
  })
  // « 0.90 », et non « 0.90.0 » : le correctif ne se dit que s'il y en a un.
  const version = app.version || __APP_VERSION__.replace(/\.0$/, '')
  const PERMISSIONS: { which: Permission; icon: 'ecran' | 'accounts' | 'micro'; title: string; why: string }[] = [
    { which: 'screen', icon: 'ecran', title: 'screenRecording', why: 'toSendThisMacsPicture' },
    { which: 'accessibility', icon: 'accounts', title: 'accessibility', why: 'soThatYourKeyboardAnd' },
    { which: 'microphone', icon: 'micro', title: 'microphone', why: 'toReadTheSoundOf' },
  ]
  const points = $derived(
    host.mac
      ? ['theAppTheEngineAnd', 'startingWithTheMacAnd', 'theKybernowSoundOutputSound', 'theThreePermissionsGrantedTo'].map((k) => S(k))
      : [0, 1, 2, 3].map((i) => I(`removal.items.${i}`)),
  )
  const update = $derived(app.update)
  const working = $derived(['download', 'install', 'restart'].includes(update.phase))
  function options() {
    app.showOptions = true
    app.screen = 'welcome'
  }
</script>

<div class="aside kn-rise">
  {#if app.screen === 'blocked'}
    <h1 tabindex="-1">{S('oneThingToFixBefore')}</h1>
    {#if app.unfit}
      <div class="i-alert"><Icon name="alerte" /><div><p>{app.unfit}</p></div></div>
      <div class="i-act"><Button size="large" onclick={() => send({ cmd: 'close' })}>{I('close')}</Button></div>
    {:else}
    <p class="i-lead">{S('everythingElseIsReady')}</p>
    <div class="i-alert"><Icon name="alerte" /><div><b>{S('theGraphicsDriverIsToo')}</b><p>{S('youNeedVersionOrLater', { requise: app.blocked?.required ?? '', actuelle: app.blocked?.current ?? '' })}</p></div></div>
    <div class="i-act">
      <Button kind="primary" size="large" icon="biais" onclick={() => send({ cmd: 'openUrl', url: 'https://www.nvidia.com/drivers/' })}>{S('openTheNvidiaWebsite')}</Button>
      <Button size="large" disabled={!app.checked} onclick={check}>{S('checkAgain')}</Button>
    </div>
    {/if}
  {:else if app.screen === 'existing'}
    <h1 tabindex="-1">{app.existing?.removed ? I('kept.title') : S('theStationIsAlreadyOn')}</h1>
    <p class="i-lead">{S('versionWhatShouldHappenTo', { version: app.existing?.version ?? '' })}</p>
    <form onsubmit={(e) => { e.preventDefault(); begin() }}>
      <div class="cards">
        <label class="card"><input type="radio" name="settings" checked={app.keep} onchange={() => (app.keep = true)} /><i></i><span><b>{S('keepMySettings')}</b><small>{S('yourDevicesReconnectWithNothing')}</small></span></label>
        <label class="card"><input type="radio" name="settings" checked={!app.keep} onchange={() => (app.keep = false)} /><i></i><span><b>{S('startAfresh')}</b><small>{S('allYourDevicesWillLose')}</small></span></label>
      </div>
      <div class="i-act">
        <Button kind="primary" size="large" type="submit">{S('installVersion', { version })}</Button>
        <Button kind="bare" icon="reglages" onclick={options}>{I('welcome.options')}</Button>
      </div>
    </form>
  {:else if app.screen === 'progress'}
    <h1 tabindex="-1">{I('progress.title')}</h1>
    <p class="i-lead" aria-live="polite">{I(app.percent < 55 ? 'progress.minute' : 'progress.seconds')}. {I('progress.lead')}</p>
    <ol class="tasks">
      {#each phases() as p (p.id)}
        {@const s = phase(p.tasks)}
        <li><Dot state={s === 'done' ? 'on' : s === 'now' ? 'waiting' : 'off'} /><b>{I(host.mac ? `progress.${p.id}` : `progress.tasks.${p.id}`)}</b><span>{s === 'done' ? S('done') : s === 'now' ? I('progress.now') : S('toCome')}</span></li>
      {/each}
    </ol>
  {:else if app.screen === 'failed'}
    <h1 tabindex="-1">{why.title}</h1>
    {#if why.text}<p class="i-lead">{why.text}</p>{/if}
    {#if app.failure && !['uninstall', 'updating', 'damaged', 'disk'].includes(app.failure.task)}
      <ol class="tasks">
        {#each lines as l, i (i)}
          {@const s = phase(l.tasks)}
          <li class:ko={s === 'failed'}><Dot state={s === 'done' ? 'on' : s === 'failed' ? 'alert' : 'off'} /><b>{l.text()}</b><span>{s === 'done' ? S('done') : s === 'failed' ? S('stoppedHere') : S('toCome')}</span></li>
        {/each}
      </ol>
    {/if}
    <div class="detail">
      <button type="button" aria-expanded={detail} aria-controls="technical" onclick={() => (detail = !detail)}><b>{S('viewTheTechnicalDetail')}</b><Icon name="bas" /></button>
      <Expand open={detail} id="technical"><pre class="i-code">{[...app.log.slice(-12), app.failure?.message].filter(Boolean).join('\n')}</pre></Expand>
    </div>
    <div class="i-act">
      {#if app.failure?.reboot}
        <Button kind="primary" size="large" disabled={holding()} onclick={() => send({ cmd: 'reboot', resume: true })}>{S('restartTheComputer')}</Button>
        <Button size="large" onclick={retry}>{S('tryAgain')}</Button>
      {:else if app.failure?.task === 'damaged'}
        <Button kind="primary" size="large" onclick={() => send({ cmd: 'openUrl', url: DOWNLOAD[lang()] })}>{I('errors.damaged.action')}</Button>
        <Button size="large" disabled={holding()} onclick={() => send({ cmd: 'close' })}>{I('close')}</Button>
      {:else}
        <Button kind="primary" size="large" onclick={retry}>{S('tryAgain')}</Button>
        <Button size="large" disabled={holding()} onclick={() => send({ cmd: 'close' })}>{I('close')}</Button>
      {/if}
    </div>
    {#if holding()}<p class="i-wait" aria-live="polite"><Dot state="waiting" /> {I('access.local.saving')}</p>{/if}
    {#if app.failure?.reboot}<p class="help">{S('theInstallationWillPickUp')}</p>{/if}
  {:else if app.screen === 'permissions'}
    <h1 tabindex="-1">{S(allGranted() ? 'allThreePermissionsAreGranted' : 'macosAsksForThreePermissions')}</h1>
    <p class="i-lead" aria-live="polite">{S(allGranted() ? 'theStationCanShowThis' : 'turnOnKybernowStationIn')}</p>
    <ul class="list">
      {#each PERMISSIONS as p (p.which)}
        <li>
          <Icon name={p.icon} />
          <div><b>{S(p.title)}</b><small>{S(p.why)}</small></div>
          {#if app.granted?.[p.which]}<span class="state"><Dot />{S('granted')}</span>
          {:else}<Button size="small" onclick={() => send({ cmd: 'requestPermission', which: p.which })}>{S('openTheSetting')}</Button>{/if}
        </li>
      {/each}
    </ul>
    <div class="i-act"><Button kind={allGranted() ? 'primary' : 'outline'} size="large" onclick={permissionsDone}>{mode === 'permissions' ? I('close') : S('continue')}</Button></div>
    {#if !allGranted()}<p class="help">{S('withoutThesePermissionsThePicture')}</p>{/if}
  {:else if app.screen === 'update'}
    {#if update.phase === 'failed'}
      <h1 tabindex="-1">{I('update.failed')}</h1>
      <p class="i-lead">{update.error}</p>
      <div class="i-act"><Button size="large" onclick={() => send({ cmd: 'close' })}>{I('close')}</Button></div>
    {:else if update.phase === 'done'}
      <h1 tabindex="-1">{I('update.done', { version: update.info?.version ?? '' })}</h1>
      <p class="i-lead">{I('update.doneLead')}</p>
      <div class="i-act"><Button kind="primary" size="large" onclick={() => send({ cmd: 'close' })}>{I('close')}</Button></div>
    {:else if !update.info}
      <h1 tabindex="-1" aria-live="polite">{I('update.checking')}</h1>
    {:else}
      <h1 tabindex="-1">{update.info.version ? I('update.title', { version: update.info.version }) : I('update.current')}</h1>
      <p class="i-lead" aria-live="polite">{working ? I(`update.${update.phase}`) : update.info.version ? I('update.lead') : I('update.currentLead', { version: update.info.current })}</p>
      {#if update.info.session && !working}<div class="i-alert"><Icon name="alerte" /><div><p>{I('update.session', { appareil: update.info.session })}</p></div></div>{/if}
      {#if update.info.refusal}<p class="kn-error">{update.info.refusal}</p>{/if}
      {#if update.info.version && update.info.notes.length}
        <h2>{I('update.notes')}</h2>
        <ul class="points">{#each update.info.notes as n (n)}<li>{n}</li>{/each}</ul>
      {/if}
      <div class="i-act">
        {#if update.info.version}
          <Button kind="primary" size="large" disabled={working || !!update.info.refusal} onclick={() => { app.update.phase = 'download'; send({ cmd: 'updateStart' }) }}>{I('update.button')}</Button>
          <Button size="large" disabled={working} onclick={() => send({ cmd: 'close' })}>{I('update.later')}</Button>
        {:else}<Button size="large" onclick={() => send({ cmd: 'close' })}>{I('close')}</Button>{/if}
        {#if update.info.page}<Button kind="bare" onclick={() => send({ cmd: 'openUrl', url: update.info!.page! })}>{I('update.all')}</Button>{/if}
      </div>
    {/if}
  {:else if app.screen === 'removal'}
    <h1 tabindex="-1">{host.mac ? S('removeKybernowStationFromThis') : I('removal.title')}</h1>
    <p class="i-lead">{S('yourDevicesWillNoLonger')}</p>
    <ul class="points">{#each points as p (p)}<li>{p}</li>{/each}</ul>
    <div class="keep">
      <div><b id="keep">{S('keepMySettingsAndMy')}</b><small id="keep-help">{S('ifYouReinstallYourDevices')}</small></div>
      <Toggle labelledby="keep" describedby="keep-help" on={app.kept} disabled={app.removing} onchange={(on) => (app.kept = on)} />
    </div>
    <div class="i-act">
      <Button size="large" disabled={app.removing} onclick={remove}>{S('uninstall')}</Button>
      <Button kind="bare" size="large" disabled={app.removing} onclick={() => send({ cmd: 'close' })}>{I('removal.cancel')}</Button>
    </div>
    <p class="help" aria-live="polite">{app.removing ? I('removal.running') : host.mac ? S('macosWillAskForYour') : I('removal.note')}</p>
  {:else if app.screen === 'removed'}
    <h1 tabindex="-1">{S('kybernowStationHasBeenRemoved')}</h1>
    <p class="i-lead">{app.kept && host.mac ? S('yourSettingsAndDevicesAre') : I(app.kept ? 'removal.kept' : 'removal.gone')}</p>
    <div class="i-act"><Button kind="primary" size="large" onclick={() => send({ cmd: 'close' })}>{I('close')}</Button></div>
  {/if}
</div>

<style>
  .aside {
    position: absolute;
    /* Devant la toile du bloc, qui couvre toute la fenêtre. */
    z-index: 2;
    left: 452px;
    right: 48px;
    top: 104px;
    bottom: 20px;
    padding: 0 4px 10px 3px;
    overflow-y: auto;
  }
  .aside > :global(* + *) {
    margin-top: 20px;
  }
  h1 {
    font-size: 35px;
    letter-spacing: -0.028em;
    outline: none;
  }
  .i-lead {
    margin-top: 12px !important;
  }
  .i-act {
    margin-top: 24px !important;
  }
  h2 {
    font-size: 20px;
  }
  .list {
    border-top: 1px solid var(--kn-line);
  }
  .list li {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 68px;
    padding: 10px 0;
    border-bottom: 1px solid var(--kn-line);
  }
  .list li > :global(.kn-pic) {
    font-size: 20px;
    color: var(--kn-muted);
  }
  .list div {
    flex: 1;
    min-width: 0;
  }
  .list b {
    font-size: 16.5px;
    font-weight: 600;
  }
  .list small {
    display: block;
    margin-top: 1px;
    font-size: 15px;
    line-height: 1.4;
    color: var(--kn-muted);
  }
  .list :global(.kn-bt) {
    flex: none;
    margin-right: -1px;
  }
  .state {
    display: inline-flex;
    gap: 9px;
    align-items: center;
    font-size: 15px;
    font-weight: 550;
    white-space: nowrap;
  }
  .help {
    font-size: 15px;
    line-height: 1.45;
    color: var(--kn-muted);
  }
  .cards {
    display: grid;
    gap: 10px;
  }
  .card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 76px;
    padding: 14px 18px;
    border-radius: 12px;
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    cursor: pointer;
  }
  .card input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
  }
  .card > i {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--kn-faint);
  }
  .card b {
    display: block;
    font-size: 17px;
    font-weight: 600;
  }
  .card small {
    display: block;
    margin-top: 2px;
    font-size: 15px;
    line-height: 1.4;
    color: var(--kn-muted);
  }
  .card:has(:checked) {
    background: var(--kn-surface);
    box-shadow: inset 0 0 0 2px var(--kn-accent);
  }
  .card:has(:checked) > i {
    box-shadow: inset 0 0 0 6px var(--kn-accent);
  }
  .card:has(:focus-visible) {
    outline: 2px solid var(--kn-accent);
    outline-offset: 3px;
  }
  .tasks {
    border-top: 1px solid var(--kn-line);
  }
  .tasks li {
    display: flex;
    align-items: center;
    gap: 13px;
    min-height: 50px;
    border-bottom: 1px solid var(--kn-line);
  }
  .tasks b {
    flex: 1;
    font-weight: 600;
  }
  .tasks span {
    font-size: 15px;
    color: var(--kn-muted);
  }
  .ko span {
    font-weight: 600;
    color: var(--kn-warn);
  }
  .detail {
    border-block: 1px solid var(--kn-line);
  }
  .detail > button {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    min-height: 54px;
  }
  .detail b {
    flex: 1;
    font-weight: 600;
  }
  .detail > button > :global(.kn-pic) {
    color: var(--kn-muted);
    transition: rotate 0.2s;
  }
  [aria-expanded='true'] > :global(.kn-pic) {
    rotate: 180deg;
  }
  .detail .i-code {
    margin-bottom: 18px;
  }
  .points li {
    position: relative;
    padding: 7px 0 7px 22px;
    line-height: 1.45;
  }
  .points li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 16px;
    width: 9px;
    height: 1.5px;
    background: var(--kn-faint);
  }
  .keep {
    display: flex;
    align-items: center;
    gap: 30px;
    padding: 14px 0;
    border-block: 1px solid var(--kn-line);
  }
  .keep > div {
    flex: 1;
  }
  .keep b {
    font-weight: 600;
  }
  .keep small {
    display: block;
    max-width: 40em;
    margin-top: 2px;
    font-size: 15px;
    line-height: 1.4;
    color: var(--kn-muted);
  }
  @media (forced-colors: active) {
    .card {
      border: 1px solid CanvasText;
    }
    .card:has(:checked) {
      border: 3px solid Highlight;
    }
    .card > i {
      border: 1.5px solid CanvasText;
    }
    .card:has(:checked) > i {
      background: Highlight;
      forced-color-adjust: none;
    }
  }
</style>
