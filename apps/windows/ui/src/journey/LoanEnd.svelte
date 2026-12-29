<!-- La fin d'un emprunt, plein cadre : repris, rendu, ou coupé, avec un quart d'heure pour revenir. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Logo, TimeLeft } from '$cristal'
  import { tx } from '$cristal/texts'
  import { cascade } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { invoke, type LendEnd } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'

  let { end, at, onclose, oncomeback }: { end: LendEnd; at: number; onclose: () => void; oncomeback: () => void } = $props()
  const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
  const KEPT = 900
  let me = $state('')
  let now = $state(Date.now())
  const left = $derived(Math.max(0, KEPT - Math.floor((now - at) / 1000)))
  /** Le prêt a fini pendant ce temps : la Station l'a dit. */
  let over = $state(false)
  const back = $derived(end.come_back && left > 0 && !over)
  let root: HTMLElement
  onMount(() => {
    cascade(root.children)
    root.querySelector<HTMLElement>('button')?.focus({ preventScroll: true })
    // Le prénom donné pour rejoindre, s'il y en a un.
    void invoke<{ name: string }>('share_defaults').then((d) => (me = d.name), () => {})
    const timer = setInterval(() => (now = Date.now()), 1000)
    // Une réponse manquée ne finit rien.
    const asking = end.come_back ? setInterval(() => back && invoke<boolean | null>('lend_still').then((yes) => (over = yes === false), () => {}), 20000) : 0
    return () => (clearInterval(timer), clearInterval(asking))
  })
  const clock = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`)
  function key(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    e.preventDefault()
    onclose()
  }
</script>

<svelte:window onkeydown={key} />

<main class="end" data-theme="dark" bind:this={root}>
  <div class="logo"><Logo product="share" /></div>
  <h1>{over ? t('lend.over') : end.come_back ? L('theConnectionDropped') : end.left ? L('youGaveTheComputerBack') : (end.text ?? L('tookBackTheComputer', { h: end.host }))}</h1>
  {#if back}<p>{L('theComputerWillWaitFor', { t: clock })}</p><TimeLeft left={left / KEPT} />
  {:else if !end.come_back && me}<p>{L('yourGamesAreClosedSee', { a: me })}</p>{/if}
  <div class="acts">
    {#if back}<Button kind="primary" size="large" onclick={oncomeback}>{L('comeBack')}</Button>{/if}
    <Button size="large" onclick={onclose}>{L('close')}</Button>
  </div>
</main>

<style>
  .end {
    position: absolute;
    inset: 0;
    z-index: 6;
    display: grid;
    justify-items: center;
    align-content: center;
    padding: 0 60px;
    text-align: center;
    background: #05070a;
    color: var(--kn-text);
  }
  .logo {
    margin-bottom: 34px;
    --logo: 22px;
  }
  h1 {
    font-size: 58px;
    letter-spacing: -0.03em;
  }
  p {
    max-width: 30em;
    margin-top: 16px;
    font-size: 20px;
    color: var(--kn-text-second);
  }
  .acts :global(.kn-bt:not(.primary)) {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--kn-text) 42%, transparent);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 26px;
  }
</style>
