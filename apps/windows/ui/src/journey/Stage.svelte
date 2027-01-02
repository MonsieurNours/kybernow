<!--
  Une page à côté du bloc (maquettes : `parcours.js`) : un état, un titre, une phrase, ce qu'il y a à faire. La même mise en
  place pour l'accueil vide, l'ajout, les comptes, les échecs et les fins.
-->
<script lang="ts" module>
  import type { IconName } from '$cristal'

  export type StageAction = { label: string; run?: () => void; main?: boolean; icon?: IconName; disabled?: boolean; bare?: boolean; submit?: boolean }
</script>

<script lang="ts">
  import { onMount, tick, untrack, type Snippet } from 'svelte'
  import { Button, Dot, Logo, type DotState } from '$cristal'
  import { tx } from '$cristal/texts'
  import { cascade } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { DARK, show, type Look } from './look.svelte'
  import { Settled } from './settled'

  let { look = DARK, name, dot = 'off', title, lead, wide = 'normal', step, onskip, skip, onback, actions = [], foot, onfoot, error = null, onsubmit, body, after }: {
    look?: Look
    /** L'ordinateur dont on parle, avec son voyant. */
    name?: string
    dot?: DotState
    title: string
    lead?: string
    /** `near` : le petit bloc, plus de place pour la page ; `first` : la toute première, aux grandes lettres. */
    wide?: 'normal' | 'near' | 'first'
    /** Les trois premiers pas : 0, 1 ou 2. */
    step?: number
    onskip?: () => void
    skip?: string
    onback?: () => void
    actions?: (StageAction | null | undefined | false)[]
    /** Une ligne sous les boutons ; `onfoot` : c'est un lien. */
    foot?: string
    onfoot?: () => void
    error?: string | null
    /** Les champs de la page se valident avec Entrée. */
    onsubmit?: () => void
    body?: Snippet
    after?: Snippet
  } = $props()

  $effect(() => show(look))
  let root: HTMLElement
  onMount(() => {
    cascade(root.children)
    // Un champ d'abord, sinon la réponse attendue ; jamais le retour.
    void tick().then(() => root.querySelector<HTMLElement>('input:not([readonly]):not([disabled]), .strong, .kn-bt.primary:not([disabled]), .acts button:not([disabled])')?.focus({ preventScroll: true }))
  })
  const shown = $derived(actions.filter((a) => !!a))
  // La page arrive sous un clic ou une touche déjà partis : ses réponses attendent une demi-seconde, pas « Retour ».
  const settled = new Settled()
  $effect.pre(() => settled.watch(title))
  function key(e: KeyboardEvent) {
    // Gardée cachée pendant que ce PC est un écran : la touche n'est pas pour elle.
    if (e.key === 'Escape' && !e.defaultPrevented && onback && root.getClientRects().length) {
      e.preventDefault()
      onback()
    }
  }
  const id = untrack(() => `stage-${Math.random().toString(36).slice(2, 7)}`)
</script>

<svelte:window onkeydown={key} />

{#if step !== undefined}
  <div class="logo"><Logo product="link" /></div>
  <div class="skip"><Button kind="bare" onclick={onskip}>{skip ?? tx('link', step === 2 ? 'start.common.later' : 'start.welcome.skip')}</Button></div>
  <ol class="thread" aria-label={tx('link', 'start.welcome.screenOf3', { n: step + 1 })}>{#each [0, 1, 2] as i (i)}<li class:on={i <= step} aria-current={i === step ? 'step' : undefined}></li>{/each}</ol>
{/if}
{#if onback}<div class="back"><Button kind="bare" icon="retour" onclick={onback}>{tx('link', 'start.common.back')}</Button></div>{/if}

<svelte:element this={onsubmit ? 'form' : 'main'} class="page {wide}" aria-labelledby={id} bind:this={root} onsubmit={(e: SubmitEvent) => (e.preventDefault(), settled.pick(() => onsubmit?.())())}>
  {#if name}<p class="who"><Dot state={dot} /><b>{name}</b></p>{/if}
  <h1 {id}>{title}</h1>
  {#if lead}<p class="lead">{lead}</p>{/if}
  {#if body}<div class="body">{@render body()}</div>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if shown.length}
    <div class="acts">
      {#each shown as a (a.label)}<Button size={a.bare ? 'normal' : 'large'} kind={a.main ? 'primary' : a.bare ? 'bare' : 'outline'} icon={a.icon} disabled={a.disabled} type={a.submit ? 'submit' : 'button'} onclick={a.run && settled.pick(a.run)}>{a.label}</Button>{/each}
    </div>
  {/if}
  {@render after?.()}
  {#if foot && onfoot}<button type="button" class="foot link" onclick={settled.pick(onfoot)}><span>{foot}</span></button>{:else if foot}<p class="foot">{foot}</p>{/if}
</svelte:element>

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
  .near {
    left: calc(var(--left) * 1px + 440px);
    width: 776px;
  }
  .first {
    left: calc(var(--left) * 1px + 606px);
    width: 610px;
  }
  .page > :global(*) {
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
  .first h1 {
    font-size: 58px;
  }
  .lead {
    margin-top: 14px;
    font-size: 17.5px;
    line-height: 1.45;
    max-width: 56ch;
    color: var(--lead, var(--kn-text-second));
  }
  .first .lead {
    font-size: 20px;
  }
  .body {
    margin-top: 24px;
  }
  .error {
    font-weight: 550;
    margin-top: 14px;
    color: var(--kn-bad);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin-top: 28px;
  }
  .foot {
    align-self: flex-start;
    margin-top: 18px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .foot.link {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    font-size: 15.5px;
    font-weight: 600;
    color: var(--kn-accent);
  }
  .foot.link:hover span {
    text-decoration: underline;
  }
  .back {
    position: absolute;
    left: 26px;
    top: 48px;
    z-index: 4;
  }
  .back :global(.kn-pic) {
    font-size: 0.9em;
  }
  .logo {
    position: absolute;
    left: 48px;
    top: 60px;
    z-index: 3;
    --logo: 25px;
  }
  .skip {
    position: absolute;
    right: 28px;
    top: 48px;
    z-index: 4;
  }
  .thread {
    position: absolute;
    left: 50%;
    bottom: 26px;
    translate: -50% 0;
    display: flex;
    gap: 8px;
    z-index: 3;
  }
  .thread li {
    width: 44px;
    height: 4px;
    border-radius: 2px;
    background: var(--kn-line-strong);
  }
  .thread .on {
    background: var(--kn-text);
  }
</style>
