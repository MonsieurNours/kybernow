<!-- « Son, micro et caméra » : ce que l'on entend ici, ce que l'ordinateur entend et voit. -->
<script lang="ts">
  import { Choice } from '$cristal'
  import { t } from '../lib/i18n/index.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'

  let { room }: { room: Room } = $props()
  const T = page.text
  const WAYS = ['auto', '2', '6', '8', '0'] as const
</script>

<Scene kind="son" name={room.computer.name} here={String(page.names.moi)} v={{ voies: WAYS.indexOf(room.s.audio), micro: room.s.microphone ? 1 : 0, camera: room.s.camera_1080 ? 1 : 0 }} />
<ul class="rg-ls">
  <Row id="voies" large><Choice label={T('setting.voies.label')} options={WAYS.map((value, i) => ({ value, label: T(`value.voies.${i}`) }))} value={room.s.audio} onpick={(audio) => room.save({ audio })} /></Row>
  {#if room.hasMic}<Row id="micro" on={!!room.s.microphone} onchange={(microphone) => room.save({ microphone })} />{/if}
  {#if room.computer.camera_offered}
    <Row id="camera"><Choice label={T('setting.camera.label')} options={[0, 1].map((value) => ({ value, label: T(`value.camera.${value}`) }))} value={room.s.camera_1080 ? 1 : 0} onpick={(v) => room.save({ camera_1080: v === 1 })} /></Row>
  {:else}
    <Row id="camera" help={t('camera.not_offered')} />
  {/if}
</ul>
