<!-- Un ordinateur veut se servir de cet écran (docs/ecran-en-plus.md). Sans réponse, la demande expire d'elle-même. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Icon, Surface } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import type { NearAnswer, NearAsk } from '../lib/api'
  import NearDrawing from './NearDrawing.svelte'
  import { Settled } from './settled'

  let { ask, gone, onanswer, onexpire, onclose }: {
    ask: NearAsk
    /** L'ordinateur l'a retirée, ou elle a expiré. */
    gone: boolean
    onanswer: (answer: NearAnswer) => void
    /** Personne n'a répondu à temps. */
    onexpire: () => void
    onclose: () => void
  } = $props()
  const q = (k: string, v = {}) => tx('link', `titles.request.${k}`, v)
  const a = untrack(() => ask)
  /** Elle arrive sans prévenir : un appui déjà parti ne l'accepte pas. */
  const settled = new Settled()
  let open = $state(true)
  let now = $state(Date.now())
  const left = $derived(Math.max(0, Math.ceil((a.until - now) / 1000)))
  onMount(() => {
    const clock = setInterval(() => (now = Date.now()), 250)
    return () => clearInterval(clock)
  })
  $effect(() => {
    if (gone)
      untrack(() => {
        if (open && Date.now() > a.until - 1500) onexpire()
        leave()
      })
  })
  function leave() {
    if (!open) return
    open = false
    setTimeout(onclose, 380)
  }
  const answer = (x: NearAnswer) =>
    settled.pick(() => {
      if (!open) return
      onanswer(x)
      leave()
    })
  /** Entrée, sans rien choisir : une fois, jamais pour toujours. */
  function enter(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.repeat || e.defaultPrevented || (e.target instanceof Element && e.target.closest('button, a, input, textarea'))) return
    e.preventDefault()
    answer('once')()
  }
</script>

<svelte:window onkeydown={enter} />

<Surface {open} onclose={answer('no')} role="alertdialog" place="dialog" class="near-ask" labelledby="near-ask-t" describedby="near-ask-d" focus=".guard">
  <div class="guard" tabindex="-1"></div>
  {#if a.screen}<NearDrawing place={a.place} tight />{:else}<div class="pass" aria-hidden="true"><BlockThumb /><i></i><Icon name="ecran" /></div>{/if}
  <h2 id="near-ask-t">{a.title}</h2>
  <p id="near-ask-d">{a.text}</p>
  <p class="from">{a.origin}</p>
  {#each a.stops ?? [] as stop (stop)}<p class="stops">{stop}</p>{/each}
  <div class="acts">
    <Button kind="primary" size="large" onclick={answer('once')}>{q('une')}</Button>
    <Button size="large" onclick={answer('always')}>{q('toujours')}</Button>
    <span class="no"><Button kind="bare" size="large" onclick={answer('no')}>{q('non')}</Button></span>
  </div>
  <p class="foot">{q('toujoursT', { n: a.name })}<br /><span class="left">{q('delai', { s: left })}</span><button type="button" onclick={answer('never')}>{a.never}</button></p>
</Surface>

<style>
  .guard {
    position: absolute;
    outline: none;
  }
  .pass {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 76px;
    margin-bottom: 16px;
  }
  .pass :global(.thumb) {
    font-size: 72px;
  }
  .pass :global(.kn-pic) {
    width: 62px;
    height: 62px;
    stroke-width: 1.1;
  }
  .pass i {
    width: 70px;
    height: 2px;
    background: var(--kn-beam);
    box-shadow: 0 0 8px var(--kn-sheath);
  }
  h2 {
    font-size: 26px;
  }
  p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  p.from {
    margin-top: 4px;
    color: var(--kn-muted);
  }
  p.stops {
    color: var(--kn-warn);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 26px;
  }
  .acts :global(.kn-bt) {
    padding-inline: 20px;
    font-size: 16px;
  }
  .no {
    margin-left: auto;
  }
  p.foot {
    position: relative;
    margin-top: 18px;
    padding-top: 14px;
    border-top: 1px solid var(--kn-line);
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .foot button {
    position: absolute;
    right: 0;
    bottom: -6px;
    min-height: 32px;
    padding: 0 2px;
    border: 0;
    border-radius: 4px;
    background: none;
    font: inherit;
    color: var(--kn-text-second);
    text-decoration: underline;
    text-underline-offset: 3px;
    text-decoration-color: var(--kn-muted);
    cursor: pointer;
  }
  .foot button:hover {
    color: var(--kn-text);
  }
</style>
