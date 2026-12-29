<!--
  La barre de session : l'ordinateur et son état à gauche de la couture, vos commandes à droite
  (docs/refonte-0.90/SESSION.md). En colonne (`column`), la même chose à côté du bouton flottant.
-->
<script lang="ts">
  import Mark from '../lib/Mark.svelte'
  import { tx } from '../lib/texts.svelte'
  import type { Asks, BarFacts, Flip, Panel } from './facts'
  import Ic from './Ic.svelte'
  import Stele from './Stele.svelte'

  let {
    facts: b,
    column,
    panel,
    onpanel,
    ask,
    refuse,
  }: { facts: BarFacts; column: boolean; panel: Panel | null; onpanel: (p: Panel) => void; ask: Asks; refuse: (why: string) => void } = $props()
  const s = (k: string) => tx('session', k)
  const state = $derived(s(b.link === 'ok' ? 'state.smooth' : b.link === 'weak' ? 'state.weakNetwork' : 'state.reconnecting'))
  const linkClass = $derived(b.link === 'ok' ? 'ok' : b.link === 'weak' ? 'faible' : 'coupe')
  /** Un invité et un ami n'ont pas d'autre écran à choisir ici ; une console non plus. */
  const fixed = $derived(b.role !== 'host' || !!b.fixed)
  const leave = () => (b.asks ? onpanel('leave') : ask({ do: 'leave' }))
</script>

{#snippet computer()}
  <button type="button" class="ks-b ks-ordi" data-pan="computer" aria-expanded={panel === 'computer'} aria-disabled={fixed ? 'true' : undefined} onclick={() => !fixed && onpanel('computer')}>
    {#if b.tint === 'rubis'}<Stele class="ks-ste" />{:else}<Mark class="sym" tint={b.tint} />{/if}<span class="ks-2"><b>{b.title}</b><small>{b.under}</small></span>
  </button>
{/snippet}
{#snippet health()}
  <button type="button" class="ks-b ks-etat" data-pan="stats" aria-expanded={panel === 'stats'} aria-label="{s('group.statistics')}, {state}" onclick={() => onpanel('stats')}>
    <i class="ks-lien {linkClass}"></i><span class="ks-2"><b>{state}</b><small class="ks-m">{b.latency}</small></span>
  </button>
{/snippet}
{#snippet group(id: Panel, cls: string, icon: string, name: string, text: string, alert = false)}
  <button type="button" class="ks-b g-{cls}" data-pan={id} aria-expanded={panel === id} onclick={() => onpanel(id)}><Ic name={icon} /><span class="ks-2"><b>{name}</b><small class:vif={alert}>{text}</small></span></button>
{/snippet}
{#snippet groups()}
  {@render group('picture', 'image', 'image', s('group.picture'), b.picture)}
  {@render group('sound', 'son', b.muted ? 'muet' : 'son', s('group.sound'), b.sound)}
  {#if b.controls !== undefined}{@render group('controls', 'commandes', 'commandes', s('group.controls'), b.controls)}{/if}
  {#if b.share}{@render group('share', 'partage', 'partage', s('group.share'), b.share.state, b.share.alert)}{/if}
{/snippet}
{#snippet recording()}
  {#if b.recording}
    {@const locked = b.recording.locked}
    <button type="button" class="ks-rec" aria-disabled={locked ? 'true' : undefined} aria-label={s(locked ? 'recording.recording' : 'recording.stopRecording')} title={locked ?? s('recording.stopRecording')} onclick={() => !locked && ask({ do: 'record' })}
      ><Ic name="rond" /><span class="ks-m">{b.recording.time}</span></button
    >
  {/if}
{/snippet}
{#snippet flip(f: Flip, icon: string, name: string, cls: string, act: () => void)}
  <button type="button" class="ks-i {cls}" class:on={f.on} aria-pressed={f.on} aria-disabled={f.why ? 'true' : undefined} aria-label={name} title={name} onclick={() => (f.why ? refuse(f.why) : act())}><Ic name={icon} /></button>
{/snippet}
{#snippet quick()}
  {#if b.mic}{@const f = b.mic}{@render flip(f, f.on ? 'micro' : 'microno', s(f.on ? 'micro.microphoneSentToTheComputer' : 'micro.microphoneOff'), '', () => ask({ do: 'mic', on: !f.on }))}{/if}
  {#if b.camera}{@const f = b.camera}{@render flip(f, f.on ? 'cam' : 'camno', s(f.on ? 'camera.turnOffCamera' : 'camera.turnOnCamera'), 'cam', () => ask({ do: 'camera', on: !f.on }))}{/if}
  {#if b.capture !== undefined}{@render flip({ on: b.capture }, 'souris', s(b.capture ? 'playstation.releaseTheMouse' : 'playstation.captureTheMouse'), '', () => ask({ do: 'capture' }))}{/if}
  <button type="button" class="ks-i" aria-label={s('common.fullScreen')} title={s('common.fullScreen')} onclick={() => ask({ do: 'fullscreen' })}><Ic name="plein" /></button>
  {#if b.rest}<button type="button" class="ks-i" aria-label={s('playstation.putTheConsoleInRest')} title={s('playstation.putTheConsoleInRest')} onclick={() => ask({ do: 'rest' })}><Ic name="lune" /></button>{/if}
{/snippet}
{#snippet end()}
  <button type="button" class="ks-b ks-fin" data-pan="leave" aria-haspopup={b.asks ? 'dialog' : undefined} aria-label={b.leave} title={b.leave} onclick={leave}><Ic name="fin" /><b>{b.leave}</b></button>
{/snippet}

{#if column}
  <div class="ks-t1">{@render computer()}{@render health()}</div>
  {@render groups()}
  <div class="ks-t3">{@render recording()}{@render quick()}</div>
  {@render end()}
{:else}
  <div class="ks-g">{@render computer()}{@render health()}</div>
  <i class="ks-couture {linkClass}" aria-hidden="true"></i>
  <div class="ks-d">{@render groups()}{@render recording()}<i class="ks-tr"></i>{@render quick()}{@render end()}</div>
{/if}
