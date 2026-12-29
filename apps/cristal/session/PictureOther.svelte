<!-- L'image de qui n'en règle qu'une part : un invité (sa qualité), un ami (le HDR), une partie sur une console. -->
<script lang="ts">
  import { tx } from '../lib/texts.svelte'
  import Effect from './Effect.svelte'
  import type { Asks, ConsolePicture, FriendPicture, GuestPicture } from './facts'
  import Fold from './Fold.svelte'
  import Head from './Head.svelte'
  import Received from './Received.svelte'
  import Row from './Row.svelte'
  import Seg from './Seg.svelte'
  import Sharpness from './Sharpness.svelte'
  import Switch from './Switch.svelte'

  let {
    guest,
    friend,
    game,
    narrow,
    ask,
    refuse,
    onclose,
  }: { guest?: GuestPicture; friend?: FriendPicture; game?: ConsolePicture; narrow: boolean; ask: Asks; refuse: (why: string) => void; onclose: () => void } = $props()
  const s = (k: string) => tx('session', k)
</script>

{#snippet line()}<Received parts={game?.received ?? []} restarting={false} line />{/snippet}

{#if game}
  <Head title={s('group.picture')} {onclose} line={narrow ? line : undefined} />
  <div class="ks-corps">
    {#if game.upscale}
      <Effect icon="vite" title={s('effet.appliesRightAway')} />
      <Switch title={tx('settings', 'setting.agrandir.label')} flip={game.upscale} onflip={(on) => ask({ do: 'upscale', on })} />
      <Fold open={game.upscale.on}><Sharpness value={game.upscale.sharpness} onpick={(value) => ask({ do: 'sharpness', value })} /></Fold>
    {/if}
    <Effect icon="relance" title={s('playstation.fromTheNextGame')} />
    <Row title={s('common.resolution')} class="haut2"><Seg label={s('common.resolution')} options={game.size.options} value={game.size.value} onpick={(value) => ask({ do: 'console-size', value })} {refuse} /></Row>
    <Row title={s('common.framesPerSecond')}><Seg label={s('common.framesPerSecond')} options={game.pace.options} value={game.pace.value} onpick={(value) => ask({ do: 'console-pace', value })} {refuse} /></Row>
    <Row title={s('common.videoFormat')} help={game.formatNote}>
      {#if game.format}<Seg label={s('common.videoFormat')} options={game.format.options} value={game.format.value} onpick={(value) => ask({ do: 'console-format', value })} {refuse} />{/if}
    </Row>
  </div>
{:else if guest}
  <Head title={s('panel.pictureAndQuality')} {onclose} />
  <div class="ks-corps">
    <Row title={s('common.pictureQuality')} help={guest.quality.help} class="haut2 q5">
      <Seg label={s('common.pictureQuality')} options={guest.quality.options} value={guest.quality.value} onpick={(value) => ask({ do: 'quality', value })} />
    </Row>
    {#if guest.screen}
      <Row title={s('displays.displayShown')} class="haut2"><Seg label={s('displays.displayShown')} options={guest.screen.options} value={guest.screen.value} onpick={(value) => ask({ do: 'guest-screen', value })} /></Row>
    {/if}
    <Received parts={guest.received} restarting={guest.restarting} />
  </div>
{:else if friend}
  <Head title={s('panel.pictureAndQuality')} {onclose} />
  <div class="ks-corps">
    {#if friend.hdr}<Switch title={s('common.hdr')} flip={friend.hdr} onflip={(on) => ask({ do: 'friend-hdr', on })} {refuse} />{/if}
    <Received parts={friend.received} restarting={friend.restarting} />
  </div>
{/if}
