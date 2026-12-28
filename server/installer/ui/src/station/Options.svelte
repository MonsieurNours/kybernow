<script lang="ts">
  import { Button, Field, Surface, Toggle } from '$cristal'
  import { tx } from '$cristal/texts'
  import { host, send } from './bridge'
  import { app, replies } from './state.svelte'

  type Key = 'virtualDisplay' | 'gamepads' | 'virtualAudio' | 'startWithWindows' | 'maxPerformance' | 'keepReachable'
  const ROWS: Record<string, Key> = host.mac
    ? { display: 'virtualDisplay', sound: 'virtualAudio', startup: 'startWithWindows', reachable: 'keepReachable' }
    : { display: 'virtualDisplay', controllers: 'gamepads', sound: 'virtualAudio', startup: 'startWithWindows', performance: 'maxPerformance' }
  const at = host.mac ? 'options.mac' : 'options.items'
  let editing = $state(false)
  let from: HTMLButtonElement | null = $state(null)
  let stream = $state('')
  let admin = $state('')
  let errors = $state<{ stream: string | null; admin: string | null }>({ stream: null, admin: null })

  function edit() {
    stream = String(app.ports.stream)
    admin = String(app.ports.console)
    errors = { stream: null, admin: null }
    editing = true
  }
  const port = (text: string) => (/^\d{1,5}$/.test(text.trim()) && +text <= 65535 ? +text : 0)
  function save(e: SubmitEvent) {
    e.preventDefault()
    const wanted = { stream: port(stream), console: port(admin) }
    replies.ports = (r) => {
      errors = { stream: r.streamError, admin: r.consoleError }
      if (r.streamError || r.consoleError) return
      app.ports = wanted
      editing = false
    }
    send({ cmd: 'validatePorts', ...wanted })
  }
</script>

<div class="options">
  <p class="kn-second">{tx('installer', 'options.text')}</p>
  <ul>
    {#each Object.entries(ROWS) as [id, key] (id)}
      {@const off = key === 'virtualAudio' && !app.steam}
      <li>
        <div><b id="o-{id}">{tx('installer', `${at}.${id}.label`)}</b><small id="h-{id}">{tx('installer', off ? 'problems.sound.title' : `${at}.${id}.help`)}</small></div>
        <Toggle labelledby="o-{id}" describedby="h-{id}" on={app.options[key]} disabled={off} onchange={(on) => (app.options[key] = on)} />
      </li>
    {/each}
    <li>
      <div><b>{tx('installer', 'options.items.ports.label')}</b><small>{tx('installer', 'options.items.ports.help')}</small></div>
      <Button size="small" bind:el={from} disabled={!app.checked || app.asIs} onclick={edit}>{tx('installer', 'options.items.ports.action')}</Button>
    </li>
  </ul>
  {#if host.mac}<p class="kn-second password">{tx('installer', 'options.password')}</p>{/if}
</div>

<Surface open={editing} onclose={() => (editing = false)} from={() => from} place="dialog" labelledby="ports-title">
  <form class="i-dialog" onsubmit={save}>
    <h2 id="ports-title">{tx('installer', 'options.ports.title')}</h2>
    <p class="kn-second">{tx('installer', 'options.ports.text')}</p>
    <Field label={tx('installer', 'options.ports.session')} inputmode="numeric" maxlength={5} bind:value={stream} error={errors.stream} />
    <Field label={tx('installer', 'options.ports.admin')} inputmode="numeric" maxlength={5} bind:value={admin} error={errors.admin} />
    <div class="i-act">
      <Button kind="primary" type="submit">{tx('installer', 'options.ports.button')}</Button>
      <Button onclick={() => (editing = false)}>{tx('installer', 'options.ports.cancel')}</Button>
    </div>
  </form>
</Surface>

<style>
  .options {
    margin-top: 18px;
  }
  ul {
    max-height: 258px;
    margin-top: 8px;
    overflow: auto;
    border-block: 1px solid var(--kn-line);
  }
  .password {
    margin-top: 10px;
    font-size: 14.5px;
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
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 14.5px;
    line-height: 1.3;
    color: var(--kn-muted);
  }
</style>
