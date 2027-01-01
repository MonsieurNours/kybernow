<!--
  Un ordinateur prêté ou emprunté, à côté de son bloc : où il en est, en une phrase, le temps qui reste, ce qu'on peut faire.
  La même page à l'accueil et pendant la demande (journey/Borrow.svelte). Une vue sans logique.
-->
<script lang="ts" module>
  import type { DotState } from '$cristal'
  import type { HeroAction } from './Hero.svelte'

  export type LoanFacts = {
    /** Change quand l'état change : le texte rejoue son arrivée. */
    key: string
    dot: DotState
    state: string
    system?: string
    title: string
    text?: string
    /** Une seconde phrase, plus discrète. */
    more?: string
    /** La part de temps qui reste, de 0 à 1 ; `urgent` : il faut faire vite. */
    left?: number
    urgent?: boolean
    /** Quelque chose se prépare, sans fin connue. */
    busy?: boolean
    error?: string
    actions: (HeroAction & { bare?: boolean })[]
  }
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Button, Dot, TimeLeft } from '$cristal'
  import Wait from '../journey/Bar.svelte'

  let { facts, fresh = true, titles = false }: { facts: LoanFacts; fresh?: boolean; /** La rangée des titres est dessous. */ titles?: boolean } = $props()
  const rise = untrack(() => fresh)
  // Retirer demande confirmation : le focus va sur « Annuler », puis revient d'où il était.
  const asks = $derived(facts.actions.some((a) => a.id === 'keep'))
  let asked = false
  let root: HTMLElement | undefined = $state()
  $effect(() => {
    if (asks === asked) return
    asked = asks
    void tick().then(() => root?.querySelector<HTMLElement>(`[data-act=${asks ? 'keep' : 'remove'}]`)?.focus({ preventScroll: true }))
  })
</script>

{#key facts.key}
  <div class="hero loan" class:titles class:kn-rise={rise} bind:this={root}>
    <p class="state"><Dot state={facts.dot} /><b>{facts.state}</b>{#if facts.system}<span>{facts.system}</span>{/if}</p>
    <h1>{facts.title}</h1>
    {#if facts.text}<p class="text" role="status">{facts.text}</p>{/if}
    {#if facts.left !== undefined}<TimeLeft left={facts.left} urgent={facts.urgent} />{:else if facts.busy}<Wait />{/if}
    {#if facts.more}<p class="more">{facts.more}</p>{/if}
    {#if facts.error}<p class="kn-error" role="alert">{facts.error}</p>{/if}
    {#if facts.actions.length}
      <div class="acts">
        {#each facts.actions as a (a.id)}<Button size={a.bare ? 'normal' : 'large'} kind={a.main ? 'primary' : a.bare ? 'bare' : 'outline'} icon={a.icon} disabled={a.disabled} aria-describedby={a.why ? 'loan-why' : undefined} data-act={a.id} onclick={a.run}>{a.label}</Button>{/each}
      </div>
      {#each facts.actions.filter((a) => a.why).slice(0, 1) as a (a.id)}<p class="more" id="loan-why">{a.why}</p>{/each}
    {/if}
  </div>
{/key}

<style>
  .loan {
    position: absolute;
    left: calc(var(--left) * 1px + 566px);
    top: calc(var(--top) * 1px + 196px);
    width: 658px;
  }
  .loan.titles {
    left: calc(var(--left) * 1px + 474px);
    top: calc(var(--top) * 1px + 104px);
    width: 760px;
  }
  .titles h1 {
    font-size: 48px;
  }
  .titles .acts {
    margin-top: 18px;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .state b {
    font-weight: 600;
  }
  .state span {
    color: var(--kn-muted);
  }
  h1 {
    font-size: 54px;
    letter-spacing: -0.03em;
    line-height: 1.02;
    margin: 12px 0 14px -0.03em;
    overflow-wrap: anywhere;
  }
  .text {
    max-width: 32em;
    font-size: 18px;
    line-height: 1.45;
    color: var(--kn-text-second);
  }
  .more {
    max-width: 36em;
    margin-top: 12px;
    font-size: 16px;
    line-height: 1.45;
    color: var(--kn-muted);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 26px;
  }
</style>
