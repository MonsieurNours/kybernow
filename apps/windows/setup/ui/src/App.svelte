<!-- L'installateur de KyberNow Link : une fenêtre de 960 sur 660, le bloc à gauche, la page à droite (linkinstall.js). -->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Dot, Logo, theme } from '$cristal'
  import { Block } from '$cristal/block'
  import type { BlockView } from '../../../../../brand/v3/produits/web/plongee.js'
  import Account from './Account.svelte'
  import Page from './Page.svelte'
  import { app, start } from './state.svelte'
  import { s, t } from './texts'
  import TitleBar from './TitleBar.svelte'
  import Welcome from './Welcome.svelte'

  let { frozen = false }: { frozen?: boolean } = $props()
  if (!untrack(() => frozen)) start()

  const STEPS: Record<string, number> = { welcome: 0, account: 1, last: 2 }
  const NAMES = ['welcome', 'yourAccount', 'yourComputers']
  const step = $derived(STEPS[app.screen] ?? -1)

  // Le bloc s'allume avec la copie, puis avec le compte ; tout est en place, il est entier.
  const PLACE = { x: 214, y: 326, side: 262 }
  const dark = $derived(['welcome', 'space', 'removed'].includes(app.screen))
  const part = $derived(app.screen === 'account' ? app.percent * 0.0075 + (app.account.phase === 'done' ? 0.15 : 0) : dark ? 0 : app.screen === 'last' ? Math.max(0.82, app.percent / 100) : 1)
  /** Mise à jour, réparation : la lumière suit la coupe à mesure que les fichiers se posent. */
  const beam = $derived(app.screen === 'progress' ? app.percent / 100 : 0)
  let view: BlockView | null = $state.raw(null)
  let scene: HTMLElement | null = $state(null)
  $effect(() => view?.block.setPart(part, frozen ? 0 : app.screen === 'account' ? 140 : 460))
  $effect(() => view?.block.beam(beam, frozen ? 0 : beam ? 120 : 500))

  const face = $derived(app.screen + (app.screen === 'account' ? app.account.phase : ''))
  let first = true
  $effect(() => {
    void face
    if (first || frozen) {
      first = false
      return
    }
    // Un nouvel écran : son titre reçoit le focus, le lecteur d'écran le lit.
    void tick().then(() => document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true }))
  })
</script>

<div class="kn window" data-tint="spectre">
  <TitleBar />
  <main bind:this={scene}>
    <div class="scene">
      <Block place={PLACE} at="home" tint="spectre" dark={theme.now === 'dark'} life={dark ? 0 : 1} picture={null} follow={scene} onready={(v) => { v.block.setFixed(true); v.block.setPart(dark ? 0 : part, 0); view = v }} />
    </div>
    <div class="logo"><Logo product="link" /></div>
    {#if step >= 0}
      <ol class="steps" aria-label={t('steps', { n: step + 1, m: 3 })}>
        {#each NAMES as name, i (name)}
          <li class:past={i < step} class:now={i === step} aria-current={i === step ? 'step' : undefined}><Dot state={i < step ? 'on' : i === step ? 'waiting' : 'off'} /><span>{s(`installSteps.${name}`)}</span></li>
        {/each}
      </ol>
    {/if}
    <div class="under" class:shown={app.screen === 'account' && app.account.phase !== 'page'} aria-live="polite">
      {#if app.finished}<b><Dot />{s('installProgress.kybernowLinkIsInstalled')}</b>
      {:else}<b>{s(`installProgress.${{ files: 'copyingFiles', webview: 'copyingFiles', close: 'copyingFiles', shortcuts: 'startMenuAndPairingLinks', register: 'addingItToYourInstalled' }[app.task] ?? 'copyingFiles'}`)}</b><span>{s('installProgress.aFewSecondsLeft')}</span>{/if}
    </div>
    {#key face}
      <div class="body kn-rise" class:wide={app.screen === 'account' && app.account.phase === 'page'}>
        {#if app.screen === 'welcome'}<Welcome />{:else if app.screen === 'account'}<Account />{:else}<Page />{/if}
      </div>
    {/key}
  </main>
</div>

<style>
  .window {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  main,
  .scene {
    position: absolute;
    inset: 0;
  }
  .logo {
    position: absolute;
    z-index: 2;
    left: 46px;
    top: 62px;
  }
  .logo > :global(.logo) {
    font-size: 23px;
  }
  .steps {
    position: absolute;
    z-index: 2;
    left: 446px;
    right: 30px;
    top: 66px;
    display: flex;
    gap: 26px;
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .now {
    color: var(--kn-text);
    font-weight: 600;
  }
  .past {
    color: var(--kn-text-second);
  }
  .under {
    position: absolute;
    z-index: 3;
    left: 44px;
    top: 504px;
    width: 340px;
    text-align: center;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity 0.3s,
      visibility 0.3s;
  }
  .shown {
    opacity: 1;
    visibility: visible;
  }
  .under b {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-weight: 600;
  }
  .under span {
    display: block;
    margin-top: 2px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .body {
    position: absolute;
    z-index: 2;
    left: 436px;
    right: 34px;
    top: 128px;
    bottom: 0;
    padding: 10px 10px 22px;
    overflow: hidden auto;
  }
  .wide {
    overflow: hidden;
  }
  .body :global(h1) {
    margin-left: -0.03em;
    font-size: 34px;
    letter-spacing: -0.028em;
    outline: none;
  }
</style>
