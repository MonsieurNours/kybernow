<!--
  « Tout voir » : la liste entière des jeux et des apps d'un ordinateur, avec une recherche et un filtre par origine.
  Elle naît du bouton de la rangée. L'étoile met en favori.
-->
<script lang="ts">
  import { Button, Choice, Icon, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import { cascade } from '../../../../../brand/v3/produits/web/mouvement.js'
  import TitleArt from './TitleArt.svelte'
  import { count, order, plain, steady, type Title, type TitlesView } from './titles.svelte'

  let {
    open,
    computer,
    name,
    view,
    from,
    onclose,
    onopen,
    onfavourite,
  }: {
    open: boolean
    computer: string
    name: string
    view: TitlesView
    from: () => Element | null
    onclose: () => void
    onopen: (t: Title, art: Element | null) => void
    onfavourite: (t: Title) => void
  } = $props()

  const h = (k: string, v = {}) => tx('link', `titles.${k}`, v)
  let query = $state('')
  let source = $state('')
  let grid: HTMLElement | null = $state(null)
  // Chaque ouverture repart de la liste entière.
  $effect(() => {
    if (open) return
    query = source = ''
  })

  const found = $derived.by(() => {
    const words = plain(query).split(/\s+/).filter(Boolean)
    return view.titles.filter((t) => (!source || t.source === source) && words.every((w) => plain(`${t.name} ${t.source_text}`).includes(w)))
  })
  const held = steady(() => `${open}\n${order(found)}`)
  const total = $derived(found.length === 1 ? h('countOne') : h('count', { x: count(found.length) }))
  const sources = $derived([{ value: '', label: h('sources.tout') }, ...view.sources.map((s) => ({ value: s.key, label: s.text }))])

  /** D'une jaquette à la plus proche dans cette direction ; tout en haut, retour à la recherche. */
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[e.key]
    const here = document.activeElement as HTMLElement | null
    if (!d || !grid || !here || !grid.contains(here)) return
    e.preventDefault()
    const kind = here.classList.contains('fav') ? '.fav' : '.open'
    const a = here.getBoundingClientRect()
    let best: [number, HTMLElement] | null = null
    for (const el of grid.querySelectorAll<HTMLElement>(kind)) {
      if (el === here) continue
      const b = el.getBoundingClientRect()
      const dx = b.left + b.width / 2 - a.left - a.width / 2
      const dy = b.top + b.height / 2 - a.top - a.height / 2
      const along = dx * d[0] + dy * d[1]
      const across = Math.abs(d[0] ? dy : dx)
      if (along <= 4 || (d[0] && across > a.height / 2)) continue
      const far = along + across * 2
      if (!best || far < best[0]) best = [far, el]
    }
    if (best) {
      best[1].focus()
      best[1].scrollIntoView({ block: 'nearest' })
    } else if (d[1] < 0) grid.closest('.all')?.querySelector('input')?.focus()
  }
  function pick(v: string) {
    source = v
    requestAnimationFrame(() => grid && cascade(grid.querySelectorAll('.item'), { shift: 0 }))
  }
</script>

<Surface {open} {onclose} label={h('tout')} {from} focus="input" items=".all>header>*,.all>.src,.all .item" class="all-titles">
  <div class="all">
    <header>
      <div>
        <h2>{view.heading}</h2>
        <p class="kn-second"><span>{name}</span> · <span role="status">{total}</span></p>
      </div>
      <label class="search"><Icon name="loupe" /><span class="kn-sr">{h('chercher')}</span><input type="search" placeholder={h('chercher')} autocomplete="off" spellcheck="false" bind:value={query} /></label>
      <button type="button" class="shut" aria-label={tx('link', 'start.common.close')} onclick={onclose}><Icon name="non" /></button>
    </header>
    {#if sources.length > 2}<div class="src"><Choice label={h('source')} options={sources} value={source} onpick={pick} /></div>{/if}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="grid" role="list" bind:this={grid} onkeydown={key}>
      {#each found as t (t.id)}
        <div class="item" class:icon={!t.game} role="listitem">
          <button type="button" class="open" aria-disabled={!view.can_launch} onclick={(e) => view.can_launch && !held() && onopen(t, e.currentTarget.querySelector('.art'))}>
            <TitleArt {computer} title={t} />
            <span class="label"><b>{t.name}</b><small>{t.source_text}</small></span>
          </button>
          {#if view.can_launch}<button type="button" class="fav" aria-pressed={t.favourite} aria-label={h(t.favourite ? 'retirer' : 'mettre', { t: t.name })} onclick={() => !held() && onfavourite(t)}><Icon name="etoile" /></button>{/if}
        </div>
      {:else}
        <div class="none"><b>{h('aucun', { q: query.trim() })}</b><Button onclick={() => ((query = ''), (source = ''))}>{h('effacer')}</Button></div>
      {/each}
      {#if view.note && !query && !source}<p class="note kn-second">{view.note}</p>{/if}
    </div>
  </div>
</Surface>

<style>
  :global(.surface.all-titles) {
    left: 40px;
    right: 40px;
    top: 58px;
    bottom: 26px;
    padding: 24px 28px 0;
    overflow: hidden;
  }
  .all {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  header h2 {
    font-size: 28px;
  }
  header p {
    margin-top: 3px;
  }
  .search {
    position: relative;
    display: block;
    width: 330px;
    margin-left: auto;
  }
  .search :global(.kn-pic) {
    position: absolute;
    left: 14px;
    top: 50%;
    translate: 0 -50%;
    color: var(--kn-muted);
  }
  .search input {
    width: 100%;
    height: 46px;
    padding: 0 14px 0 44px;
    border: 0;
    border-radius: 10px;
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    font-size: 16px;
    appearance: none;
  }
  .search input::placeholder {
    color: var(--kn-muted);
    opacity: 1;
  }
  .search input::-webkit-search-cancel-button {
    display: none;
  }
  .shut {
    width: 44px;
    height: 44px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--kn-text-second);
  }
  .shut:hover {
    background: color-mix(in srgb, var(--kn-text) 8%, transparent);
  }
  .src {
    margin-top: 18px;
    align-self: flex-start;
  }
  .grid {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: 18px;
    align-content: start;
    margin: 18px -28px 0;
    padding: 6px 28px 28px;
    scrollbar-width: thin;
    scrollbar-color: var(--kn-line-strong) transparent;
  }
  .item {
    position: relative;
    min-width: 0;
  }
  .item.icon {
    align-self: end;
  }
  .open {
    display: block;
    width: 100%;
    border-radius: 11px;
    text-align: left;
  }
  .open[aria-disabled='true'] {
    cursor: default;
  }
  .open:focus-visible {
    outline-offset: 4px;
  }
  .open :global(.art) {
    transition: transform 0.24s var(--kn-ease-out), box-shadow 0.24s;
  }
  .open:is(:hover, :focus-visible) :global(.art) {
    transform: translateY(-4px);
    box-shadow: 0 14px 28px rgb(5 7 10 / 0.42);
  }
  .label {
    display: block;
    padding: 9px 0 0 2px;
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
  .label small {
    display: block;
    color: var(--kn-muted);
    font-size: 14px;
    margin-top: 1px;
    padding-right: 22px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fav {
    position: absolute;
    right: -14px;
    bottom: -13px;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--kn-muted);
    font-size: 15px;
  }
  .fav:hover {
    color: var(--kn-text);
  }
  .fav[aria-pressed='true'] {
    color: var(--kn-accent);
  }
  .fav[aria-pressed='true'] :global(.kn-pic) {
    fill: currentColor;
  }
  .fav:focus-visible {
    outline-offset: -8px;
  }
  .none {
    grid-column: 1/-1;
    display: grid;
    justify-items: center;
    gap: 16px;
    padding: 70px 0;
    text-align: center;
  }
  .note {
    grid-column: 1/-1;
  }
  @media (prefers-reduced-motion: reduce) {
    .open:is(:hover, :focus-visible) :global(.art) {
      transform: none;
    }
  }
</style>
