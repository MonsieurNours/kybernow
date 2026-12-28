<script lang="ts">
  import { tick } from 'svelte'
  import { Button, Dot, Field, Icon } from '$cristal'
  import { tx } from '$cristal/texts'
  import { send } from './bridge'
  import Relay from './Relay.svelte'
  import { app, connect, setPassword, strength, useLocal } from './state.svelte'

  let shown = $state(false)
  let relay = $state(false)
  let from: HTMLButtonElement | null = $state(null)
  const force = $derived(strength(app.password))
  const T = (key: string, vars = {}) => tx('installer', `access.${key}`, vars)

  async function local() {
    useLocal()
    await tick()
    document.querySelector<HTMLInputElement>('.password input')?.focus()
  }
  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (force) setPassword()
  }
</script>

<h1 tabindex="-1">{T('title')}</h1>
<p class="i-lead">{T('text')}</p>
<div class="access">
  <section class:row={app.access === 'local' && !app.account}>
    {#if app.access === 'local' && !app.account}
      <button type="button" class="other" onclick={() => (app.access = '')}><span><b>{T('account.title')}</b><small class="kn-second">{T('account.text')}</small></span><Icon name="suite" /></button>
    {:else}
      <h2>{T('account.title')} <em>{T('account.badge')}</em></h2>
      <p>{T('account.text')}</p>
      {#if app.account === 'ok'}
        <p class="i-wait"><Dot /> <b>{T('account.done', { personne: app.person })}</b></p>
      {:else if app.account}
        <p class="i-wait" aria-live="polite"><Dot state="waiting" /> {T(app.account === 'soon' ? 'account.soon' : 'account.waiting')}</p>
      {:else}
        {#if app.accountError}
          <div class="error" role="alert"><b class="kn-error">{tx('installer', `errors.${app.accountError}.title`)}</b><small>{tx('installer', `errors.${app.accountError}.text`)}</small></div>
        {/if}
        <div class="i-act">
          <Button kind="primary" onclick={connect}>{T('account.button')}</Button>
          <Button kind="bare" onclick={connect}>{T('account.create')}</Button>
        </div>
      {/if}
      <small class="kn-second">{T('account.help', { relais: app.relay.split('#')[0] })}</small>
    {/if}
  </section>
  {#if app.accountOnly}
    <section class="row"><button type="button" class="other" onclick={() => (app.screen = 'done')}><b>{tx('installer', 'device.later')}</b><Icon name="suite" /></button></section>
  {:else}
    <section class:row={app.access !== 'local'}>
      {#if app.access === 'local'}
        <h2>{T('local.title')}</h2>
        <form class="password" onsubmit={submit}>
          <Field label={T('local.field')} type={shown ? 'text' : 'password'} bind:value={app.password} aria-describedby="strength" error={app.passwordError || null} />
          <Button kind="bare" size="small" onclick={() => (shown = !shown)}>{T(shown ? 'local.hide' : 'local.show')}</Button>
          <p id="strength"><span class="strength" data-n={force} aria-hidden="true"><i></i><i></i><i></i></span><b>{app.password ? T(`local.strength.${['short', 'fair', 'good', 'strong'][force]}`) : T('local.rule')}</b></p>
          <Button kind="primary" type="submit" disabled={!force}>{T('local.button')}</Button>
        </form>
      {:else}
        <button type="button" class="other" onclick={local}><span><b>{T('local.title')}</b><small class="kn-second">{T('local.text')}</small></span><Icon name="suite" /></button>
      {/if}
    </section>
  {/if}
</div>
{#if app.account !== 'ok'}
  <div class="relay"><Button kind="bare" size="small" bind:el={from} onclick={() => (relay = true)}>{T('account.relay')}</Button></div>
{/if}
<Relay open={relay} onclose={() => (relay = false)} from={() => from} />

<style>
  .access {
    margin-top: 22px;
    border-top: 1px solid var(--kn-line);
  }
  section {
    padding: 20px 0;
  }
  section + section {
    border-top: 1px solid var(--kn-line);
  }
  .row {
    padding: 0;
  }
  h2 {
    font-size: 20px;
  }
  em {
    margin-left: 6px;
    font: 550 13.5px/1 var(--kn-font-text);
    font-stretch: 100%;
    letter-spacing: 0;
    color: var(--kn-accent);
  }
  h2 + p {
    margin-top: 7px;
    color: var(--kn-text-second);
  }
  section .i-act {
    margin: 16px 0 12px;
  }
  small {
    display: block;
    font-size: 14.5px;
  }
  .error {
    margin-top: 14px;
  }
  .other {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    width: 100%;
    min-height: 78px;
    font-size: 17px;
  }
  .other b {
    font-weight: 600;
  }
  .other small {
    margin-top: 2px;
  }
  .other > :global(.kn-pic) {
    color: var(--kn-muted);
    transition: transform 0.2s;
  }
  .other:hover > :global(.kn-pic) {
    transform: translateX(4px);
  }
  .password {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 10px 8px;
    align-items: end;
    margin-top: 12px;
  }
  .password > :global(.kn-error),
  .password p {
    grid-column: 1/-1;
  }
  .password p {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 15px;
  }
  .password p b {
    font-weight: 500;
  }
  .password > :global(.primary) {
    justify-self: start;
  }
  .strength {
    display: flex;
    gap: 4px;
  }
  .strength i {
    width: 26px;
    height: 5px;
    border-radius: 2px;
    background: var(--kn-line-strong);
  }
  .strength[data-n='1'] i:nth-child(-n + 1),
  .strength[data-n='2'] i:nth-child(-n + 2),
  .strength[data-n='3'] i {
    background: var(--kn-ok);
  }
  .relay {
    position: absolute;
    right: 0;
    bottom: 14px;
  }
</style>
