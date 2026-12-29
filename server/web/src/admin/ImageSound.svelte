<!-- Écrans, son, commandes, jeux et apps : les mêmes réglages que dans Link, pour qui n'a pas d'appareil de confiance sous la main. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Dot, Toggle, type DotState } from '$cristal'
  import { api, type AudioStatus, type DisplayStatus, type HdrCheck } from '../lib/api'
  import { mode } from '../lib/format'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { errorText, field, kyber, loadKyber, notify, setValues, value } from '../lib/store.svelte'
  import { href } from './nav.svelte'
  import Pick from './Pick.svelte'
  import Row from './Row.svelte'
  import { a } from './text'
  import Title from './Title.svelte'
  import Titles from './Titles.svelte'

  const SIZES = [[1920, 1080, 60], [1920, 1080, 120], [2560, 1440, 60], [2560, 1440, 144], [2560, 1600, 120], [3024, 1964, 120], [3456, 2234, 120], [3840, 2160, 60], [3840, 2160, 120]].map(([width, height, refresh]) => ({ width, height, refresh }))
  let display = $state<DisplayStatus | null>(null)
  let audio = $state<AudioStatus | null>(null)
  let busy = $state(false)
  let custom = $state<{ width: number; height: number; refresh: number } | null>(null)
  loadKyber()
  onMount(() =>
    poll(async () => {
      const [d, s] = await Promise.all([api.display(), api.audio()])
      if (!busy) [display, audio] = [d, s]
    }, 2500),
  )
  async function run<T>(call: () => Promise<T>, done?: string): Promise<T | null> {
    busy = true
    try {
      const r = await call()
      if (done) notify('ok', done)
      return r
    } catch (e) {
      notify('error', errorText(e))
      return null
    } finally {
      busy = false
    }
  }
  const setDisplay = async (patch: Partial<DisplayStatus['settings']>) => (display = (await run(() => api.displaySettings({ ...display!.settings, ...patch }), t('imageSound.toast.saved'))) ?? display)
  const setAudio = async (patch: Partial<AudioStatus['settings']>) => (audio = (await run(() => api.audioSettings({ ...audio!.settings, ...patch }), t('imageSound.toast.saved'))) ?? audio)

  const TRIGGERS = $derived((['apps', 'all', 'off'] as const).map((v) => ({ value: v, label: t(`imageSound.triggers.${v}`) })))
  const size = $derived(display ? SIZES.findIndex((s) => s.width === display!.settings.width && s.height === display!.settings.height && s.refresh === display!.settings.refresh) : -1)
  function pickSize(v: string) {
    if (v === 'custom') custom = { width: display!.settings.width, height: display!.settings.height, refresh: display!.settings.refresh }
    else {
      custom = null
      setDisplay(SIZES[Number(v)])
    }
  }

  const displayState = $derived.by<{ dot: DotState; text: string } | null>(() => {
    if (!display) return null
    if (!display.supported) return { dot: 'alert', text: t('imageSound.pill.simulated') }
    if (display.session) return { dot: 'on', text: t(display.session.origin === 'test' ? 'imageSound.pill.test' : 'imageSound.pill.active', { mode: mode(display.session.mode) }) }
    if (!display.driver.available) return { dot: 'alert', text: t('imageSound.pill.driverUnavailable') }
    return { dot: 'on', text: display.driver.info ? t('imageSound.pill.readyVersion', { version: display.driver.info.version }) : t('imageSound.pill.ready') }
  })
  const audioState = $derived.by<{ dot: DotState; text: string } | null>(() => {
    if (!audio) return null
    if (!audio.supported) return { dot: 'alert', text: t('imageSound.pill.simulated') }
    if (audio.session) return { dot: 'on', text: t('imageSound.pill.sent', { channels: audio.session.channels === 8 ? '7.1' : audio.session.channels === 6 ? '5.1' : t('imageSound.pill.stereo') }) }
    return audio.devices.speakers ? { dot: 'on', text: t('imageSound.pill.readySound') } : { dot: 'alert', text: t('imageSound.pill.noSpeakers') }
  })

  // HDR : pourquoi il n'est pas possible, et ce que Windows en annonce pendant une session.
  const nits = (v: number) => new Intl.NumberFormat(i18n.lang, { maximumFractionDigits: 0 }).format(v)
  function checked(c: HdrCheck): string {
    const seen = nits(c.seen?.max ?? 0)
    if (c.status === 'ok') return t('imageSound.display.hdrCheckOk', { nits: seen })
    if (c.status === 'profile') return t('imageSound.display.hdrCheckProfile', { seen, wanted: nits(c.wanted.max) })
    if (c.status === 'white') return t('imageSound.display.hdrCheckWhite', { nits: seen, seen: nits(c.sdr_white ?? 0), wanted: nits(c.wanted.sdr_white) })
    return t(c.status === 'not_hdr' ? 'imageSound.display.hdrCheckNotHdr' : 'imageSound.display.hdrCheckUnread')
  }
  const hdrNotes = $derived.by(() => {
    const why = { windows: 'hdrWindows', encoder: 'hdrEncoder', display: 'hdrDisplay', off: '' }[display?.hdr?.reason ?? 'off']
    const checks = display?.session?.hdr_check ?? []
    return [why && display?.settings.hdr !== 'never' && t(`imageSound.display.${why}`), ...checks.map((c, i) => c && (checks.length > 1 ? t('imageSound.display.hdrCheckScreen', { n: i + 1, text: checked(c) }) : checked(c)))]
  })
  const moved = $derived(display?.session && display.mode && (display.mode.width !== display.session.mode.width || display.mode.height !== display.session.mode.height) ? t('imageSound.display.modeNow', { current: mode(display.mode), requested: mode(display.session.mode) }) : '')

  const CHANNELS = $derived([
    { value: 'auto', label: t('imageSound.channels.auto'), hint: t('imageSound.channels.autoHint') },
    { value: 'stereo', label: t('imageSound.channels.stereo'), hint: t('imageSound.channels.stereoHint') },
    { value: '5.1', label: '5.1', hint: t('imageSound.channels.surround51Hint') },
    { value: '7.1', label: '7.1', hint: t('imageSound.channels.surround71Hint') },
  ] as const)
  const INPUTS = ['input.clipboard_allow_copy', 'input.clipboard_allow_paste', 'input.gamepad_force_xbox360', 'input.keyboard_key_repeat']
  const FINE = ['video.pyrowave_max_mbps', 'video.gpu_priority', 'video.intra_refresh', 'network.listen_mode', 'network.datagram_send_queue']
</script>

<!-- Un réglage de Kyber, tel que son schéma le décrit. -->
{#snippet setting(id: string, extra = '')}
  {@const f = field(id)}
  {#if f}
    {@const options = f.kind.type === 'enum' ? f.kind.options : []}
    <Row title={f.label} text={options.find((o) => o.value === value(id))?.hint || f.help} notes={[f.caution, extra]}>
      {#if f.kind.type === 'bool'}<Toggle label={f.label} on={!!value(id)} onchange={(v) => setValues({ [id]: v })} />
      {:else if options.length > 3}<Pick label={f.label} options={options.map((o) => ({ value: o.value, label: o.label }))} value={value<string>(id)} onpick={(v) => setValues({ [id]: v })} />
      {:else}<Choice label={f.label} options={options.map((o) => ({ value: o.value, label: o.label.replace(/\s*\(.*\)/, '') }))} value={value<string>(id)} onpick={(v) => setValues({ [id]: v })} />{/if}
    </Row>
  {/if}
{/snippet}

<div class="w-corps">
  <Title title={a('advanced.pictureAndSound')} text={t('cristal.help.image')} />
  <div class="w-col large">
    <h2 id="ecran">{t('imageSound.display.title')}</h2>
    {#if displayState}<p class="o-etat"><Dot state={displayState.dot} />{displayState.text}</p>{/if}
    {#if display?.last_error}<p class="w-note" role="alert">{display.last_error}</p>{/if}
    {#if display && !display.driver.available && display.driver.error}<p class="w-note" role="alert">{display.driver.error}</p>{/if}
    {#if display}
      {@const d = display.settings}
      <ul class="w-liste reg">
        <Row title={t('imageSound.display.trigger')} text={t('imageSound.display.triggerHelp')}><Pick label={t('imageSound.display.trigger')} options={TRIGGERS} value={d.trigger} disabled={busy} onpick={(v) => setDisplay({ trigger: v as typeof d.trigger })} /></Row>
        <Row title={t('imageSound.display.defaultMode')} text={t('imageSound.display.defaultModeHelp')}>
          {#snippet below()}
            {#if custom}
              <form class="w-change" onsubmit={async (e) => (e.preventDefault(), custom && (await setDisplay(custom), (custom = null)))}>
                <div class="w-trois">
                  <label class="field"><span>{t('imageSound.display.width')}</span><input type="number" min="640" max="7680" required bind:value={custom.width} /></label>
                  <label class="field"><span>{t('imageSound.display.height')}</span><input type="number" min="480" max="4320" required bind:value={custom.height} /></label>
                  <label class="field"><span>{t('imageSound.display.refresh')}</span><input type="number" min="24" max="240" required bind:value={custom.refresh} /></label>
                </div>
                <div class="act"><Button type="submit" size="small" disabled={busy}>{a('common.save')}</Button><Button size="small" kind="bare" onclick={() => (custom = null)}>{a('common.cancel')}</Button></div>
              </form>
            {/if}
          {/snippet}
          <Pick label={t('imageSound.display.defaultMode')} options={[...SIZES.map((s, i) => ({ value: String(i), label: mode(s) })), { value: 'custom', label: size < 0 && !custom ? t('imageSound.display.otherCurrent', { mode: mode(d) }) : t('imageSound.display.other') }]} value={custom || size < 0 ? 'custom' : String(size)} disabled={busy} onpick={pickSize} />
        </Row>
        <Row title={t('imageSound.display.modeChange')} text={t('imageSound.display.modeChangeHelp')} notes={[moved]}>
          <Choice label={t('imageSound.display.modeChange')} options={(['follow', 'restore'] as const).map((v) => ({ value: v, label: t(`imageSound.modePolicy.${v}`) }))} value={d.on_mode_change ?? 'follow'} disabled={busy} onpick={(v) => setDisplay({ on_mode_change: v })} />
        </Row>
        <Row title={t('imageSound.display.hdr')} text={t('imageSound.display.hdrHelp')} notes={hdrNotes}>
          <Choice label={t('imageSound.display.hdr')} options={(['auto', 'never'] as const).map((v) => ({ value: v, label: t(`imageSound.hdr.${v}`) }))} value={d.hdr ?? 'auto'} disabled={busy} onpick={(v) => setDisplay({ hdr: v })} />
        </Row>
        <Row title={t('imageSound.display.hdrGamma')} text={t('imageSound.display.hdrGammaHelp')}>
          <Choice label={t('imageSound.display.hdrGamma')} options={[{ value: '2.2', label: t('imageSound.hdrGamma.gamma22') }, { value: 'srgb', label: t('imageSound.hdrGamma.srgb') }]} value={d.hdr_desktop_gamma ?? '2.2'} disabled={busy || d.hdr === 'never'} onpick={(v) => setDisplay({ hdr_desktop_gamma: v as '2.2' | 'srgb' })} />
        </Row>
        <Row title={t('imageSound.display.failsafe')} text={display.driver.info?.watchdog_seconds ? t('imageSound.display.failsafeHelpSeconds', { s: display.driver.info.watchdog_seconds }) : t('imageSound.display.failsafeHelp')}>
          {#if display.session?.origin === 'test'}<Button size="small" disabled={busy} onclick={async () => (display = (await run(api.displayStop, t('imageSound.toast.displaysBack'))) ?? display)}>{display.session.seconds_left ? t('imageSound.display.stopTestSeconds', { s: display.session.seconds_left }) : t('imageSound.display.stopTest')}</Button>
          {:else}
            <Button size="small" disabled={busy || !!display.session || !display.driver.available} onclick={async () => (display = (await run(() => api.displayTest({ width: d.width, height: d.height, refresh: d.refresh }, 15))) ?? display)}>{t('imageSound.display.tryIt')}</Button>
            <Button size="small" disabled={busy || !display.session} onclick={async () => (display = (await run(api.displayStop, t('imageSound.toast.displaysBack'))) ?? display)}>{t('imageSound.display.restore')}</Button>
          {/if}
        </Row>
      </ul>
    {/if}

    <h2 id="son">{t('imageSound.sound.title')}</h2>
    {#if audioState}<p class="o-etat"><Dot state={audioState.dot} />{audioState.text}</p>{/if}
    {#if audio && audio.supported && !audio.devices.speakers}<p class="w-note">{t('imageSound.sound.installSteam')}</p>{/if}
    {#if audio?.last_error}<p class="w-note" role="alert">{audio.last_error}</p>{/if}
    <ul class="w-liste reg">
      {#if audio}
        {@const s = audio.settings}
        <Row title={t('imageSound.sound.trigger')} text={t('imageSound.sound.triggerHelp')}><Pick label={t('imageSound.sound.trigger')} options={TRIGGERS} value={s.trigger} disabled={busy} onpick={(v) => setAudio({ trigger: v as typeof s.trigger })} /></Row>
        <Row title={t('imageSound.sound.channels')} text={CHANNELS.find((c) => c.value === s.channels)?.hint}><Choice label={t('imageSound.sound.channels')} options={CHANNELS.map((c) => ({ value: c.value, label: c.label }))} value={s.channels} disabled={busy} onpick={(v) => setAudio({ channels: v })} /></Row>
      {/if}
      {#if kyber.loaded}{@render setting('audio.quality')}{/if}
    </ul>

    {#if kyber.loaded}
      <h2 id="commandes">{t('imageSound.inputs.title')}</h2>
      <ul class="w-liste reg">{#each INPUTS as id (id)}{@render setting(id, id === 'input.gamepad_force_xbox360' ? t('imageSound.inputNotes.gamepad') : '')}{/each}</ul>
    {/if}
    <Titles />
    {#if kyber.loaded}
      <h2>{t('cristal.help.fine')}</h2>
      <ul class="w-liste reg">{#each FINE as id (id)}{@render setting(id)}{/each}</ul>
    {/if}
    <div class="act"><Button href={href('depannage/avance')}>{a('advanced.advancedSettings')}</Button><Button kind="bare" href={href('depannage/videos')}>{t('app.spaces.recordings')}</Button></div>
  </div>
</div>
