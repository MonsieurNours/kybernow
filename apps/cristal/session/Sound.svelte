<!-- « Son, micro et caméra ». -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import type { Asks, SoundFacts } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'
  import Switch from './Switch.svelte'

  let { facts, ask, refuse, onclose }: { facts: SoundFacts; ask: Asks; refuse: (why: string) => void; onclose: () => void } = $props()
  const s = (k: string) => tx('session', k)
</script>

<Head title={s('panel.soundMicrophoneAndCamera')} {onclose} />
<div class="ks-corps">
  {#if facts.channels}
    <Row title={s('common.sound')} help={facts.channels.help} class="haut2"><Seg label={s('common.sound')} options={facts.channels.options} value={facts.channels.value} onpick={(value) => ask({ do: 'channels', value })} {refuse} /></Row>
  {/if}
  {#if facts.mute}<Switch title={s('common.muteHere')} flip={facts.mute} onflip={(on) => ask({ do: 'mute', on })} />{/if}
  {#if facts.keep}<Switch title={s('common.keepSound')} flip={facts.keep} onflip={(on) => ask({ do: 'keep', on })} />{/if}
  {#if facts.mic}
    <Switch title={s('common.microphone')} flip={facts.mic} onflip={(on) => ask({ do: 'mic', on })} {refuse} />
    <Fold open={facts.mic.on}><div class="ks-vu" aria-hidden="true">{#each { length: 24 } as _, i (i)}<i></i>{/each}</div></Fold>
  {/if}
  {#if facts.camera}
    <Switch title={s('common.camera')} flip={facts.camera} onflip={(on) => ask({ do: 'camera', on })} {refuse} />
    {#if facts.sources}
      {@const sources = facts.sources}
      <Fold open={facts.camera.on}>
        <Row title={s('camera.cameraToSend')} class="haut2"><Seg label={s('camera.cameraToSend')} options={sources.options} value={sources.value} onpick={(value) => ask({ do: 'source', value })} /></Row>
      </Fold>
    {/if}
  {/if}
</div>
