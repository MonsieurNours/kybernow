<!-- Une mesure par seconde sur trente secondes, la dernière à droite ; survolée, elle dit sa valeur. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import type { Curve } from './facts'

  let { curve }: { curve: Curve } = $props()
  const W = 300
  const H = 60
  const known = $derived(curve.values.filter((v): v is number => v !== null))
  const top = $derived(Math.max(...known, curve.guide) * 1.18 || 1)
  const y = (v: number) => H - (v / top) * H
  const last = $derived(curve.values.length - 1)
  /** La courbe part de la première mesure : rien avant elle. */
  const path = $derived(
    curve.values
      .map((v, i) => (v === null ? null : `${((i * W) / last).toFixed(1)} ${y(v).toFixed(1)}`))
      .filter((p) => p !== null)
      .join('L'),
  )
  const start = $derived((curve.values.findIndex((v) => v !== null) * W) / last)
  const now = $derived(curve.values[last] ?? null)
  const mean = $derived(known.length ? known.reduce((a, b) => a + b, 0) / known.length : 0)
  let at: number | null = $state(null)

  function over(e: PointerEvent & { currentTarget: HTMLElement }) {
    const r = e.currentTarget.getBoundingClientRect()
    const i = Math.round(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * last)
    at = curve.values[i] === null ? null : i
  }
</script>

<div class="ks-gph">
  <p><b>{curve.name}</b><small>{tx('session', 'statistics.last30Seconds')}</small><span class="ks-m">{now === null ? '–' : curve.text(now)}</span></p>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ks-tr2" onpointermove={over} onpointerleave={() => (at = null)}>
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
      {#if known.length > 1}<path class="aire" d="M{path}L{W} {H}L{start} {H}Z" />{/if}
      <path class="ref" d="M0 {y(curve.guide)}H{W}" />
      {#if known.length > 1}<path class="tra" d="M{path}" />{/if}
    </svg>
    <em class:bas={curve.crosses && known.length > 0 && Math.abs(mean / curve.guide - 1.05) < 0.3} style:top="{(y(curve.guide) / H) * 100}%">{curve.guideName}</em>
    {#if now !== null}<i class="pt" style:top="{(y(now) / H) * 100}%"></i>{/if}
    {#if at !== null}
      <i class="cur" style:left="{(at / last) * 100}%"></i>
      <span class="bul" class:g={at > last * 0.6} style:left="{(at / last) * 100}%">{curve.text(curve.values[at]!)} · {tx('session', 'statistics.sAgo', { n: last - at })}</span>
    {/if}
  </div>
</div>
