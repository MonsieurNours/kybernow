<!-- L'ordinateur : ses écrans, continuer ailleurs, les autres ordinateurs, ses réglages. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import BlockThumb from '../lib/BlockThumb.svelte'
  import { tx } from '../lib/texts.svelte'
  import { marker } from '../../../brand/v3/produits/web/mouvement.js'
  import Btn from './Btn.svelte'
  import type { Asks, ComputerFacts, Device, SubPage } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Ic from './Ic.svelte'
  import { turn } from './received'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'

  let {
    name,
    facts,
    sub,
    onsub,
    ask,
    onclose,
  }: { name: string; facts: ComputerFacts; sub: SubPage | null; onsub: (p: SubPage | null) => void; ask: Asks; onclose: () => void } = $props()
  const s = (k: string, p?: Record<string, string>) => tx('session', k, p)

  let screens: HTMLElement | undefined = $state()
  $effect(() => {
    void facts.shown
    void facts.extra?.side
    const seen = new ResizeObserver(() => {
      const el = screens?.querySelector<HTMLElement>('[aria-checked=true]')
      if (screens && el?.offsetWidth) marker(screens, el)
    })
    if (screens) seen.observe(screens)
    return () => seen.disconnect()
  })
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d) return
    e.preventDefault()
    e.stopPropagation()
    const n = facts.displays.length
    const i = (facts.displays.findIndex((x) => x.id === facts.shown) + d + n) % n
    screens?.querySelectorAll<HTMLElement>('[role=radio]')[i]?.focus()
    ask({ do: 'display', value: facts.displays[i].id })
  }

  // « Demande envoyée » remplace la liste des appareils au même endroit.
  let page: HTMLElement | undefined = $state()
  const waits = $derived(sub === 'display' ? facts.extra?.waiting : facts.elsewhere?.waiting)
  let shown: Device | undefined = $state(untrack(() => waits))
  $effect(() => {
    const next = waits
    untrack(() => {
      if (next?.id === shown?.id) return
      turn(page, () => (shown = next), next ? 1 : -1)
      page?.querySelector<HTMLElement>('button')?.focus({ preventScroll: true })
    })
  })
</script>

{#snippet devices(list: Device[], pick: (id: string) => void)}
  <h3>{s('addDisplay.whichDevice')}</h3>
  <ul class="ks-apps">{#each list as d (d.id)}<li><button type="button" disabled={!!d.busy} onclick={() => pick(d.id)}><Ic name={d.icon} /><b>{d.name}</b>{#if d.busy}<small class="ks-m">{d.busy}</small>{:else}<Ic name="suite" class="ks-chv" />{/if}</button></li>{/each}</ul>
{/snippet}
{#snippet waiting(d: Device, cancel: () => void)}
  <div class="ks-att" role="status"><Ic name={d.icon} /><b>{s('addDisplay.requestSentTo', { n: d.name })}</b><p>{s('addDisplay.acceptItOnThatDevice')}</p><Btn label={s('addDisplay.cancel')} onclick={cancel} /></div>
{/snippet}

{#if sub === 'display' && facts.extra}
  <Head title={s('displays.addADisplay')} {onclose} onback={() => onsub(null)} />
  <div class="ks-corps">
    <div class="ks-pg" bind:this={page}>
      {#if shown}{@render waiting(shown, () => ask({ do: 'extra-cancel' }))}{:else}
        <p class="ks-intro">{s('addDisplay.anotherDeviceBecomesADisplay', { n: name })}</p>
        {@render devices(facts.extra.devices, (value) => ask({ do: 'extra-device', value }))}
      {/if}
    </div>
  </div>
{:else if sub === 'elsewhere' && facts.elsewhere}
  {@const e = facts.elsewhere}
  <Head title={s('continueOn.continueOn')} {onclose} onback={() => onsub(null)} />
  <div class="ks-corps">
    <div class="ks-pg" bind:this={page}>
      {#if shown}{@render waiting(shown, () => ask({ do: 'elsewhere-cancel' }))}{:else}
        {#if e.help}<p class="ks-intro">{e.help}</p>{/if}
        {#if e.what}<Row title={s('common.whatMoves')} class="haut2">
          <Seg
            label={s('common.whatMoves')}
            options={[{ value: 'all', label: s('continueWhat.theWholeSession') }, { value: 'window', label: s('continueWhat.oneWindow') }]}
            value={e.what}
            onpick={(value) => ask({ do: 'elsewhere-what', value: value as 'all' | 'window' })}
          />
        </Row>
        <Fold open={e.what === 'window'}><Row title={s('common.window')} class="haut2"><Seg label={s('common.window')} options={e.windows} value={e.window} onpick={(value) => ask({ do: 'window', value })} /></Row></Fold>{/if}
        {#if !e.devices.length && e.nobody}<p class="ks-intro" role="status">{e.nobody}</p>{:else}{@render devices(e.devices, (value) => ask({ do: 'elsewhere-device', value }))}{/if}
      {/if}
    </div>
  </div>
{:else}
  <Head title={name} {onclose} />
  <div class="ks-corps">
    {#if facts.displays.length}
      <h3>{s('displays.displayShown')}</h3>
      <div class="ks-ecr" bind:this={screens}>
        {#if facts.extra?.added && facts.extra.side === 'left'}<span class="ks-aj"><Ic name={facts.extra.added.icon} /><b>{facts.extra.added.name}</b></span>{/if}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div role="radiogroup" aria-label={s('displays.displayShown')} onkeydown={key}>
          {#each facts.displays as d, i (d.id)}
            <button type="button" role="radio" class={i ? 'e2' : 'e1'} aria-checked={facts.shown === d.id} tabindex={facts.shown === d.id ? 0 : -1} onclick={() => ask({ do: 'display', value: d.id })}><b>{d.name}</b><small class="ks-m">{d.size}</small></button>
          {/each}
        </div>
        {#if facts.extra?.added && facts.extra.side === 'right'}<span class="ks-aj"><Ic name={facts.extra.added.icon} /><b>{facts.extra.added.name}</b></span>{/if}
        {#if facts.extra && !facts.extra.added}<button type="button" class="ks-plus" data-to="display" onclick={() => onsub('display')}><Ic name="plus" /><span>{s('displays.addADisplay')}</span></button>{/if}
      </div>
    {/if}
    {#if facts.extra}
      {@const extra = facts.extra}
      <Fold open={!!extra.added}>
        <Row title={s('common.itsPlace')}>
          <div class="ks-cc">
            <Seg label={s('common.itsPlace')} options={[{ value: 'left', label: s('side.left') }, { value: 'right', label: s('side.right') }]} value={extra.side} onpick={(value) => ask({ do: 'extra-side', value: value as 'left' | 'right' })} />
            <Btn label={s('displays.remove')} onclick={() => ask({ do: 'extra-remove' })} />
          </div>
        </Row>
      </Fold>
    {/if}
    {#each facts.offers as o (o.id)}<div class="ks-pied"><Btn label={o.label} onclick={() => ask({ do: 'offer', value: o.id })} /></div>{/each}
    {#if facts.elsewhere}
      {@const sent = facts.elsewhere.sent}
      <Fold open={!!sent}>{#if sent}<Row title={sent.window} help={s('continueOn.on', { n: sent.device })}><Btn label={s('continueOn.bringBackHere')} onclick={() => ask({ do: 'window-back' })} /></Row>{/if}</Fold>
      <Row title={s('continueOn.continueOn')} help={facts.elsewhere.help ?? s('continueOn.yourSessionOrJustOne')}>
        <button type="button" class="ks-bt" data-to="elsewhere" onclick={() => onsub('elsewhere')}><span>{s('continueOn.choose')}</span></button>
      </Row>
    {/if}
    {#if facts.others.length}
      <h3>{s('displays.yourOtherComputers')}</h3>
      <ul class="ks-ords">
        {#each facts.others as o (o.id)}
          <li><BlockThumb class="pb" tint={o.tint} off={!o.alive} /><div><b>{o.name}</b><small>{o.state}</small></div>{#if o.action}<Btn label={o.action} onclick={() => ask({ do: 'other', value: o.id })} />{/if}</li>
        {/each}
      </ul>
      {#if facts.refusal}<p class="ks-note av" role="alert">{facts.refusal}</p>{/if}
      {#if facts.full}<p class="ks-note">{s('displays.fourComputersAtMostAt')}</p>{/if}
    {/if}
    {#if facts.settings}<div class="ks-pied"><Btn class="nu" icon="reglages" label={s('displays.yourComputer')} onclick={() => ask({ do: 'computer-settings' })} /></div>{/if}
  </div>
{/if}
