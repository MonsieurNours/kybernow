<!--
  Le cadran d'un stick (docs/manettes.md) : sa vraie position, le cercle qui ne compte plus, l'anneau des deux secondes.
  `at` : la valeur de la manette, de -1 à 1 ; `null` : pas encore connue.
-->
<script lang="ts">
  import { tx } from '$cristal/texts'

  let { name, at, zone = 0, drifts = false, done = null, held = false }: { name: string; at: [number, number] | null; zone?: number; drifts?: boolean; done?: number | null; held?: boolean } = $props()
  const f = (k: string, v = {}) => tx('games', `stickFix.${k}`, v)
  const x = $derived(at?.[0] ?? 0)
  const y = $derived(at?.[1] ?? 0)
  const r = $derived(Math.hypot(x, y))
  const z = $derived(zone / 100)
  /** Ce que reçoit le jeu : le centre dans le cercle, puis toute la course au-delà. */
  const k = $derived(r <= z ? 0 : r >= 1 || !z ? 1 : (r - z) / (1 - z) / r)
  const calm = $derived(z > 0 && k === 0 && r > 0.02)
  const quarter = $derived(Math.round((((Math.atan2(y, x) / Math.PI) * 2) + 4) % 4) % 4)
  const label = $derived(at && r >= 0.02 ? f('fromTheCentre', { s: name, x: Math.round(r * 100), d: f(`dir.${quarter}`) }) : f('centred', { s: name }))
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const ring = $derived(done === null ? null : reduced.matches ? Math.floor(done * 4) / 4 : done)
  const n = (v: number) => (v * 100).toFixed(2)
</script>

<svg viewBox="-106 -106 212 212" role="img" aria-label={label}>
  <circle class="ground" r="100" />
  <path class="cross" d="M-100 0H100M0-100V100" />
  {#if z}<circle class="zone" r={n(z)} />{/if}
  {#if held}<path class="trace" d="M-8 4C10-22 34-8 22 14S52 34 30 22" />{/if}
  {#if calm}<circle class="shade" cx={n(x)} cy={n(y)} r="5" />{/if}
  {#if drifts}<circle class="halo" cx={n(x)} cy={n(y)} r="10" />{/if}
  {#if at}<circle class="dot" class:drifts cx={n(x * k)} cy={n(y * k)} r="5" />{/if}
  {#if ring !== null}<circle class="ring" r="100" pathLength="100" stroke-dasharray="{(ring * 100).toFixed(1)} 100" />{/if}
</svg>

<style>
  svg {
    display: block;
    width: 172px;
    height: 172px;
    overflow: visible;
  }
  .ground {
    fill: var(--kn-band);
    stroke: var(--kn-line-strong);
    stroke-width: 1.4;
  }
  :global([data-theme='dark']) .ground {
    fill: var(--kn-surface);
  }
  .cross {
    fill: none;
    stroke: var(--kn-line-strong);
    stroke-width: 0.8;
  }
  .zone {
    fill: color-mix(in srgb, var(--kn-accent) 17%, transparent);
    stroke: var(--kn-accent);
    stroke-width: 1.6;
  }
  .dot {
    fill: var(--kn-text);
  }
  .dot.drifts {
    fill: var(--kn-warn);
  }
  .halo {
    fill: none;
    stroke: var(--kn-warn);
    stroke-width: 1.4;
  }
  .shade {
    fill: none;
    stroke: var(--kn-muted);
    stroke-width: 1.2;
    stroke-dasharray: 2 2.4;
  }
  .ring {
    fill: none;
    stroke: var(--kn-accent);
    stroke-width: 4;
    transform: rotate(-90deg);
  }
  .trace {
    fill: none;
    stroke: var(--kn-warn);
    stroke-width: 1.2;
    opacity: 0.55;
  }
  @media (forced-colors: active) {
    .ground,
    .cross {
      fill: none;
      stroke: CanvasText;
    }
    .zone,
    .ring {
      stroke: Highlight;
    }
    .dot,
    .dot.drifts {
      fill: CanvasText;
    }
  }
</style>
