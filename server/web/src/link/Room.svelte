<!--
  La pièce : le bloc vivant et l'image de l'ordinateur, et par-dessus la page du moment (mot de passe, accueil,
  « Rejoindre »). Une seule instance pour toute la visite : le bloc ne se recrée jamais près d'une session.
  Étroite, elle met le bloc en haut et la page dessous.
-->
<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte'
  import { theme } from '$cristal'
  import { Block } from '$cristal/block'
  import { again, attach, phase, room } from './dive.svelte'


  let { children }: { children: Snippet } = $props()
  let width = $state(innerWidth)
  let height = $state(innerHeight)
  let el: HTMLElement | null = $state(null)

  /** Les maquettes tiennent dans 1280 × 716 ; plus grande, la fenêtre les centre. */
  const wide = $derived(width >= 900 && height >= 480)
  const left = $derived(wide ? Math.max(0, (width - 1280) / 2) : 0)
  const top = $derived(wide ? Math.max(0, (height - 716) / 2) : 0)
  /** Entre 900 et 1280 points, tout se resserre vers la gauche. */
  const squeeze = $derived(wide && width < 1280 ? (width - 900) / 380 : 1)
  const small = $derived(Math.min(170, Math.max(96, height * 0.2)))
  /** Étroite, la page défile : le bloc part avec elle, jamais sous un nom qui monte. */
  let scrolled = $state(0)
  const off = $derived(wide || room.scene !== 'page' ? 0 : scrolled)
  const place = $derived(wide ? { x: left + 160 + 102 * squeeze, y: top + 300, side: 230 + 100 * squeeze } : { x: width / 2, y: 74 + small / 2 - off, side: small })
  // Le fond est cadré et teinté une fois : il se refait quand le thème ou la fenêtre change.
  $effect(() => {
    void [theme.now, width, height]
    const timer = setTimeout(() => untrack(again), 250)
    return () => clearTimeout(timer)
  })
  // La page d'abord ; les images du bloc se lisent une fois qu'elle est à l'écran.
  let painted = $state(false)
  onMount(() => void requestAnimationFrame(() => requestAnimationFrame(() => (painted = true))))
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} bind:scrollY={scrolled} />

<div class="kn room" class:wide class:gone={room.scene === 'session'} data-theme={theme.now} data-tint="spectre" bind:this={el} style:--left="{left}px" style:--top="{top}px" style:--column="{left + 330 + 202 * squeeze}px" style:--under="{74 + small + 34}px">
  <!-- En images, comme dans les maquettes du client web : la carte graphique reste à la vidéo. -->
  {#if painted}<Block pictures {place} tint="spectre" dark={theme.now === 'dark'} life={room.life} picture={room.behind} follow={el} onready={(v) => attach(v, el)} onphase={phase} />{/if}
  <div class="over" class:covered={room.covered} inert={room.covered}>{@render children()}</div>
</div>
