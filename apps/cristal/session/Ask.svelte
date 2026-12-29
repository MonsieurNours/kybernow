<!--
  Une question qui a son heure, dans le coin de l'image : on emprunte l'ordinateur, un créneau commence, l'hôte le reprend.
  Elle ne prend ni la manette ni le clavier.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import Button from '../lib/Button.svelte'
  import Dot from '../lib/Dot.svelte'
  import TimeLeft from '../lib/TimeLeft.svelte'
  import type { NoticeFacts } from './facts'

  let { facts, onanswer }: { facts: NoticeFacts; onanswer: (run: () => void) => void } = $props()
  const ask = $derived(facts.ask!)
  let now = $state(Date.now())
  /** Elle peut arriver sous un clic déjà parti : rien pendant une demi-seconde. */
  let since = Infinity
  onMount(() => {
    since = performance.now()
    const timer = setInterval(() => (now = Date.now()), 500)
    return () => clearInterval(timer)
  })
  const seconds = $derived(ask.ends === undefined ? null : Math.max(0, Math.ceil((ask.ends - now) / 1000)))
  const clock = $derived(seconds === null ? '' : `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`)
  const title = $derived((facts.title ?? '').replace('{t}', clock))
</script>

{#if ask.brief}
  <div class="line"><TimeLeft left={(seconds ?? 0) / ask.of!} urgent wide /></div>
  <p class="brief"><b>{title}</b><span>{facts.text}</span></p>
{:else}
  {#if ask.who}<p class="who"><Dot state="waiting" />{#if ask.strong}<b>{ask.who}</b>{:else}<span>{ask.who}</span>{/if}</p>{/if}
  <h2>{title}</h2>
  <p>{facts.text}</p>
  {#if seconds !== null}<TimeLeft left={seconds / ask.of!} wide />{/if}
  <div class="acts">{#each facts.buttons ?? [] as b (b.label)}<Button size="large" kind={b.primary ? 'primary' : 'outline'} onclick={() => performance.now() - since >= 500 && onanswer(b.run)}>{b.label}</Button>{/each}</div>
{/if}

<style>
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who span {
    color: var(--kn-muted);
  }
  .who b {
    font-weight: 600;
  }
  h2 {
    font-size: 25px;
    font-stretch: 125%;
    letter-spacing: -0.018em;
    line-height: 1.06;
  }
  .who + h2 {
    margin-top: 8px;
  }
  h2 + p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 22px;
  }
  .line :global(i) {
    height: 9px;
    margin-top: 10px;
  }
  .brief {
    order: -1;
  }
  .brief b {
    color: var(--kn-text);
    display: block;
    font-size: 27px;
    font-stretch: 112%;
    letter-spacing: -0.015em;
    line-height: 1.2;
  }
  .brief span {
    display: block;
    margin-top: 6px;
    font-size: 20px;
    color: var(--kn-text-second);
  }
</style>
