<!--
  Un écran de la session des maquettes, pour le banc : l'image de l'ordinateur derrière, les vrais
  composants devant, nourris par `demo.svelte.ts`. Développement seulement.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { tx } from '$cristal/texts'
  import { SessionDeck, SessionGrip, SessionSigns } from '$cristal/session'
  import css from '../../../../../docs/refonte-0.90/cristal/session.css?raw'
  import source from '../../../../../docs/refonte-0.90/cristal/session.js?raw'
  import type { Demo } from './demo.svelte'

  let { demo, picture, bright, alone = false, ready }: { demo: Demo; picture: string; bright: boolean; alone?: boolean; ready: () => void } = $props()

  // L'écran clair de l'ordinateur : celui des maquettes, tel quel.
  const desk = /const pc=\(\)=>(\{[\s\S]*?<span>18:24<\/span><\/div><\/div>`\});/.exec(source)![1]
  const pc = new Function('window', 'CH', desk.slice(1, -1)) as (w: unknown, ch: () => boolean) => string
  const html = $derived(pc({ langue: () => (demo.fr ? 'fr' : 'en') }, () => false))
  const scene = `<style>${css.split('/* ---- La scène de la maquette ---- */')[1]}</style>`

  let deck: SessionDeck
  let grip: HTMLElement | null = $state(null)
  const button = $derived(demo.menu === 'button' ? { left: 12, top: 12, right: false, far: false } : undefined)
  let open = $state(false)

  onMount(() => {
    demo.hooks = {
      open: (p) => (deck.openBar(p), sync()),
      close: () => (deck.closeBar(), sync()),
      panel: (p, sub = null) => (deck.show(p, sub), sync()),
      notify: (n) => deck.notify(n),
      end: () => deck.endNotice(),
    }
    ready()
  })
  function sync() {
    open = deck.isOpen()
    demo.panel = deck.current()
  }
  // Les gestes de la scène ouvrent et ferment par la page elle-même : l'état se relit après chacun.
  const look = () => setTimeout(sync)
</script>

<svelte:window onclick={look} onkeydown={look} onpointerdown={look} />
{@html scene}

{#snippet session()}
  <SessionSigns signs={demo.signs} pinned={demo.panel === 'stats' ? undefined : demo.pinnedLines} tint={demo.tint} {button} open={open && !demo.touch} touch={!!demo.touch} wall={demo.wall ? tx('session', 'playstation.theConsoleCantStreamWhat') : undefined} />
  {#if demo.touch}<SessionGrip tint="spectre" keyboard={demo.role === 'guest' && demo.right === 'spectator' ? undefined : demo.keyboard} hidden={open} bind:el={grip} onopen={() => demo.hooks.open()} onkeyboard={() => {}} />{/if}
  <SessionDeck
    bind:this={deck}
    facts={demo.facts}
    ask={demo.ask}
    card={demo.card}
    shortcuts={demo.shortcuts}
    onshortcuts={demo.toggleShortcuts}
    dim={demo.dim}
    held={[]}
    touch={!!demo.touch}
    handle={grip ? grip.getBoundingClientRect() : button ? { left: button.left, top: button.top, width: 48, height: 48 } : null}
  />
{/snippet}

<div class="sc-app" style:--pc={demo.touch ? (innerWidth < 600 ? Math.min : Math.max)(innerWidth / 1280, innerHeight / 800) : 1} data-d={demo.touch ? (innerWidth < 600 ? 'debout' : 'telephone') : demo.narrow ? 'etroit' : 'bureau'} class:fini={demo.ended}>
  <div class="sc-vue">{#if bright}{@html html}{:else}<img src={picture} alt="" />{/if}</div>
  {#if !alone}{@render session()}{/if}
</div>

<style>
  .sc-app {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: 0 !important;
    box-shadow: none !important;
    background: #05070a;
    font: 400 16px/1.45 Archivo, sans-serif;
  }
  .sc-app :global(.sc-pc) {
    transform: scale(var(--pc, 1)) translate(-50%, -50%);
  }
  /* Comme les maquettes : leurs textes d'exemple n'ont pas les marges du navigateur. */
  :global(:where(.sc-pc) :where(h1, h2, p, ul)) {
    margin: 0;
    padding: 0;
    list-style: none;
  }
</style>
