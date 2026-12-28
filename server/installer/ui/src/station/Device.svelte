<script lang="ts">
  import qrcode from 'qrcode-generator'
  import { Button, CodeTiles, Dot, Toggle } from '$cristal'
  import { lang, tx } from '$cristal/texts'
  import { answer, app, DOWNLOAD, finish } from './state.svelte'

  const T = (key: string, vars = {}) => tx('installer', `device.${key}`, vars)
  const qr = $derived.by(() => {
    const q = qrcode(0, 'M')
    q.addData(DOWNLOAD[lang()])
    q.make()
    const n = q.getModuleCount()
    let d = ''
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (q.isDark(y, x)) d += `M${x} ${y}h1v1h-1z`
    return { n, d }
  })
</script>

{#if app.device}
  <h1 tabindex="-1">{T('accepted', { appareil: app.device })}</h1>
{:else if app.request}
  <h1 tabindex="-1">{T('found', { appareil: app.request.name })}</h1>
  <p class="i-lead">{T('compare', { appareil: app.compare || app.request.name })}</p>
  <div class="code"><small>{T('codeLabel')}</small><CodeTiles code={app.request.code} /></div>
  <div class="trust">
    <div><b id="trust">{T('trust')}</b><small class="kn-second" id="trust-help">{T('trustHelp')}</small></div>
    <Toggle labelledby="trust" describedby="trust-help" on={app.trust} onchange={(on) => (app.trust = on)} />
  </div>
  {#if app.deviceError}<p class="kn-error" role="alert">{app.deviceError}</p>{/if}
  <div class="i-act">
    <Button kind="primary" size="large" disabled={app.answering} onclick={() => answer(true)}>{T('accept')}</Button>
    <Button size="large" disabled={app.answering} onclick={() => answer(false)}>{T('refuse')}</Button>
  </div>
{:else}
  <h1 tabindex="-1">{T('title')}</h1>
  <div class="qr">
    <svg viewBox="-2 -2 {qr.n + 4} {qr.n + 4}" role="img" aria-label={T('qrLabel')} shape-rendering="crispEdges"><path fill="#fff" d="M-2-2h{qr.n + 4}v{qr.n + 4}h-{qr.n + 4}z" /><path fill="#05070A" d={qr.d} /></svg>
    <div><p>{T('text')}</p><p class="kn-second">{T('other')}</p></div>
  </div>
  <p class="i-wait" aria-live="polite"><Dot state="waiting" /> <span><b>{T('waiting')}</b><small class="kn-second">{T('network')}</small></span></p>
  <div class="i-act"><Button kind="bare" onclick={finish}>{T('later')}</Button></div>
{/if}

<style>
  .qr {
    display: grid;
    grid-template-columns: 176px 1fr;
    gap: 26px;
    align-items: center;
    margin-top: 26px;
  }
  svg {
    width: 176px;
    height: 176px;
    border-radius: 14px;
    box-shadow: 0 0 0 1px var(--kn-line);
  }
  .qr .kn-second {
    margin-top: 10px;
    font-size: 15px;
  }
  .qr + .i-wait {
    margin-top: 28px !important;
  }
  .code {
    margin-top: 26px;
  }
  .code small {
    display: block;
    margin-bottom: 10px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .code > :global(.code) {
    font-size: 34px;
  }
  .trust {
    display: flex;
    align-items: center;
    gap: 18px;
    margin-top: 26px;
    padding: 14px 0;
    border-block: 1px solid var(--kn-line);
  }
  .trust div {
    flex: 1;
  }
  .trust small {
    display: block;
    font-size: 14.5px;
    line-height: 1.35;
  }
  .kn-error {
    margin-top: 14px;
  }
  @media (forced-colors: active) {
    svg {
      forced-color-adjust: none;
    }
  }
</style>
