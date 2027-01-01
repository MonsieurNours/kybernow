<!-- L'image change avec son adresse : jamais celle du titre d'avant le temps d'une lecture. -->
<!-- La jaquette d'un jeu (2:3) ou l'icône d'une app (un carré). Sans image, ses initiales sur une des huit teintes que le cœur choisit. -->
<script lang="ts">
  import { titleImage, type Title } from './titles.svelte'

  let { computer, title }: { computer: string; title: Title } = $props()
  const src = $derived(titleImage(computer, title))
  let failed = $state<string | null>(null)
</script>

<span class="art" class:app={!title.game}>
  {#key src}{#if src && failed !== src}<img {src} alt="" draggable="false" loading="lazy" decoding="async" onerror={() => (failed = src)} />{:else}<i style:--a={title.drawn.from} style:--b={title.drawn.to} aria-hidden="true">{title.drawn.initials}</i>{/if}{/key}
</span>

<style>
  .art {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 2/3;
    border-radius: 9px;
    overflow: hidden;
    container-type: inline-size;
    background: #10151c;
    box-shadow: 0 8px 22px rgb(5 7 10 / 0.32);
  }
  .art.app {
    aspect-ratio: 1;
    border-radius: 22%;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.16);
    pointer-events: none;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  i {
    display: grid;
    place-items: center;
    height: 100%;
    font: 680 34cqw/1 var(--kn-font-text);
    font-stretch: 112%;
    letter-spacing: -0.02em;
    color: #fff;
    background: linear-gradient(135deg, var(--a), var(--b));
  }
</style>
