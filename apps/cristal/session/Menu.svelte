<!-- Le tiroir au toucher, sa première page : l'ordinateur et son état, les bascules d'un coup, les groupes, partir. -->
<script lang="ts">
  import Mark from '../lib/Mark.svelte'
  import { tx } from '../lib/texts.svelte'
  import Btn from './Btn.svelte'
  import type { Asks, BarFacts, Flip, Panel } from './facts'
  import Ic from './Ic.svelte'

  let { facts: b, onpanel, onclose, ask, refuse }: { facts: BarFacts; onpanel: (p: Panel) => void; onclose: () => void; ask: Asks; refuse: (why: string) => void } = $props()
  const s = (k: string) => tx('session', k)
  const state = $derived(s(b.link === 'ok' ? 'state.smooth' : b.link === 'weak' ? 'state.weakNetwork' : 'state.reconnecting'))
  const fixed = $derived(b.role !== 'host' || !!b.fixed)
  const groups = $derived([
    { id: 'picture' as Panel, icon: 'image', name: s('group.picture'), text: b.picture, alert: false },
    { id: 'sound' as Panel, icon: b.muted ? 'muet' : 'son', name: s('group.sound'), text: b.sound, alert: false },
    ...(b.controls !== undefined ? [{ id: 'controls' as Panel, icon: 'commandes', name: s('group.controls'), text: b.controls, alert: false }] : []),
    ...(b.share ? [{ id: 'share' as Panel, icon: 'partage', name: s('group.share'), text: b.share.state, alert: b.share.alert }] : []),
  ])
  const leave = () => (b.asks ? onpanel('leave') : ask({ do: 'leave' }))
</script>

{#snippet quick(f: Flip, icon: string, name: string, act: () => void)}
  <button type="button" class="ks-q" class:on={f.on} aria-pressed={f.on} aria-disabled={f.why ? 'true' : undefined} onclick={() => (f.why ? refuse(f.why) : act())}><Ic name={icon} /><span>{name}</span></button>
{/snippet}

<div class="ks-t1">
  <button type="button" class="ks-b ks-ordi" data-pan="computer" aria-disabled={fixed ? 'true' : undefined} onclick={() => !fixed && onpanel('computer')}><Mark class="sym" tint={b.tint === 'rubis' ? 'spectre' : b.tint} /><span class="ks-2"><b>{b.title}</b><small>{b.under}</small></span></button>
  <button type="button" class="ks-b ks-etat" data-pan="stats" aria-label="{s('group.statistics')}, {state}" onclick={() => onpanel('stats')}><i class="ks-lien {b.link === 'ok' ? 'ok' : b.link === 'weak' ? 'faible' : 'coupe'}"></i><span class="ks-2"><b>{state}</b><small class="ks-m">{b.latency}</small></span></button>
  <button type="button" class="ks-x" aria-label={s('common.close')} onclick={onclose}><Ic name="non" /></button>
</div>
<div class="ks-t2">
  {#if b.keyboard}{@const f = b.keyboard}{@render quick(f, 'clavier', s('common.keyboard'), () => ask({ do: 'keyboard', on: !f.on }))}{/if}
  {#if b.pad}{@const f = b.pad}{@render quick(f, 'pad', s('common.controller'), () => ask({ do: 'pad', on: !f.on }))}{/if}
  {#if b.mic}{@const f = b.mic}{@render quick(f, f.on ? 'micro' : 'microno', s('common.microphone'), () => ask({ do: 'mic', on: !f.on }))}{/if}
  {#if b.camera}{@const f = b.camera}{@render quick(f, f.on ? 'cam' : 'camno', s('common.camera'), () => ask({ do: 'camera', on: !f.on }))}{/if}
</div>
<div class="ks-t4">
  {#each groups as g (g.id)}<button type="button" class="ks-b" data-pan={g.id} onclick={() => onpanel(g.id)}><Ic name={g.icon} /><span class="ks-2"><b>{g.name}</b><small class:vif={g.alert}>{g.text}</small></span></button>{/each}
</div>
<div class="ks-t5">
  {#if b.recording}
    {@const locked = b.recording.locked}
    <button type="button" class="ks-rec" aria-disabled={locked ? 'true' : undefined} aria-label={s(locked ? 'recording.recording' : 'recording.stopRecording')} onclick={() => (locked ? refuse(locked) : ask({ do: 'record' }))}><Ic name="rond" /><span class="ks-m">{b.recording.time}</span></button>
  {/if}
  {#if b.role === 'friend'}<Btn icon="cle" label={s('leave.giveBackTheComputer')} onclick={() => onpanel('leave')} />{/if}
  <button type="button" class="ks-b ks-fin" data-pan="leave" onclick={leave}><Ic name="fin" /><b>{b.leave}</b></button>
</div>
