<!-- « Commandes » : les touches d'abord, puis la souris, le stylet, le mode immersif, le menu et les manettes. -->
<script lang="ts">
  import { getContext } from 'svelte'
  import { tx } from '../lib/texts.svelte'
  import Btn from './Btn.svelte'
  import type { Asks, ConsoleControls, ControlsFacts } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Ic from './Ic.svelte'
  import { reveal } from './received'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'
  import Sharpness from './Sharpness.svelte'
  import Switch from './Switch.svelte'

  let {
    facts,
    game,
    ask,
    refuse,
    onclose,
    onshortcuts,
  }: { facts?: ControlsFacts; game?: ConsoleControls; ask: Asks; refuse: (why: string) => void; onclose: () => void; onshortcuts: () => void } = $props()
  const s = (k: string) => tx('session', k)
  /** Dans le tiroir au toucher, les réglages passent devant les touches. */
  const drawer = !!getContext('ks-drawer')
  let opened: string | null = $state(null)
  let pads: HTMLElement | undefined = $state()

  function show(id: string) {
    opened = opened === id ? null : id
    setTimeout(() => reveal(pads), 290)
  }
</script>

{#snippet keys()}
  <div class="ks-a">
    <div class="ks-tch">
      <h3>{s('common.keys')}</h3>
      <p>{s('touches.sentToTheComputerEven')}</p>
      <div class="ks-gr">{#each facts?.keys ?? [] as k (k.id)}<button type="button" onclick={() => ask({ do: 'key', value: k.id })}><b>{k.name}</b><small>{k.does}</small></button>{/each}</div>
    </div>
  </div>
{/snippet}

<Head title={s('group.controls')} {onclose}>{#if !drawer}<Btn class="nu" icon="aide" label={s('common.shortcuts')} onclick={onshortcuts} />{/if}</Head>
{#if game}
  <div class="ks-corps">
    {#if game.pad}
      <h3>{s('playstation.dualsense')}</h3>
      <Sharpness label={s('common.rumble')} step={10} value={game.rumble} onpick={(value) => ask({ do: 'rumble', value })} />
      <Sharpness label={s('gamepadFeatures.adaptiveTriggers')} step={10} value={game.triggers} onpick={(value) => ask({ do: 'triggers', value })} />
      <p class="ks-note">{s('playstation.hdHapticsGoThroughThe')}</p>
    {:else}
      <p class="ks-intro">{s('playstation.theKeyboardAndMouseStand')}</p>
      <Row title={s('playstation.mouse')} help={s('playstation.capturedItTurnsTheCamera')}><Btn label={s(game.capture ? 'playstation.releaseTheMouse' : 'playstation.captureTheMouse')} onclick={() => ask({ do: 'capture' })} /></Row>
    {/if}
    {#if game.keys}<div class="ks-pied"><Btn icon="clavier" label={s('playstation.setUpTheKeys')} onclick={() => ask({ do: 'console-keys' })} /></div>{/if}
  </div>
{:else if facts}
  <div class="ks-corps deux com">
    {#if !drawer}{@render keys()}{/if}
    <div class="ks-z">
      {#if facts.mouse}
        <Row title={s('common.mouse')} help={s('souris.autoSwitchesToTheGame')} class="haut2"><Seg label={s('common.mouse')} options={facts.mouse.options} value={facts.mouse.value} onpick={(value) => ask({ do: 'mouse', value })} {refuse} /></Row>
      {/if}
      {#if facts.touch}
        <Row title={s('common.touch')} help={facts.touch.help ?? s('toucher.touchpadTheWholeScreenMoves')} class="haut2"><Seg label={s('common.touch')} options={facts.touch.options} value={facts.touch.value} onpick={(value) => ask({ do: 'touch', value })} /></Row>
      {/if}
      {#if facts.autoKeyboard}<Switch title={tx('settings', 'setting.clavauto.label')} flip={facts.autoKeyboard} onflip={(on) => ask({ do: 'auto-keyboard', on })} />{/if}
      {#if facts.screenPad}<Row title={s('common.onScreenController')}><Seg label={s('common.onScreenController')} options={facts.screenPad.options} value={facts.screenPad.value} onpick={(value) => ask({ do: 'screen-pad', value })} /></Row>{/if}
      {#if facts.pen}<Row title={s('common.pen')}><Seg label={s('common.pen')} options={facts.pen.options} value={facts.pen.value} onpick={(value) => ask({ do: 'pen', value })} {refuse} /></Row>{/if}
      {#if facts.haptics}<Switch title={s('common.hapticFeedback')} flip={facts.haptics} onflip={(on) => ask({ do: 'haptics', on })} />{/if}
      {#if facts.controlIsCommand}<Switch title={s('common.ctrlActsAs')} flip={facts.controlIsCommand} onflip={(on) => ask({ do: 'command', on })} />{/if}
      {#if facts.immersive}
        <Row title={s('common.immersiveMode')} help={s('immersif.altTabTheKeyAnd')} class="haut2"><Seg label={s('common.immersiveMode')} options={facts.immersive.options} value={facts.immersive.value} onpick={(value) => ask({ do: 'immersive', value })} /></Row>
      {/if}
      {#if facts.menu}
        <Row title={s('common.sessionMenu')} class="haut2">
          <Seg
            class="ks-mm"
            label={s('common.sessionMenu')}
            options={[{ value: 'bar', label: tx('settings', 'value.menu.0') }, { value: 'button', label: tx('settings', 'value.menu.1') }]}
            value={facts.menu}
            onpick={(value) => ask({ do: 'menu', value: value as 'bar' | 'button' })}
          >
            {#snippet item(o)}
              <svg class="ks-ap" viewBox="0 0 104 62" aria-hidden="true"
                ><path class="e" d="M.5.5h103v61H.5z" /><path class="f" d="M1 61L62 1h41v60z" />{#if o.value === 'bar'}<path class="v" d="M18 1h68v6l-4 4H18z" /><path class="t" d="M39 11L49 1" />{:else}<path
                    class="v"
                    d="M8 8h11v7l-4 4H8z"
                  /><path class="t" d="M9.5 17.5l8-8" /><path class="v d" d="M23 8h25v30l-4 4H23z" />{/if}</svg
              ><span>{o.label}</span>
            {/snippet}
          </Seg>
        </Row>
      {/if}
      {#if facts.clipboard}<Switch title={s('common.sharedClipboard')} flip={facts.clipboard} onflip={(on) => ask({ do: 'clipboard', on })} />{/if}
      {#if facts.pads.length || facts.padsNote}
        <div class="ks-man" bind:this={pads}>
          <h3>{s('common.controllers')}</h3>
          {#if facts.padsNote}<p class="ks-note av">{facts.padsNote}</p>{/if}
          <ul>
            {#each facts.pads as p (p.id)}
              <li>
                <button type="button" class="ks-ml" aria-expanded={opened === p.id} disabled={!p.seen && !p.note} onclick={() => show(p.id)}
                  ><Ic name="pad" /><span><b>{p.name}</b><small>{p.detail}</small></span>{#if p.seen || p.note}<Ic name="bas" class="ks-chv" />{/if}</button
                >
                <Fold open={opened === p.id}>
                  {#if p.note}<p class="ks-dit">{p.note}</p>{/if}
                  {#if p.seen}
                    {@const seen = p.seen}
                    <Row title={s('common.controllerSeenByGames')} help={seen.help} class="haut2"
                      ><Seg label={s('common.controllerSeenByGames')} options={seen.options} value={seen.value} onpick={(value) => ask({ do: 'pad-seen', pad: p.id, value })} /></Row
                    >
                  {/if}
                  {#if p.works}
                    <ul class="ks-marche">{#each p.works as w (w.label)}<li class={w.ok ? '' : 'non'}><Ic name={w.ok ? 'ok' : 'non'} /><span>{w.label}{#if w.note}{' '}<small>{w.note}</small>{/if}</span></li>{/each}</ul>
                  {/if}
                </Fold>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
    {#if drawer}{@render keys()}{/if}
  </div>
{/if}
