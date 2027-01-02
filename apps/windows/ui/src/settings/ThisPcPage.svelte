<!-- « Ce PC » : ce que sa carte graphique décode, son micro, la batterie. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Dot, Icon } from '$cristal'
  import { available } from '../cristal/available.svelte'
  import { invoke, type Battery, type MicSettings, type NearLine, type NearWords, type ThisPc } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Dropdown from './Dropdown.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'

  let { thisPc, battery, onbattery, onsaved }: { thisPc: ThisPc | null; battery: Battery; onbattery: (b: Battery) => void; onsaved: () => void } = $props()
  const T = page.text
  let mic = $state<MicSettings | null>(null)
  let error = $state('')
  onMount(() => void invoke<MicSettings>('mic_settings').then((m) => (mic = m), () => {}))
  /** « Appareils acceptés » : ceux dont les demandes passent sans question ; rien tant qu'il n'y en a pas. */
  let near = $state<NearWords | null>(null)
  onMount(() => void invoke<NearWords>('near_accepted').then((l) => (near = l), () => {}))
  const drop = (l: NearLine) => invoke<NearWords>('near_drop', { key: l.key }).then((x) => (near = x), (e) => (error = String(e)))
  // Un micro choisi puis débranché reste choisi : il revient quand on le rebranche.
  const mics = $derived(mic ? [{ id: '', name: T('value.quelmicro.0') }, ...mic.devices, ...(mic.device && !mic.devices.some((d) => d.id === mic!.device) ? [{ id: mic.device, name: t('appsheet.mic_unplugged') }] : [])] : [])
  const at = $derived(mics.findIndex((m) => m.id === (mic?.device ?? '')))
  async function pickMic(i: number) {
    const device = mics[i].id || null
    mic!.device = device
    await invoke('set_mic_device', { device }).then(onsaved, (e) => (error = String(e)))
  }
  async function voice(on: boolean) {
    mic!.voice = on
    await invoke('set_mic_voice', { on }).then(onsaved, (e) => (error = String(e)))
  }
  const decodes = $derived(
    thisPc
      ? [
          { name: 'HEVC', on: thisPc.hevc, more: thisPc.hevc444 ? T('app.decodeL.0.1') : '' },
          { name: 'H.264', on: thisPc.h264, more: '' },
          { name: 'AV1', on: thisPc.av1, more: thisPc.av1 ? T('app.decodeL.2.1') : '' },
          { name: 'PyroWave', on: !!thisPc.pyrowave, more: thisPc.pyrowave ? T('app.decodeL.3.1') : '' },
        ]
      : [],
  )
  const sound = $derived(thisPc?.audio_channels === 8 ? '7.1' : thisPc?.audio_channels === 6 ? '5.1' : T('value.voies.1'))
</script>

{#if thisPc}
  <div class="rg-dec">
    <div>
      <h4>{T('app.decode')}</h4>
      <p>{T('app.decodeT')}</p>
      <dl class="rg-dl">
        <div><dt>{thisPc.gpu || t('appsheet.unknown_gpu')}</dt><dd>{thisPc.width} × {thisPc.height} · {thisPc.refresh} Hz{thisPc.hdr ? ' · HDR' : ''} · {T('app.sortie')} {sound}</dd></div>
      </dl>
    </div>
    <ul>
      {#each decodes as d (d.name)}<li><Dot state={d.on ? 'on' : 'off'} /><b>{d.name}</b><span>{d.on ? d.more || T('app.decodeOui') : t(d.name === 'AV1' || d.name === 'PyroWave' ? 'appsheet.no' : 'appsheet.processor')}</span></li>{/each}
    </ul>
  </div>
{:else}
  <p class="d2">{t('appsheet.probing')}</p>
{/if}
{#if error}<p class="p-err" role="alert">{error}</p>{/if}
<ul class="rg-ls">
  {#if available.hdrSetup}<Row id="hdrcal" next><span class="o-etat">{T('app.auto')}</span><Button size="small">{T('button.hdrcal.label')}</Button></Row>{/if}
  {#if mic && mics.length > 1}
    <Row id="quelmicro" large={mics.length < 4}>{#if mics.length < 4}<Choice label={T('setting.quelmicro.label')} options={mics.map((m, value) => ({ value, label: m.name }))} value={at} onpick={pickMic} />{:else}<Dropdown class="rg-sel" label={T('setting.quelmicro.label')} options={mics.map((m) => m.name)} value={at} onpick={pickMic}>{mics[at]?.name}</Dropdown>{/if}</Row>
    <Row id="echo" on={mic.voice} onchange={voice} />
  {/if}
  <Row id="batterie"><Choice label={T('setting.batterie.label')} options={(['alleger', 'garder'] as const).map((value, i) => ({ value, label: T(`value.batterie.${i}`) }))} value={battery} onpick={(b) => (onbattery(b), onsaved())} /></Row>
  {#if near?.lines.length}
    <Row id="acceptes" title={near.title} help={near.help} large>
      <ul class="rg-psn">{#each near.lines as l (l.key)}<li><Icon name={l.here ? 'displays' : 'ecranplus'} /><b>{l.name}</b><span>{l.detail}</span><Button size="small" aria-label="{near.drop}, {l.name}" onclick={() => drop(l)}>{near.drop}</Button></li>{/each}</ul>
    </Row>
  {/if}
</ul>
