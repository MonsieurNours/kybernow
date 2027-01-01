<!--
  « Manettes » (docs/manettes.md) : chaque manette de ce PC, en direct. Un stick qui bouge tout seul se voit, se mesure en
  deux secondes et se corrige. Le cœur décide (`src/ui/sticks.rs`) ; ici, rien n'est calculé.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button } from '$cristal'
  import { lang, load, tx } from '$cristal/texts'
  import { Settled } from '../journey/settled'
  import { invoke, listen, type SticksView } from '../lib/api'
  import LivePad from './LivePad.svelte'
  import { page } from './page.svelte'
  import StickDial from './StickDial.svelte'

  type Side = 'left' | 'right'
  const SIDES = ['left', 'right'] as const
  const f = (k: string, v = {}) => tx('games', `stickFix.${k}`, v)
  const c = (k: string, v = {}) => tx('games', `controllers.${k}`, v)
  let view = $state.raw<SticksView | null>(null)
  let ready = $state(false)
  /** Le stick que l'on mesure, celui qu'on a trouvé usé, celui dont le cercle vient de grandir. */
  let measuring = $state<Side | null>(null)
  let worn = $state<Side | null>(null)
  let grew = $state<Side | null>(null)
  /** Le stick que l'on règle à la barre : elle reste, même à zéro sur un stick qui dérive. */
  let sliding = $state<Side | null>(null)
  /** Le stick où est le focus : le cœur ne fait grandir que son cercle. */
  let focused: Side | null = null
  let box: HTMLElement | undefined = $state()
  let last: Side = 'left'

  // Le chargement change ce que `lang` et les textes lisent : suivi, il se relancerait sans fin.
  onMount(() => void load(['games'], lang()).then(() => (ready = true)))
  onMount(() => {
    const page = crypto.getRandomValues(new Uint32Array(1))[0]
    let round = 0
    const off = listen<SticksView>('sticks', (v) => {
      // L'app est passée derrière, ou la manette a changé : la mesure est oubliée.
      if (v.round !== round) {
        round = v.round
        measuring = worn = grew = sliding = null
        if (focused) adjust(focused)
      }
      if (v.measure === 'worn') worn = measuring
      if (v.measure === 'zone' || v.measure === 'worn') measuring = null
      if (v.grew) grew = v.grew
      view = v
    })
    void off.then(() => invoke('sticks_open', { page }))
    return () => void (off.then((o) => o()), invoke('sticks_close', { page }))
  })

  const pad = $derived(view?.pads.find((p) => p.id === view!.pad) ?? null)
  const name = (s: Side) => c(s === 'left' ? 'leftStick' : 'rightStick')
  const at = (i: number): [number, number] | null => (view?.ready ? [view.sticks[i * 2], view.sticks[i * 2 + 1]] : null)
  const percent = (n: number) => (lang() === 'fr' ? `${n}\u00a0%` : `${n}%`)

  // La page change d'elle-même sous un clic déjà parti : rien pendant une demi-seconde, la barre comprise.
  const settled = new Settled()
  const shape = $derived(`${view?.pads.map((p) => p.id)} ${view?.pad} ${view?.drifts} ${measuring} ${worn} ${grew}`)
  $effect.pre(() => settled.watch(shape))
  // La commande utilisée n'est plus là : le focus va à sa voisine.
  $effect(() => {
    void [shape, view?.zones.join()]
    void tick().then(() => {
      if (document.activeElement === document.body) box?.querySelector<HTMLElement>(`[data-side=${last}] .acts button`)?.focus({ preventScroll: true })
    })
  })

  function adjust(s: Side | null) {
    focused = s
    void invoke('sticks_adjust', { part: s })
  }
  function measure(s: Side) {
    measuring = s
    worn = grew = sliding = null
    void invoke('sticks_measure', { part: s })
  }
  function cancel() {
    measuring = null
    void invoke('sticks_cancel')
  }
  function set(s: Side, zone: number, done: boolean) {
    grew = null
    void invoke('sticks_set', { id: view!.pad, part: s, zone, done })
  }
  function slide(s: Side, e: Event & { currentTarget: HTMLInputElement }, done: boolean) {
    const zone = Number(e.currentTarget.value)
    // Déjà en train de glisser : la page qui change autour n'arrête pas le geste.
    let taken = sliding === s
    if (taken) set(s, zone, done)
    else settled.pick(() => ((taken = true), (sliding = s), set(s, zone, done)))()
    if (!taken) e.currentTarget.value = String(view!.zones[s === 'left' ? 0 : 1])
  }
  function choose(e: KeyboardEvent) {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!d || !view) return
    e.preventDefault()
    const n = (view.pads.findIndex((p) => p.id === view!.pad) + d + view.pads.length) % view.pads.length
    void invoke('sticks_pick', { id: view.pads[n].id })
    ;(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('button')[n]?.focus({ preventScroll: true })
  }
</script>

{#if ready && view}
  {#if pad}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="pads" role="radiogroup" aria-label={c('controllers')} onkeydown={choose}>
      {#each view.pads as p, i (p.id)}
        <button type="button" role="radio" aria-checked={p.id === pad.id} tabindex={p.id === pad.id ? 0 : -1} onclick={settled.pick(() => void invoke('sticks_pick', { id: p.id }))}>
          <i>{c('p', { x: i + 1 })}</i><span><b>{p.name || c('yourController')}</b>{#if p.battery !== null}<small>{p.link ? f('battery', { l: p.link, x: p.battery }) : c('battery', { x: p.battery })}</small>{/if}</span>
        </button>
      {/each}
    </div>
    <div class="sticks" bind:this={box}>
      {#each SIDES as s, i (s)}
        {@const me = measuring === s}
        {@const used = worn === s}
        {@const off = !me && !used && view.drifts === s}
        {@const zone = view.zones[i]}
        {@const held = me && view.held}
        <!-- Le cercle de ce stick ne grandit que sous les yeux de qui le règle. -->
        <section data-side={s} onfocusin={() => ((last = s), adjust(s))} onfocusout={(e) => !e.currentTarget.contains(e.relatedTarget as Node | null) && ((sliding = null), adjust(null))}>
          <div class="top">
            <StickDial name={name(s)} at={at(i)} zone={me ? 0 : zone} drifts={off || used} done={me ? view.done : null} {held} />
            <div role="status">
              <h3>{me ? f(held ? 'theStickMovedWhileMeasuring' : 'letGoOfTheSticks') : used ? f('thisStickIsWornOut') : off ? f(i ? 'drifting.theRightStickMovesOn' : 'drifting.theLeftStickMovesOn') : name(s)}</h3>
              <p>
                {#if !view.ready}{f('thisControllerHasntSentAnything')}
                {:else if me}{f(held ? 'putTheControllerDownWithout' : 'putTheControllerDownOne')}
                {:else if used}{f('atRestItStopsToo')}
                {:else if off}{f(i ? 'driftingHelp.nobodyIsTouchingItAndIt' : 'driftingHelp.nobodyIsTouchingItAnd')}
                {:else if grew === s}{f('itSettledALittleFurther')}
                {:else}{f(zone ? 'sous.fixedWhateverMovesInsideThe' : 'itComesBackToThe')}{/if}
              </p>
            </div>
          </div>
          {#if !me && !used && (!off || sliding === s)}
            <div class="size"><b>{f('circleSize')}</b><span>{f('orDeadZone')}</span></div>
            <div class="bar"><input type="range" min="0" max="40" value={zone} disabled={!view.ready} aria-label={f('circleSize')} aria-valuetext={percent(zone)} style:--p="{zone / 0.4}%" oninput={(e) => slide(s, e, false)} onchange={(e) => slide(s, e, true)} /><b class="mono">{percent(zone)}</b></div>
          {/if}
          <div class="acts">
            {#if me}<Button kind="bare" onclick={settled.pick(cancel)}>{tx('games', 'common.cancel')}</Button>
            {:else if off}<Button kind="primary" onclick={settled.pick(() => measure(s))}>{f('fixThisStick')}</Button>
            {:else}
              <Button disabled={!view.ready} onclick={settled.pick(() => measure(s))}>{f(used || zone ? 'measureAgain' : 'measureAnyway')}</Button>
              {#if zone && !used}<Button kind="bare" class="back" onclick={settled.pick(() => set(s, 0, true))}>{f('putItBackAsIt')}</Button>{/if}
            {/if}
          </div>
        </section>
      {/each}
    </div>
    <div class="try">
      <LivePad sony={pad.sony} down={view.down} sticks={view.sticks} triggers={view.triggers} />
      <div>
        <h3>{f('tryTheController')}</h3>
        <p>{c('pressTheButtonLightsUp')}</p>
        <p>{view.one ? f('keptForThisControllerOn', { a: page.here.lemoi }) : f('appliesToAllYourControllers', { n: pad.name, a: page.here.lemoi })} {f('fixesApplyInGamesOn')}</p>
        <Button onclick={() => invoke('sticks_shake', { id: pad.id })}>{c('testRumble')}</Button>
      </div>
    </div>
  {:else}
    <div class="none"><h3>{c('noController')}</h3><p>{c('turnOneOnOrPlug')}</p></div>
  {/if}
{/if}

<style>
  .pads {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-bottom: 22px;
  }
  .pads button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 0 18px 0 12px;
    border-radius: 11px;
    background: var(--kn-surface);
    box-shadow: inset 0 0 0 1px var(--kn-line);
    text-align: left;
  }
  .pads [aria-checked='true'] {
    box-shadow: inset 0 0 0 2px var(--kn-accent);
  }
  .pads b {
    line-height: 1.2;
  }
  .pads small {
    display: block;
    font-size: 14px;
    line-height: 1.25;
    color: var(--kn-muted);
  }
  .pads i {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 8px;
    background: var(--kn-band);
    font: 640 14px var(--kn-font-text);
  }
  .sticks {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 20px 22px 18px;
    border-radius: 14px;
    background: var(--kn-surface);
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  .top {
    display: grid;
    grid-template-columns: 172px minmax(0, 1fr);
    gap: 20px;
    align-items: center;
  }
  h3 {
    font-size: 19px;
    line-height: 1.15;
  }
  p {
    margin-top: 6px;
    font-size: 15px;
    line-height: 1.4;
    color: var(--kn-muted);
  }
  .size {
    display: flex;
    justify-content: space-between;
    margin: 18px 0 4px;
    font-size: 15px;
  }
  .size span {
    color: var(--kn-muted);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 14px;
    font-size: 15px;
  }
  .bar b {
    min-width: 3.2em;
    font-weight: 500;
    text-align: right;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 32px;
    margin: 0;
    appearance: none;
    background: none;
    cursor: pointer;
  }
  input::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--kn-fill) var(--p), var(--kn-line) var(--p));
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    margin-top: -7px;
    border-radius: 50%;
    background: var(--kn-surface);
    box-shadow: 0 0 0 2px var(--kn-accent);
  }
  .acts {
    display: flex;
    gap: 8px;
    min-height: 56px;
    margin-top: auto;
    padding-top: 12px;
  }
  .acts :global(.back) {
    color: var(--kn-accent);
  }
  .try {
    display: flex;
    align-items: center;
    gap: 26px;
    margin-top: 20px;
  }
  .try h3 {
    line-height: 1.06;
  }
  .try p {
    margin-top: 5px;
    line-height: 1.45;
  }
  .try :global(.kn-bt) {
    margin-top: 14px;
  }
  .none {
    padding: 28px 0;
  }
  @media (max-width: 1060px) {
    .sticks {
      grid-template-columns: 1fr;
    }
  }
  @media (forced-colors: active) {
    .pads [aria-checked='true'] {
      outline: 2px solid Highlight;
    }
    section,
    .pads button {
      border: 1px solid CanvasText;
    }
    input::-webkit-slider-thumb {
      border: 2px solid ButtonText;
      forced-color-adjust: none;
    }
  }
</style>
