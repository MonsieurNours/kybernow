<!-- « Écrans et son » de l'ordinateur : ce qu'il fait de ses écrans et de ses haut-parleurs pendant une session. -->
<script lang="ts">
  import { Button, Choice } from '$cristal'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import type { StationSettings } from './station.svelte'

  let { room, station }: { room: Room; station: StationSettings } = $props()
  const T = page.text
  const all = $derived(station.all)
  const pick = <V extends string>(id: string, values: readonly V[]) => values.map((value, i) => ({ value, label: T(`value.${id}.${i}`) }))
  const WHEN = ['apps', 'all', 'off'] as const
  let trying = $state(false)
  async function attempt() {
    const r = await station.act('screen/try')
    if (!r) return
    trying = true
    setTimeout(() => (trying = false), (r.seconds ?? 15) * 1000)
  }
</script>

{#if all?.screen && all.sound}
  {@const s = all.screen}
  {@const a = all.sound}
  <Scene kind="ecrans" name={room.computer.name} here={String(page.names.moi)} v={{ virtuel: WHEN.indexOf(s.trigger), sonpc: WHEN.indexOf(a.trigger) }} />
  <ul class="rg-ls">
    <Row id="virtuel" next><Choice label={T('setting.virtuel.label')} options={pick('virtuel', WHEN)} value={s.trigger} onpick={(trigger) => station.put('screen', { trigger })} /></Row>
    <Row id="jeudef"><Choice label={T('setting.jeudef.label')} options={pick('jeudef', ['follow', 'restore'] as const)} value={s.on_mode_change} onpick={(on_mode_change) => station.put('screen', { on_mode_change })} /></Row>
    <Row id="hdrpc" on={s.hdr === 'auto'} onchange={(on) => station.put('screen', { hdr: on ? 'auto' : 'never' })} />
    {#if s.hdr_desktop_gamma}<Row id="gamma"><Choice label={T('setting.gamma.label')} options={pick('gamma', ['2.2', 'srgb'] as const)} value={s.hdr_desktop_gamma} onpick={(hdr_desktop_gamma) => station.put('screen', { hdr_desktop_gamma })} /></Row>{/if}
    <Row id="sonpc" next><Choice label={T('setting.sonpc.label')} options={pick('sonpc', WHEN)} value={a.trigger} onpick={(trigger) => station.put('sound', { trigger })} /></Row>
    <Row id="qualite"><Choice label={T('setting.qualite.label')} options={pick('qualite', ['standard', 'hd', 'studio'] as const)} value={a.quality} onpick={(quality) => station.put('sound', { quality })} /></Row>
    <Row id="essai">
      <Button size="small" disabled={trying} onclick={attempt}>{T(trying ? 'button.essaiEn.label' : 'button.essai.label')}</Button>
      <Button size="small" onclick={() => station.act('screen/restore')}>{T('button.essai.done')}</Button>
    </Row>
  </ul>
{/if}
