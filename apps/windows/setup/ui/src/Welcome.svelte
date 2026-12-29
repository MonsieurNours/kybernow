<script lang="ts">
  import { Button, Dot, Expand, Icon, Toggle } from '$cristal'
  import { app, CHECKS, install } from './state.svelte'
  import { s, t } from './texts'

  const NAMES = { windows: 'windows', arch: 'processor', gpu: 'graphicsCard', display: 'screen', network: 'localNetwork', webview: 'displayEngineWebview2' }
  const issues = $derived(CHECKS.filter((id) => app.checks[id]?.status === 'warn'))
  /** Le chemin tient sur une ligne : le milieu se plie, le nom complet reste au survol. */
  const folder = $derived(app.dir.length > 44 ? app.dir.replace(/^(\w:\\[^\\]+\\[^\\]+)\\.+(\\[^\\]+\\[^\\]+)$/, '$1\\…$2') : app.dir)
</script>

<h1 tabindex="-1">{s('installWelcome.useYourComputerFromThis')}</h1>
{#if !app.options && !app.detail}<p class="lead">{s('installWelcome.installKybernowLinkHereYour')}</p>{/if}
{#if app.options}
  <div class="options">
    <p>{s('installOptions.theseChoicesSuitMostPcs')}</p>
    <ul>
      <li><div><b>{s('installOptions.folder')}</b><small class="mono" title={app.dir}>{folder}</small></div></li>
      <li><div><b id="o-login">{s('installOptions.openAtLogin')}</b><small id="h-login">{s('installOptions.kybernowLinkStartsWithWindows')}</small></div><Toggle labelledby="o-login" describedby="h-login" on={app.login} onchange={(on) => (app.login = on)} /></li>
      <li><div><b id="o-desk">{s('installOptions.desktopShortcut')}</b><small id="h-desk">{s('installOptions.kybernowLinkIsAlwaysIn')}</small></div><Toggle labelledby="o-desk" describedby="h-desk" on={app.desktop} onchange={(on) => (app.desktop = on)} /></li>
    </ul>
  </div>
{:else}
  <div class="checks">
    <button type="button" aria-expanded={app.detail} aria-controls="checks" disabled={!app.checked} onclick={() => (app.detail = !app.detail)}>
      <Dot state={!app.checked ? 'waiting' : issues.length ? 'alert' : 'on'} /><b aria-live="polite">{!app.checked ? s('installChecks.checkingThisPc') : issues.length ? t('check_issue') : s('installChecks.everythingIsReady')}</b>
      {#if app.checked}<span>{s(app.detail ? 'installChecks.hideDetails' : 'installChecks.showDetails')}</span><Icon name="bas" />{/if}
    </button>
    <Expand open={app.detail} id="checks">
      <dl>
        {#each CHECKS as id (id)}<div><dt>{s(`installChecks.${NAMES[id]}`)}</dt><dd>{app.checks[id]?.value ?? ''}</dd></div>{/each}
      </dl>
      {#each issues as id (id)}<p class="issue">{app.checks[id].note}</p>{/each}
    </Expand>
  </div>
{/if}
<div class="acts">
  <Button kind="primary" size="large" disabled={app.asked} onclick={install}>{s('installWelcome.install')}</Button>
  <Button kind="bare" icon="reglages" aria-expanded={app.options} onclick={() => ((app.options = !app.options), (app.detail = false))}>{s(app.options ? 'installWelcome.hideOptions' : 'installWelcome.options')}</Button>
</div>
{#if !app.options && !app.detail}<p class="note">{s('installWelcome.aboutAMinuteNoAdministrator')}</p>{/if}

<style>
  .checks {
    margin-top: 24px;
    border-block: 1px solid var(--kn-line);
  }
  .checks > button {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 54px;
  }
  .checks > button:disabled {
    cursor: default;
  }
  .checks > button b {
    font-weight: 600;
  }
  .checks > button span {
    margin-left: auto;
    font-size: 15px;
    color: var(--kn-muted);
  }
  [aria-expanded='true'] > :global(.kn-pic) {
    transform: rotate(180deg);
  }
  dl {
    padding-bottom: 12px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    padding: 5px 0;
    font-size: 15px;
  }
  dt {
    color: var(--kn-muted);
  }
  dd {
    text-align: right;
  }
  .issue {
    padding: 0 0 12px;
    font-size: 15px;
    color: var(--kn-warn);
  }
  .options {
    margin-top: 18px;
  }
  .options > p {
    color: var(--kn-muted);
  }
  ul {
    margin-top: 8px;
    border-block: 1px solid var(--kn-line);
  }
  li {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 62px;
    padding: 8px 0;
  }
  li + li {
    border-top: 1px solid var(--kn-line);
  }
  li div {
    flex: 1;
    min-width: 0;
  }
  li b {
    font-weight: 600;
  }
  li small {
    display: block;
    font-size: 14.5px;
    line-height: 1.3;
    color: var(--kn-muted);
  }
  .mono {
    margin-top: 3px;
    font: 400 12px/1.4 var(--kn-font-mono);
    letter-spacing: -0.04em;
  }
</style>
