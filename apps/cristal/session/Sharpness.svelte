<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import Range from './Range.svelte'

  let { value, onpick, label = tx('settings', 'setting.nettete.label'), step = 5 }: { value: number; onpick: (v: number) => void; label?: string; step?: number } = $props()
  let held: number | null = $state(null)
  const now = $derived(held ?? value)
  const text = $derived(tx('session', 'common.pct', { n: now }))
</script>

<div class="ks-l ks-ld">
  <div><b>{label}</b></div>
  <div class="ks-deb"><Range {label} min={0} max={100} {step} value={now} {text} part={now} onslide={(v) => (held = v)} ondone={(v) => ((held = null), onpick(v))} /><output class="ks-m">{text}</output></div>
</div>
