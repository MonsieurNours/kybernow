<script lang="ts">
  import { Button, Dot, Expand, Icon } from '$cristal'
  import { tx } from './texts'
  import Options from './Options.svelte'
  import Problems from './Problems.svelte'
  import { app, begin, checks } from './state.svelte'

  const issue = $derived(app.checked && app.problems.length > 0)
</script>

<h1 tabindex="-1">{tx('installer', 'welcome.title')}</h1>
<p class="i-lead">{tx('installer', 'welcome.text')}</p>
{#if app.showOptions}
  <Options />
{:else}
  <div class="checks">
    <button type="button" aria-expanded={app.detail} aria-controls="checks" disabled={!app.checked} onclick={() => (app.detail = !app.detail)}>
      <Dot state={!app.checked ? 'waiting' : issue ? 'alert' : 'on'} /><b aria-live="polite">{tx('installer', !app.checked ? 'checks.running' : issue ? 'checks.issue' : 'checks.ready')}</b>
      {#if app.checked}<span>{tx('installer', app.detail ? 'checks.hide' : 'checks.show')}</span><Icon name="bas" />{/if}
    </button>
    <Expand open={app.detail} id="checks">
      <dl>
        {#each Object.entries(checks()) as [id, name] (id)}
          <div><dt>{tx('installer', `checks.items.${name}.label`)}</dt><dd>{app.checks[id]?.value ?? ''}</dd></div>
        {/each}
      </dl>
      {#if issue}<Problems />{/if}
    </Expand>
  </div>
{/if}
<div class="i-act">
  <Button kind="primary" size="large" aria-disabled={app.eager || undefined} onclick={begin}>{tx('installer', 'welcome.button')}</Button>
  <Button kind="bare" icon="reglages" aria-expanded={app.showOptions} onclick={() => (app.showOptions = !app.showOptions)}>{tx('installer', app.showOptions ? 'options.hide' : 'welcome.options')}</Button>
</div>
{#if !app.showOptions && !app.detail}<p class="i-note kn-second">{tx('installer', 'welcome.note')}</p>{/if}

<style>
  .checks {
    margin-top: 26px;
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
</style>
