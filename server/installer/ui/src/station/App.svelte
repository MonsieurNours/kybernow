<!-- L'installateur de la Station (Windows et Mac), fenêtre de 1040 sur 700. Cotes et ordre : docs/refonte-0.90/cristal. -->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { BlockThumb } from '$cristal/thumb'
  import { Dot, Logo, theme } from '$cristal'
  import { Block } from '$cristal/block'
  import { tx } from '$cristal/texts'
  import type { BlockView } from '../../../../../brand/v3/produits/web/plongee.js'
  import { isCalm } from '../../../../../brand/v3/produits/web/mouvement.js'
  import Access from './Access.svelte'
  import Aside from './Aside.svelte'
  import Device from './Device.svelte'
  import Done from './Done.svelte'
  import TitleBar from './TitleBar.svelte'
  import Welcome from './Welcome.svelte'
  import { host, mode } from './bridge'
  import { allGranted, app, phase, phases, start } from './state.svelte'

  let { frozen = false }: { frozen?: boolean } = $props()
  if (!untrack(() => frozen)) start()

  const STEPS = { welcome: 0, access: 1, device: 2, done: 3 } as Record<string, number>
  const step = $derived(STEPS[app.screen] ?? -1)
  const main = $derived(step >= 0)

  // Le bloc s'allume avec la copie : une part pour les fichiers, une pour l'accès, une pour l'appareil.
  const HOME = { x: 246, y: 326, side: 318 }
  /** La copie seule (réglages gardés) : à la place du bloc des écrans hors parcours. */
  const SIDE = { x: 209, y: 341, side: 290 }
  const alone = $derived(app.screen === 'progress')
  /** Sans fond d'écran (un aplat de couleur), le bloc reste fermé, allumé. */
  let picture = $state('')
  $effect(() => {
    if (app.screen !== 'done' || !app.device || picture) return
    const image = new Image()
    image.onload = () => (picture = image.src)
    image.src = app.picture
  })
  const opened = $derived(app.screen === 'done' && !!app.device && !!picture)
  const part = $derived(
    app.screen === 'done' ? 1 : Math.min(1, app.percent * 0.0064 + (app.access === 'done' || app.account === 'ok' ? 0.17 : 0) + (app.request ? 0.08 : 0)),
  )
  let view: BlockView | null = $state.raw(null)
  let scene: HTMLElement | null = $state(null)
  $effect(() => view?.block.setPart(part, frozen ? 0 : 420))
  $effect(() => {
    if (!view) return
    if (opened) untrack(() => open(view!))
    else view.block.pose(0, 0)
  })
  /** Le bloc s'entrouvre sur le fond d'écran de cet ordinateur : 440 ms de trait, 720 ms d'ouverture. */
  function open(v: BlockView) {
    const calm = isCalm()
    const t0 = performance.now()
    const run = (now: number) => {
      const t = now - t0
      const beam = Math.min(1, t / 440)
      const p = Math.min(1, Math.max(0, (t - 440) / 720))
      if (!opened || view !== v) return
      const eased = 1 - (1 - p) ** 3
      v.block.pose(beam, 0.27 * eased)
      v.block.setPlace({ ...HOME, side: HOME.side * (1 - 0.14 * eased) })
      if (p < 1) requestAnimationFrame(run)
    }
    if (calm || frozen) {
      v.block.pose(1, 0.27)
      v.block.setPlace({ ...HOME, side: HOME.side * 0.86 })
    } else requestAnimationFrame(run)
  }

  const now = $derived(phases().find((p) => phase(p.tasks) === 'now') ?? phases().find((p) => phase(p.tasks) === 'todo') ?? phases()[5])
  const showProgress = $derived(app.started && mode !== 'first' && ((step > 0 && step < 3 && !app.finished) || step === 1))

  // Un nouvel écran : son titre reçoit le focus, le lecteur d'écran le lit.
  const face = $derived(app.screen + (app.screen === 'device' ? (app.device ? ' ok' : app.request ? ' ask' : '') : ''))
  let first = true
  $effect(() => {
    void face
    if (first || frozen) {
      first = false
      return
    }
    void tick().then(() => document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true }))
  })
</script>

<div class="kn window" class:framed={host.linux} data-tint="spectre">
  {#if !host.linux}<TitleBar />{/if}
  <main class="stage" bind:this={scene}>
    <div class="scene" class:gone={!main && !alone}>
      <Block place={alone ? SIDE : HOME} at={alone ? 'alone' : 'home'} tint="spectre" dark={theme.now === 'dark'} life={app.started ? 1 : 0} picture={opened ? picture : null} follow={scene} onready={(v) => { v.block.setFixed(true); v.block.setVeil(0); v.block.setPart(0, 0); view = v }} />
    </div>
    {#if main}
      <div class="under" class:shown={showProgress} aria-live="polite">
        {#if app.started}
          {#if app.finished}<b><Dot />{tx('installer', 'progress.done')}</b>
          {:else}<b>{tx('installer', now.id.startsWith('mac.') ? `progress.${now.id}` : `progress.tasks.${now.id}`)}</b><span>{tx('installer', app.percent < 55 ? 'progress.minute' : 'progress.seconds')}</span>{/if}
        {/if}
      </div>
      <div class="logo"><Logo product="station" /></div>
      <ol class="steps" aria-label={tx('installer', 'stepLabel', { n: step + 1, m: 4 })}>
        {#each [0, 1, 2, 3] as i (i)}
          <li class:past={i < step} class:now={i === step} aria-current={i === step ? 'step' : undefined}>
            <Dot state={i < step ? 'on' : i === step ? 'waiting' : 'off'} /><span>{tx('installer', `steps.${i}`)}</span>
          </li>
        {/each}
      </ol>
      {#key face}
        <div class="body kn-rise" class:last={step === 3}>
          {#if step === 0}<Welcome />{:else if step === 1}<Access />{:else if step === 2}<Device />{:else}<Done />{/if}
        </div>
      {/key}
    {:else}
      <div class="logo aside"><Logo product="station" /></div>
      {#if !alone}<div class="thumb"><BlockThumb off={!(app.screen === 'permissions' && allGranted())} /></div>{/if}
      {#key face}<Aside />{/key}
    {/if}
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
  .stage {
    position: absolute;
    inset: 0;
  }
  /* Le bureau dessine la barre de titre : la page se passe de la place de la sienne. */
  .framed .stage {
    top: -40px;
  }
  .scene {
    position: absolute;
    inset: 0;
  }
  .gone {
    visibility: hidden;
  }
  .logo {
    position: absolute;
    z-index: 2;
    left: 52px;
    top: 62px;
  }
  .logo > :global(.logo) {
    font-size: 27px;
  }
  .aside {
    left: 44px;
    top: 60px;
  }
  .aside > :global(.logo) {
    font-size: 25px;
  }
  .thumb {
    position: absolute;
    left: 64px;
    top: 196px;
    font-size: 290px;
    line-height: 1;
  }
  .thumb > :global(.thumb) {
    display: block;
  }
  .under {
    position: absolute;
    z-index: 2;
    left: 46px;
    top: 566px;
    width: 400px;
    text-align: center;
    opacity: 0;
    transition: opacity 0.3s;
  }
  .shown {
    opacity: 1;
  }
  .under b {
    display: inline-flex;
    gap: 10px;
    align-items: center;
    font-weight: 600;
  }
  .under span {
    display: block;
    margin-top: 2px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .steps {
    position: absolute;
    z-index: 2;
    left: 510px;
    right: 48px;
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
  .body {
    position: absolute;
    z-index: 2;
    left: 500px;
    right: 42px;
    top: 138px;
    bottom: 0;
    padding: 10px 10px 22px;
    overflow: hidden auto;
  }
  .body :global(h1) {
    margin-left: -0.03em;
    font-size: 40px;
    letter-spacing: -0.028em;
    outline: none;
  }
  .stage :global(h1:focus-visible) {
    outline: none;
  }
  .last :global(h1) {
    font-size: 46px;
  }
</style>
