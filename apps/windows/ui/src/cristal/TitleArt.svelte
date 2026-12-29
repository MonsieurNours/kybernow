<!-- La jaquette d'un jeu (2:3) ou l'icône d'une app (un carré). Sans image, ses initiales sur une des huit teintes que le cœur choisit. -->
<script lang="ts">
  import { titleImage, type Title } from './titles.svelte'

  let { computer, title }: { computer: string; title: Title } = $props()
  const src = $derived(titleImage(computer, title))
  let failed = $state<string | null>(null)
</script>

<span class="art" class:app={!title.game}>
  {#if src && failed !== src}<img {src} alt="" draggable="false" loading="lazy" decoding="async" onerror={() => (failed = src)} />{:else}<i class="t{title.drawn.tint}" aria-hidden="true">{title.drawn.initials}</i>{/if}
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
  .t0 {
    --a: #4a3fae;
    --b: #241d63;
  }
  .t1 {
    --a: #1f6f96;
    --b: #0f3a52;
  }
  .t2 {
    --a: #1f7a63;
    --b: #0e3f34;
  }
  .t3 {
    --a: #5d7327;
    --b: #2f3b12;
  }
  .t4 {
    --a: #94651a;
    --b: #4c320b;
  }
  .t5 {
    --a: #9a4727;
    --b: #4f2112;
  }
  .t6 {
    --a: #95335f;
    --b: #4c1830;
  }
  .t7 {
    --a: #4b5a66;
    --b: #232c34;
  }
</style>
