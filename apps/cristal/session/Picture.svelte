<!-- « Image et qualité » : le profil et ce que l'on reçoit, puis ce qui s'applique tout de suite, puis ce qui relance l'image. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import Btn from './Btn.svelte'
  import Effect from './Effect.svelte'
  import type { Asks, PictureFacts, ProfileName } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Ic from './Ic.svelte'
  import Range from './Range.svelte'
  import Received from './Received.svelte'
  import { toMbps, toPlace } from './received'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'
  import Sharpness from './Sharpness.svelte'
  import Switch from './Switch.svelte'

  let { facts, narrow, ask, refuse, onclose }: { facts: PictureFacts; narrow: boolean; ask: Asks; refuse: (why: string) => void; onclose: () => void } = $props()

  const PROFILES: { value: ProfileName; icon: string }[] = [
    { value: 'game', icon: 'pad' },
    { value: 'desktop', icon: 'bureau' },
    { value: 'max', icon: 'max' },
    { value: 'auto', icon: 'auto' },
  ]
  const shown = $derived(PROFILES.filter((p) => !facts.profiles || facts.profiles.includes(p.value)))
  const profiles = $derived(shown.map((p) => ({ value: p.value, label: tx('session', `profile.${p.value}`) })))
  const at = $derived(PROFILES.findIndex((p) => p.value === facts.profile))
  const from = $derived(at < 0 ? '' : tx('session', `profile.${PROFILES[at].value}`))
  const phrase = (i: number) => tx('settings', `profils.phrases.${i}`)
  const set = (k: string) => tx('settings', `setting.${k}.label`)

  let held: number | null = $state(null)
  const mbps = $derived(held ?? facts.bitrate.mbps)
  const place = $derived(toPlace(mbps, facts.bitrate.max))
  const auto = $derived(facts.bitrate.auto && held === null)
</script>

{#snippet line()}<Received parts={facts.received} restarting={facts.restarting} line />{/snippet}

{#snippet choose()}
  <Seg
    class="ks-profils"
    label={tx('session', 'common.profile')}
    options={profiles}
    value={facts.changed ? null : facts.profile}
    onpick={(value) => ask({ do: 'profile', value })}
    markClass={(o) => (facts.changed && o.value === facts.profile ? 'base' : '')}
  >
    {#snippet item(o, i)}<Ic name={shown[i].icon} /><span><b>{o.label}</b><small>{phrase(PROFILES.indexOf(shown[i]))}</small></span>{/snippet}
  </Seg>
  <Fold open={facts.changed > 0}>
    <p class="ks-perso">
      <span><b>{tx('session', 'profile.custom')}</b>{#if from}{' '}{tx('settings', 'profils.depuis', { p: from })}, {tx('settings', facts.changed > 1 ? 'profils.ecart' : 'profils.ecart1', { x: facts.changed })}{/if}</span>
      {#if from}<Btn class="nu" icon="retour" label={tx('settings', 'profils.revenir', { p: from })} onclick={() => ask({ do: 'back-to-profile' })} />{/if}
    </p>
  </Fold>
  {#if narrow && !facts.changed && at >= 0}<p class="ks-dit">{phrase(at)}</p>{/if}
{/snippet}

{#snippet settings()}
  <Effect icon="vite" title={tx('session', 'effet.appliesRightAway')} />
  <div class="ks-l ks-ld">
    <div><b>{set('debit')}</b><p>{auto ? tx('settings', 'debit.choisi', { p: from }) : tx('settings', 'debit.main')}</p></div>
    <div class="ks-deb">
      <button type="button" class="ks-pil" aria-pressed={auto} onclick={() => ask({ do: 'bitrate-auto' })}>{tx('session', 'debit.auto')}</button>
      <Range
        label={set('debit')}
        min={0}
        max={1000}
        step={1}
        value={place}
        part={place / 10}
        text={tx('session', 'common.mbitS', { n: mbps })}
        onslide={(v) => (held = toMbps(v, facts.bitrate.max))}
        ondone={(v) => (ask({ do: 'bitrate', value: toMbps(v, facts.bitrate.max) }), (held = null))}
      />
      <output class="ks-m">{tx('session', 'common.mbitS', { n: mbps })}</output>
    </div>
  </div>
  {#if facts.adaptive}<Switch title={set('adaptatif')} flip={facts.adaptive} onflip={(on) => ask({ do: 'adaptive', on })} />{/if}
  {#if facts.upscale}
    <Switch title={set('agrandir')} flip={facts.upscale} onflip={(on) => ask({ do: 'upscale', on })} />
    <Fold open={facts.upscale.on}><Sharpness value={facts.upscale.sharpness} onpick={(value) => ask({ do: 'sharpness', value })} /></Fold>
  {/if}
  <Effect icon="relance" title={tx('session', 'effet.restartsThePictureBriefly')} />
  <Row title={set('codec')} help={facts.format.help} class="haut2 {facts.format.warn ? 'averti' : ''}">
    <Seg label={set('codec')} options={facts.format.options} value={facts.format.value} onpick={(value) => ask({ do: 'format', value })} {refuse} />
  </Row>
  {#if facts.colours}
    <Row title={set('couleurs')} help={facts.colours.help} class="haut2">
      <Seg label={set('couleurs')} options={facts.colours.options} value={facts.colours.value} onpick={(value) => ask({ do: 'colours', value })} {refuse} />
    </Row>
  {/if}
  {#if facts.size}
    <Row title={set('def')} help={facts.size.help}>
      <Seg label={set('def')} options={facts.size.options} value={facts.size.value} onpick={(value) => ask({ do: 'size', value })} {refuse} />
      {#if facts.custom}
        {@const custom = facts.custom}
        <Fold open><Seg label={set('def')} options={custom.options} value={custom.value} onpick={(value) => ask({ do: 'custom', value })} /></Fold>
      {/if}
      {#if facts.fit}<Btn icon="image" label={facts.fit} onclick={() => ask({ do: 'fit' })} />{/if}
    </Row>
  {/if}
  {#if facts.pace}
    <Row title={set('hz')}>
      <Seg label={set('hz')} options={facts.pace.options} value={facts.pace.value} onpick={(value) => ask({ do: 'pace', value })} {refuse} />
    </Row>
  {/if}
  {#if facts.displays}
    <Row title={set('vus')}><Seg label={set('vus')} options={facts.displays.options} value={facts.displays.value} onpick={(value) => ask({ do: 'displays', value })} /></Row>
  {/if}
  <Btn class="nu" icon="reglages" label={tx('session', 'common.allSettings')} onclick={() => ask({ do: 'all-settings' })} />
{/snippet}

<Head title={tx('session', 'panel.pictureAndQuality')} {onclose} line={narrow ? line : undefined} />
{#if narrow}
  <div class="ks-corps img cp">{@render choose()}{@render settings()}</div>
{:else}
  <div class="ks-corps deux img">
    <div class="ks-a">{@render choose()}<Received parts={facts.received} restarting={facts.restarting} /></div>
    <div class="ks-z">{@render settings()}</div>
  </div>
{/if}
