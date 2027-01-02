<!-- Les écrans de l'ordinateur, et cet appareil à côté : la place se voit avant de se lire. `tight` : sans la place vide à gauche. -->
<script lang="ts">
  import { tx } from '$cristal/texts'

  let { place, tight = false }: { place: 'left' | 'right'; tight?: boolean } = $props()
</script>

<svg class:right={place === 'right'} class:tight viewBox={tight ? '80 8 214 80' : '0 8 300 80'} aria-hidden="true">
  <g class="theirs">
    <rect x="86" y="14" width="62" height="40" rx="4" />
    <rect x="152" y="14" width="62" height="40" rx="4" />
    <path d="M117 54v9M104 63h26M183 54v9M170 63h26" />
  </g>
  <g class="here">
    <path class="plaster" d="M4 0H62A4 4 0 0 1 66 4V36A4 4 0 0 1 62 40H4A4 4 0 0 1 0 36V4A4 4 0 0 1 4 0Z" />
    <path class="crystal" d="M64 1L20 40H62A4 4 0 0 0 66 36V4Z" />
    <path class="beam" d="M65 0L20 40" />
    <path class="foot" d="M33 40v9M20 49h26" />
    <text x="33" y="67" text-anchor="middle">{tx('link', 'titles.useAsDisplay.ici')}</text>
  </g>
</svg>

<style>
  svg {
    display: block;
    flex: none;
    width: 250px;
    height: 80px;
    overflow: visible;
    font: 600 14px var(--kn-font-text);
  }
  .tight {
    width: 214px;
    margin-bottom: 20px;
  }
  .theirs {
    fill: color-mix(in srgb, var(--kn-text) 6%, transparent);
    stroke: var(--kn-muted);
    stroke-width: 1.6;
  }
  .here {
    transform: translate(8px, 14px);
    transition: transform 0.32s var(--kn-ease-out);
  }
  .right .here {
    transform: translate(222px, 14px);
  }
  .plaster {
    fill: var(--kn-plaster);
  }
  .crystal {
    fill: var(--kn-fill);
  }
  .beam {
    fill: none;
    stroke: var(--kn-beam);
    stroke-width: 1.6;
  }
  .foot {
    fill: none;
    stroke: var(--kn-text-second);
    stroke-width: 1.6;
  }
  text {
    fill: var(--kn-text);
  }
  @media (prefers-reduced-motion: reduce) {
    .here {
      transition: none;
    }
  }
</style>
