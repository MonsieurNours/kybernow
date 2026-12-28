<!--
  L'ordinateur choisi, à côté de son bloc : son état, son nom, une ligne, ce qu'on peut en faire, son profil,
  et au plus un bandeau. Une vue sans logique : elle montre ce qu'on lui donne (home.svelte.ts).
-->
<script lang="ts" module>
  import type { DotState, IconName } from '$cristal'

  export type HeroAction = { id: string; label: string; run: () => void; main?: boolean; icon?: IconName; disabled?: boolean; why?: string }
  export type HeroFacts = {
    /** Change quand l'ordinateur change : son texte rejoue son arrivée. */
    key: string
    dot: DotState
    state: string
    system: string
    name: string
    line: string
    /** « Demande envoyée… », puis ce qu'il faut vérifier : à la place de la ligne et du profil. */
    wake?: { strong?: string; text: string; checks?: string[] }
    alert?: string
    actions: HeroAction[]
    profile?: { value: string | null; options: { value: string; label: string }[]; text: string; pick: (v: string) => void }
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Button, Choice, Dot } from '$cristal'
  import { tx } from '$cristal/texts'

  let { facts, titles, fresh, band }: { facts: HeroFacts; titles: boolean; fresh: boolean; band?: Snippet } = $props()
  const why = $derived(facts.actions.find((a) => a.why)?.why)
</script>

{#key facts.key}
  <div class="hero" class:titles class:banded={!!band} class:kn-rise={fresh}>
    <p class="state"><Dot state={facts.dot} /><b>{facts.state}</b>{#if facts.system}<span class="kn-second">{facts.system}</span>{/if}</p>
    <h1>{facts.name}</h1>
    {#if facts.wake}
      <div class="wake" role="status">
        <p>{#if facts.wake.strong}<b>{facts.wake.strong}</b>{:else}{facts.wake.text}{/if}</p>
        {#if facts.wake.strong && facts.wake.text}<p class="kn-second">{facts.wake.text}</p>{/if}
        {#if facts.wake.checks?.length}<ul>{#each facts.wake.checks as c (c)}<li>{c}</li>{/each}</ul>{/if}
      </div>
    {:else}
      <p class="kn-second line">{facts.line}</p>
    {/if}
    {#if facts.alert}<p class="kn-error" role="alert">{facts.alert}</p>{/if}
    <div class="acts">
      {#each facts.actions as a (a.id)}<Button size="large" kind={a.main ? 'primary' : 'outline'} icon={a.icon} disabled={a.disabled} aria-describedby={a.why ? 'why' : undefined} data-act={a.id} onclick={a.run}>{a.label}</Button>{/each}
    </div>
    {#if why}<p class="why" id="why">{why}</p>{/if}
    {#if facts.profile && !facts.wake}
      <div class="profile">
        <div class="pick"><Choice label={tx('link', 'home.profileLabel')} options={facts.profile.options} value={facts.profile.value} onpick={facts.profile.pick} /></div>
        <p class="kn-second">{facts.profile.text}</p>
      </div>
    {/if}
    {@render band?.()}
  </div>
{/key}

<style>
  /* Sans la rangée des titres, le bloc et ses actions prennent la place. */
  .hero {
    position: absolute;
    left: calc(var(--left) * 1px + 590px);
    top: calc(var(--top) * 1px + 176px);
    width: 640px;
  }
  .hero.titles {
    left: calc(var(--left) * 1px + 474px);
    top: calc(var(--top) * 1px + 104px);
    width: 760px;
  }
  .state {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .state b {
    font-weight: 600;
  }
  .state .kn-second {
    margin-left: 4px;
  }
  h1 {
    font-size: 64px;
    margin: 10px 0 12px -0.03em;
    letter-spacing: -0.03em;
    line-height: 1;
    /* Un nom très long passe à la ligne, même sans espace. */
    overflow-wrap: anywhere;
  }
  .titles h1 {
    font-size: 58px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 22px;
  }
  .why {
    margin-top: 10px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .profile {
    margin-top: 26px;
  }
  .pick {
    width: 372px;
    flex: none;
  }
  .profile p {
    margin-top: 10px;
    font-size: 15px;
  }
  .titles .profile {
    display: flex;
    align-items: center;
    gap: 18px;
    margin-top: 18px;
  }
  .titles .profile p {
    margin-top: 0;
  }
  .titles.banded {
    top: calc(var(--top) * 1px + 92px);
  }
  .titles.banded .acts {
    margin-top: 16px;
  }
  .titles.banded .profile {
    margin-top: 12px;
  }
  .wake {
    margin-top: 4px;
    max-width: 62ch;
    min-height: 23px;
  }
  .wake ul {
    display: grid;
    gap: 5px;
    margin-top: 10px;
  }
  .wake li {
    position: relative;
    padding-left: 20px;
    color: var(--kn-text-second);
  }
  .wake li::before {
    content: '';
    position: absolute;
    left: 1px;
    top: 0.42em;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    border: 1.5px solid var(--kn-muted);
  }
</style>
