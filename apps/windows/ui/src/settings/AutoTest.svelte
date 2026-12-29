<!--
  Le test du profil Auto (docs/profil-auto.md) : il part en s'ouvrant, montre ses cinq étapes et leurs mesures, puis
  propose des réglages. Rien ne change avant « Appliquer ». Le bloc s'éclaire d'une étape à l'autre.
-->
<script lang="ts">
  import { flushSync, onMount } from 'svelte'
  import { Button, Icon, Surface } from '$cristal'
  import { Block } from '$cristal/block'
  import { tx } from '$cristal/texts'
  import type { BlockView } from '../../../../../brand/v3/produits/web/plongee.js'
  import { swap } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { tintOf } from '../cristal/tints.svelte'
  import { invoke, listen, type AutoChoice, type AutoOutcome, type AutoProgress, type AutoResult, type AutoStep, type Computer, type Settings } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { page } from './page.svelte'

  let { computer, dark, here, from, onclose, onapplied }: {
    computer: Computer
    dark: boolean
    /** Ce PC, dans une phrase. */
    here: string
    from?: () => Element | null | undefined
    onclose: () => void
    onapplied: (settings: Settings) => void
  } = $props()
  const T = (k: string, v = {}) => tx('settings', `test.${k}`, { ...page.names, n: computer.name, lemoi: here, ...v })
  const STEPS = ['link', 'latency', 'bandwidth', 'decode', 'encoder'] as const

  let open = $state(true)
  let phase = $state<'running' | 'summary' | 'error'>('running')
  let steps = $state<AutoStep[]>([])
  let result = $state.raw<AutoResult | null>(null)
  let choices = $state.raw<AutoChoice[]>([])
  let error = $state('')
  let applying = $state(false)
  let turn = 0
  let pane: HTMLElement | undefined = $state()
  let block = $state.raw<BlockView | null>(null)
  const done = $derived(steps.filter((s) => s.state === 'done' || s.state === 'skipped').length)
  // Le trait de la coupe s'allume d'une part par étape ; au bout, le bloc s'entrouvre.
  $effect(() => {
    block?.block.beam(phase === 'summary' ? 1 : phase === 'error' ? 0 : Math.min(1, (done + 1) / STEPS.length), 620)
    block?.block.ajar(phase === 'summary' ? 0.4 : 0, 620)
  })

  /** Une autre page dans la même fenêtre : l'ancienne part, la neuve arrive. */
  function turnTo(next: typeof phase) {
    const change = () => flushSync(() => (phase = next))
    if (pane) swap(pane, change, { items: 'h2, dl > div, .rg-et li, .rg-bts, :scope > small' })
    else change()
    pane?.querySelector<HTMLElement>('.rg-bts button')?.focus({ preventScroll: true })
  }
  async function start() {
    const n = ++turn
    steps = []
    error = ''
    if (phase !== 'running') turnTo('running')
    const out = await invoke<AutoOutcome>('autotest_run', { id: computer.id }).catch((e): AutoOutcome => ({ result: null, choices: [], error: String(e), cancelled: false }))
    if (n !== turn) return
    if (out.cancelled) return leave()
    result = out.result
    choices = out.choices
    error = out.error ?? ''
    turnTo(out.result ? 'summary' : 'error')
  }
  onMount(() => {
    const off = listen<AutoProgress>('autotest-progress', (e) => {
      if (e.id === computer.id && phase === 'running') steps = e.progress.steps
    })
    void start()
    return () => {
      void off.then((f) => f())
      stop()
    }
  })
  function stop() {
    turn++
    if (phase === 'running') invoke('autotest_cancel', { id: computer.id }).catch(() => {})
  }
  function leave() {
    if (applying || !open) return
    stop()
    open = false
    setTimeout(onclose, 400)
  }
  async function apply() {
    if (!result || applying) return
    applying = true
    try {
      onapplied(await invoke<Settings>('autotest_apply', { id: computer.id, result }))
      applying = false
      leave()
    } catch (e) {
      applying = false
      error = String(e)
      turnTo('error')
    }
  }
</script>

<Surface {open} onclose={leave} hold={phase === 'running'} place="dialog" chamfer={28} labelledby="rg-test-t" class="rg-test" {from} items=".rg-tc>:not(ol), .rg-et li" focus=".rg-bts button">
  <!-- Échap arrête aussi un test en cours ; seul un clic à côté ne le fait pas. -->
  <div class="rg-tb"><Block place={{ x: 190, y: 250, side: 236 }} tint={tintOf(computer.id)} {dark} life={1} picture={computer.preview} fixed onready={(v) => (block = v)} /></div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rg-tc" bind:this={pane} onkeydown={(e) => e.key === 'Escape' && leave()}>
    {#if phase === 'running'}
      <h2 id="rg-test-t">{T('titre')}</h2>
      <p>{T('intro')}</p>
      <ol class="rg-et" aria-live="polite">
        {#each STEPS as id, i (id)}
          {@const s = steps.find((x) => x.step === id)}
          {@const state = s?.state ?? 'waiting'}
          <li class:fait={state === 'done' || state === 'skipped'} class:la={state === 'running'}>
            {#if state === 'done'}<Icon name="ok" />{:else if state === 'skipped'}<Icon name="non" />{:else}<i></i>{/if}
            <b>{T(`etapes.${i}`)}</b><span class:mono={state === 'done'}>{s?.text ?? T(state === 'running' ? 'encours' : 'attente')}</span>
          </li>
        {/each}
      </ol>
      <div class="rg-bts"><Button onclick={leave}>{T('annuler')}</Button></div>
    {:else if phase === 'summary'}
      <h2 id="rg-test-t">{T('propose')}</h2>
      <dl class="rg-prop">{#each choices as c (c.key)}<div><dt>{c.title}</dt><dd><b>{c.value}</b><span>{c.reason}</span></dd></div>{/each}</dl>
      <div class="rg-bts">
        <Button kind="primary" size="large" disabled={applying} onclick={apply}>{T('appliquer')}</Button>
        <Button size="large" disabled={applying} onclick={leave}>{T('annuler')}</Button>
        <Button size="small" kind="bare" disabled={applying} onclick={start}>{T('refaire')}</Button>
      </div>
    {:else}
      <h2 id="rg-test-t">{T('titre')}</h2>
      <p role="alert">{error}</p>
      <div class="rg-bts"><Button kind="primary" onclick={start}>{t('autotest.retry')}</Button><Button onclick={leave}>{T('annuler')}</Button></div>
    {/if}
  </div>
</Surface>
