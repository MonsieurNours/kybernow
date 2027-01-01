<!--
  La rangée des jeux et des apps sous l'ordinateur choisi (docs/link-ui.md, « Jeux et apps à l'accueil ») : celui que
  l'on reprend, en large, puis les favoris et les derniers ouverts. Un clic ouvre la session et lance le titre ;
  clic droit : favori. Un invité les voit sans pouvoir les lancer.
-->
<script lang="ts">
  import { Button, Icon } from '$cristal'
  import { tx } from '$cristal/texts'
  import { step } from '../../../../cristal/lib/keys'
  import TitleArt from './TitleArt.svelte'
  import { order, steady, type Title, type TitlesView } from './titles.svelte'

  let {
    computer,
    name,
    view,
    picture,
    off,
    lent = false,
    planned,
    all = $bindable(null),
    onopen,
    onall,
    onfavourite,
    onapps,
  }: {
    computer: string
    name: string
    view: TitlesView
    /** La dernière image de l'ordinateur : le fond de « Reprendre ». */
    picture: string | null
    /** L'ordinateur est éteint : un titre choisi l'attend. */
    off: boolean
    /** Prêté à quelqu'un : la rangée reste, sans rien ouvrir. */
    lent?: boolean
    /** Le titre choisi pendant qu'il était éteint. */
    planned: Title | null
    /** Le bouton « Tout voir », d'où naît sa fenêtre. */
    all?: HTMLButtonElement | null
    onopen: (t: Title, art: Element | null) => void
    onall: () => void
    onfavourite: (t: Title) => void
    onapps?: () => void
  } = $props()

  const opens = $derived(view.can_launch && !lent)
  const held = steady(() => `${lent}\n${order(view.titles)}`)
  const h = (k: string, v = {}) => tx('link', `titles.${k}`, v)
  const resume = $derived(view.titles.find((t) => t.id === view.resume) ?? null)
  const others = $derived(view.titles.filter((t) => t !== resume).slice(0, resume ? 6 : 8))
  let row: HTMLElement | null = $state(null)

  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (!d || !row) return
    const items = [...row.querySelectorAll<HTMLElement>('button')]
    const i = step(items.map(() => true), items.indexOf(document.activeElement as HTMLElement), d)
    if (i < 0) return
    e.preventDefault()
    items[i].focus()
  }
  const open = (t: Title) => (e: MouseEvent) => opens && !held() && onopen(t, (e.currentTarget as Element).querySelector('.art'))
  const star = (t: Title) => (e: MouseEvent) => {
    e.preventDefault()
    if (opens && !held()) onfavourite(t)
  }
</script>

{#if view.shelf === 'empty'}
  <section class="titles" aria-label={h('mixte')}>
    <div class="empty">
      <span class="ghosts" aria-hidden="true"><i></i><i></i><i></i></span>
      <div>
        <h2>{h('vide.0')}</h2>
        <p class="kn-second">{h('vide.1', { n: name })}</p>
        {#if onapps}<Button icon="apps" onclick={onapps}>{h('vide.2')}</Button>{/if}
      </div>
    </div>
  </section>
{:else if view.shelf === 'reading'}
  <section class="titles" aria-busy="true" aria-label={h('mixte')}>
    <div class="head"><h2>{h('mixte')}</h2><p class="kn-second" role="status">{h('lecture', { n: name })}</p></div>
    <div class="row reading" aria-hidden="true">{#each { length: 7 } as _, i (i)}<i></i>{/each}</div>
  </section>
{:else if view.shelf === 'ready'}
  <section class="titles" class:off={off || lent} aria-label={view.heading}>
    <div class="head">
      <h2>{view.heading}</h2>
      <p class="kn-second" role="status">{!view.can_launch ? h('inviteT', { personne: name }) : lent ? h('prete') : off ? h(planned ? 'prevu' : 'eteint', { t: planned?.name ?? '', n: name }) : ''}</p>
      {#if !lent}<Button kind="bare" size="small" end="suite" bind:el={all} aria-haspopup="dialog" onclick={onall}>{h('tout')}</Button>{/if}
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="row" class:plain={!resume} role="list" bind:this={row} onkeydown={key}>
      {#if resume}
        <div role="listitem" class="item resume">
          <button type="button" aria-disabled={!opens} onclick={open(resume)} oncontextmenu={star(resume)}>
            {#if picture}<img src={picture} alt="" draggable="false" />{/if}
            <span class="small"><TitleArt {computer} title={resume} /></span>
            <span class="words">{#if opens}<small>{h('reprendre')}</small>{/if}<b>{resume.name}</b><small>{resume.when}</small></span>
          </button>
        </div>
      {/if}
      {#each others as t (t.id)}
        <div role="listitem" class="item" class:game={t.game}>
          <button type="button" class:app={!t.game} title={t.name} aria-disabled={!opens} onclick={open(t)} oncontextmenu={star(t)}>
            <TitleArt {computer} title={t} />
            <span class="label"><b>{t.name}</b></span>
          </button>
          {#if t.favourite}<span class="star"><Icon name="etoile" /><span class="kn-sr">{h('favori')}</span></span>{/if}
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  .titles {
    position: absolute;
    left: calc(var(--left) * 1px + 40px);
    top: calc(var(--top) * 1px + 434px);
    width: 1200px;
    height: 248px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 44px;
  }
  .head h2 {
    font-size: 17px;
    font-weight: 620;
    font-stretch: 100%;
    letter-spacing: -0.005em;
  }
  .head p {
    font-size: 15px;
  }
  .head > :global(.kn-bt) {
    margin: 0 -12px 0 auto;
  }
  .head > :global(.kn-bt .kn-pic) {
    font-size: 0.9em;
  }
  .row {
    display: grid;
    grid-template-columns: 316px repeat(6, 120px);
    justify-content: space-between;
    margin-top: 6px;
  }
  /* Rien à reprendre encore : une jaquette de plus de chaque côté. */
  .row.plain {
    grid-template-columns: repeat(8, 120px);
  }
  .item {
    position: relative;
    min-width: 0;
  }
  button {
    display: block;
    width: 100%;
    border-radius: 11px;
    text-align: left;
  }
  button[aria-disabled='true'] {
    cursor: default;
  }
  button:focus-visible {
    outline-offset: 4px;
  }
  button :global(.art) {
    transition: transform 0.24s var(--kn-ease-out), box-shadow 0.24s, filter 0.3s;
  }
  .item:not(.resume) > button:is(:hover, :focus-visible) :global(.art) {
    transform: translateY(-4px);
    box-shadow: 0 14px 28px rgb(5 7 10 / 0.42);
  }
  .label b {
    display: block;
    font-size: 14.5px;
    font-weight: 600;
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button:not(.app) .label {
    position: absolute;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
  }
  .app .label {
    display: block;
    margin-top: 10px;
    text-align: center;
  }
  .resume > button {
    position: relative;
    height: 180px;
    overflow: hidden;
    background: #10151c;
    box-shadow: 0 8px 22px rgb(5 7 10 / 0.32);
    transition: transform 0.24s var(--kn-ease-out), box-shadow 0.24s;
  }
  .resume > button > img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform 0.5s var(--kn-ease-out), filter 0.3s;
  }
  .resume > button:is(:hover, :focus-visible) {
    transform: translateY(-3px);
    box-shadow: 0 14px 28px rgb(5 7 10 / 0.42);
  }
  .resume > button:is(:hover, :focus-visible) > img {
    transform: scale(1.03);
  }
  .resume > button::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: linear-gradient(transparent 34%, rgb(5 7 10 / 0.86));
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.16);
  }
  .small {
    position: absolute;
    z-index: 1;
    left: 14px;
    bottom: 14px;
    width: 52px;
  }
  .small :global(.art) {
    border-radius: 5px;
    box-shadow: 0 0 0 1px rgb(255 255 255 / 0.2);
  }
  .small :global(.art.app) {
    border-radius: 12px;
  }
  .words {
    position: absolute;
    z-index: 1;
    left: 80px;
    right: 14px;
    bottom: 13px;
    color: #fff;
    text-shadow: 0 1px 8px rgb(5 7 10 / 0.6);
  }
  .words b {
    display: block;
    font-size: 20px;
    font-weight: 660;
    font-stretch: 112%;
    letter-spacing: -0.015em;
    line-height: 1.15;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .words small {
    display: block;
    font-size: 14px;
    color: #dce5e9;
    line-height: 1.35;
  }
  .star {
    position: absolute;
    right: 6px;
    top: 6px;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgb(5 7 10 / 0.62);
    color: #fff;
    font-size: 12px;
    pointer-events: none;
    text-shadow: none;
  }
  .star :global(.kn-pic) {
    fill: currentColor;
    stroke: none;
  }
  .off :global(.art),
  .off .resume > button > img {
    filter: grayscale(0.75) brightness(0.62);
  }
  .off button:is(:hover, :focus-visible) :global(.art),
  .off .resume > button:is(:hover, :focus-visible) > img {
    filter: grayscale(0.2) brightness(0.86);
  }
  .reading > i {
    display: block;
    height: 180px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--kn-text) 9%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    animation: breathe 1.1s ease-in-out infinite alternate;
  }
  .reading > i:nth-child(2n) {
    animation-delay: 0.18s;
  }
  .reading > i:nth-child(3n) {
    animation-delay: 0.36s;
  }
  @keyframes breathe {
    to {
      opacity: 0.42;
    }
  }
  .empty {
    display: flex;
    align-items: center;
    gap: 34px;
    height: 224px;
    margin-top: 14px;
    padding: 0 34px;
    border-radius: 14px;
    background: color-mix(in srgb, var(--kn-background) 46%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  .empty h2 {
    font-size: 21px;
    font-weight: 620;
    font-stretch: 112%;
    letter-spacing: -0.005em;
  }
  .empty p {
    margin: 8px 0 18px;
    max-width: 52ch;
  }
  .ghosts {
    display: flex;
    flex: none;
  }
  .ghosts i {
    width: 76px;
    height: 114px;
    border-radius: 8px;
    border: 1.5px dashed var(--kn-line-strong);
    margin-left: -26px;
    background: color-mix(in srgb, var(--kn-background) 70%, transparent);
  }
  .ghosts i:first-child {
    margin-left: 0;
    transform: rotate(-7deg) translateY(5px);
  }
  .ghosts i:nth-child(2) {
    z-index: 1;
  }
  .ghosts i:nth-child(3) {
    transform: rotate(7deg) translateY(5px);
  }
  @media (prefers-reduced-motion: reduce) {
    button:is(:hover, :focus-visible) :global(:is(.art, img)),
    .resume > button:is(:hover, :focus-visible) {
      transform: none !important;
    }
    .reading > i {
      animation: none;
    }
  }
</style>
