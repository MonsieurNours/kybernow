<!--
  Ce PC est un écran en plus : l'image seule. De qui il est l'écran et « Arrêter » se montrent au début, puis au moindre
  geste, et s'effacent ; ils restent tant que le pointeur est dessus.
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { Button, Dot } from '$cristal'
  import { close, open } from '../../../../../brand/v3/produits/web/mouvement.js'

  let { text, stop, leaving, stirred, onstop, onrect, onidle }: {
    text: string
    stop: string
    /** Une session commence sur l'ordinateur : ce n'est plus à la personne d'arrêter. */
    leaving: boolean
    /** Augmente à chaque geste sur l'image. */
    stirred: number
    onstop: () => void
    /** Ce que la barre occupe ; le reste de l'image est à l'ordinateur. */
    onrect: (r: DOMRect | null) => void
    /** Effacée : la page peut dormir. */
    onidle: () => void
  } = $props()
  const STAYS = 4200

  let el: HTMLElement
  let there = $state(false)
  let over = false
  let timer = 0
  /** Elle arrive sous un clic ou une touche déjà partis : rien pendant une demi-seconde. */
  let since = 0
  let turn = 0

  const busy = () => over || !!el.querySelector(':focus-visible') || leaving
  async function show() {
    clearTimeout(timer)
    timer = window.setTimeout(hide, STAYS)
    if (there) return
    const n = ++turn
    there = true
    since = performance.now()
    await tick()
    if (n !== turn) return
    onrect(el.getBoundingClientRect())
    open(el, { items: [] })
  }
  async function hide() {
    if (!there || busy()) return
    const n = ++turn
    there = false
    await close(el)
    if (n !== turn) return
    onrect(null)
    onidle()
  }
  function rest() {
    over = false
    clearTimeout(timer)
    timer = window.setTimeout(hide, STAYS)
  }
  $effect(() => {
    void stirred
    void leaving
    untrack(() => void show())
  })
  onMount(() => {
    const seen = new ResizeObserver(() => there && onrect(el.getBoundingClientRect()))
    seen.observe(el)
    const moved = () => there && onrect(el.getBoundingClientRect())
    addEventListener('resize', moved)
    return () => {
      seen.disconnect()
      removeEventListener('resize', moved)
      clearTimeout(timer)
      // Partie en plein effacement (« La liaison est coupée » prend la place) : elle n'a plus rien à dire de sa forme.
      turn++
    }
  })
</script>

<div class="kn" data-theme="dark">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="as-display" class:leaving role="group" bind:this={el} onpointerenter={() => (over = true)} onpointerleave={rest}>
    <p role="status"><Dot state="on" /><span>{text}</span></p>
    {#if !leaving}<Button onclick={() => performance.now() - since > 500 && onstop()}>{stop}</Button>{/if}
  </div>
</div>

<style>
  .kn {
    position: fixed;
    inset: 0;
    background: none;
    pointer-events: none;
  }
  .as-display {
    position: absolute;
    left: 50%;
    top: 22px;
    translate: -50% 0;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 20px;
    width: max-content;
    max-width: calc(100% - 32px);
    min-height: 58px;
    padding: 7px 7px 7px 20px;
    border-radius: 14px;
    background: var(--kn-surface);
    color: var(--kn-text);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    pointer-events: auto;
  }
  .leaving {
    padding-right: 20px;
  }
  p {
    display: flex;
    align-items: center;
    gap: 11px;
    font-weight: 550;
  }
  .as-display :global(.kn-bt) {
    --kn-line-strong: color-mix(in srgb, var(--kn-muted) 50%, var(--kn-surface));
    flex: none;
  }
</style>
