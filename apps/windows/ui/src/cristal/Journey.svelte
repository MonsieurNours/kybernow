<!--
  Une page à côté du bloc : un échec, une attente, un accueil vide. Un état, un titre, une phrase, ce qu'il
  faut vérifier, quoi faire (maquettes : `parcours.js`).
-->
<script lang="ts" module>
  import type { IconName } from '$cristal'

  export type PageAction = { label: string; run: () => void; main?: boolean; icon?: IconName; disabled?: boolean; bare?: boolean }
  export type Page = {
    /** L'ordinateur dont on parle, avec son voyant. */
    name?: string
    dot?: 'alert' | 'off' | 'on' | 'waiting'
    title: string
    lead?: string
    /** « À vérifier ». */
    checks?: string[]
    actions: PageAction[]
    /** « Envoyer le journal », sous les boutons. */
    journal?: () => void
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Button, Dot } from '$cristal'
  import { tx } from '$cristal/texts'
  import { Settled } from '../journey/settled'

  let { page, children }: { page: Page; children?: Snippet } = $props()
  // Une panne s'affiche sous un clic déjà parti, ou son bouton change de sens : rien pendant une demi-seconde.
  const settled = new Settled()
  $effect.pre(() => settled.watch([page.title, ...page.actions.map((a) => a.label)].join('\n')))
</script>

<main class="page">
  {#if page.name}<p class="who"><Dot state={page.dot ?? 'off'} /><b>{page.name}</b></p>{/if}
  <h1>{page.title}</h1>
  {#if page.lead}<p class="lead">{page.lead}</p>{/if}
  {#if page.checks?.length}
    <div class="body checks">
      <b>{tx('link', 'start.failed.thingsToCheck')}</b>
      <ul>{#each page.checks as c (c)}<li>{c}</li>{/each}</ul>
    </div>
  {/if}
  {#if page.actions.length}
    <div class="acts">
      {#each page.actions as a (a.label)}<Button size={a.bare ? 'normal' : 'large'} kind={a.main ? 'primary' : a.bare ? 'bare' : 'outline'} icon={a.icon} disabled={a.disabled} onclick={settled.pick(a.run)}>{a.label}</Button>{/each}
    </div>
  {/if}
  {@render children?.()}
  {#if page.journal}<button type="button" class="foot" onclick={page.journal}><span>{tx('link', 'start.common.sendTheLog')}</span></button>{/if}
</main>

<style>
  .page {
    position: absolute;
    left: calc(var(--left) * 1px + 566px);
    width: 650px;
    top: 64px;
    bottom: 24px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: stretch;
  }
  .page > * {
    flex: none;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
  }
  .who b {
    font-weight: 600;
  }
  h1 {
    font-size: 44px;
    letter-spacing: -0.028em;
    line-height: 1.04;
    margin-left: -0.03em;
  }
  .lead {
    margin-top: 14px;
    font-size: 17.5px;
    line-height: 1.45;
    max-width: 56ch;
    color: var(--lead, var(--kn-text-second));
  }
  .body {
    margin-top: 24px;
  }
  .checks b {
    font-weight: 600;
  }
  .checks ul {
    display: grid;
    gap: 7px;
    margin-top: 9px;
  }
  .checks li {
    position: relative;
    padding-left: 22px;
    color: var(--lead, var(--kn-text-second));
  }
  .checks li::before {
    content: '';
    position: absolute;
    left: 1px;
    top: 0.4em;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    border: 1.5px solid var(--kn-muted);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin-top: 28px;
  }
  .foot {
    display: inline-flex;
    align-items: center;
    align-self: flex-start;
    min-height: 44px;
    margin-top: 18px;
    font-size: 15.5px;
    font-weight: 600;
    color: var(--kn-accent);
  }
  .foot:hover span {
    text-decoration: underline;
  }
</style>
