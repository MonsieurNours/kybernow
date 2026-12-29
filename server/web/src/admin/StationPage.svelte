<!-- La Station : sa version et ses mises à jour, la veille, le démarrage, et ce que l'ordinateur a dedans. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Dot, Toggle } from '$cristal'
  import { api, KYBER_VERSION, type GpuVendor, type UpdateChannel } from '../lib/api'
  import { ms } from '../lib/format'
  import { i18n, locale, setLangChoice, t, tn, type LangChoice } from '../lib/i18n/index.svelte'
  import { setSounds, sounds } from '../lib/sounds.svelte'
  import { poll } from '../lib/poll'
  import { app, errorText, field, loadKyber, notify, setValues, value } from '../lib/store.svelte'
  import { change, computer, readComputer } from './computer.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, watch } from './data.svelte'
  import Row from './Row.svelte'
  import { busy, follow, progress, start, station } from './station.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['update'], 60_000)
  follow()
  loadKyber()
  onMount(() => poll(readComputer, 15_000))

  const status = $derived(app.status)
  const update = $derived(data.update)
  let checking = $state(false)
  let startupAsk = $state(false)

  async function run(call: () => Promise<void>) {
    checking = true
    try {
      await call()
      if (data.update?.error) notify('error', t('system.update.githubError', { error: data.update.error }))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      checking = false
    }
  }
  const check = () => run(async () => put('update', await api.updateCheck()))
  const setChannel = (c: UpdateChannel) => run(async () => put('update', await api.updateChannel(c)))
  // Jamais vérifié depuis le démarrage : on le fait en ouvrant la page.
  let first = true
  $effect(() => {
    if (first && update && update.checked_seconds_ago === null) {
      first = false
      check()
    }
  })

  const notes = $derived((update?.notes ?? '').split('\n').map((l) => l.trim()).filter((l) => l.startsWith('- ')).map((l) => l.slice(2).replace(/\*\*/g, '')).slice(0, 6))
  const latest = $derived.by(() => {
    const version = update?.current ?? status?.admin_version ?? ''
    const s = update?.checked_seconds_ago
    if (s == null) return t('system.update.latest', { version })
    return s < 120 ? t('system.update.latestJustNow', { version }) : t('system.update.latestMinutes', { version, n: Math.round(s / 60) })
  })
  const published = $derived(update?.published ? new Date(update.published) : null)
  const publishedText = $derived(!published ? '' : published.toDateString() === new Date().toDateString() ? t('system.update.publishedToday') : t('system.update.publishedOn', { date: published.toLocaleDateString(locale(), { day: 'numeric', month: 'long' }) }))

  // La carte qui encode : celle de l'encodeur réglé, sinon la première.
  const ENCODERS: Record<string, { vendor?: GpuVendor; name: string }> = { nvenc: { vendor: 'nvidia', name: 'NVENC' }, amf: { vendor: 'amd', name: 'AMF' }, qsv: { vendor: 'intel', name: 'Quick Sync' }, videotoolbox: { vendor: 'apple', name: 'VideoToolbox' }, x264: { name: 'x264' } }
  const DEFAULTS: Record<GpuVendor, string> = { nvidia: 'nvenc', amd: 'amf', intel: 'qsv', apple: 'videotoolbox' }
  const encoder = $derived(field('video.encoder') ? value<string>('video.encoder') : null)
  const gpu = $derived.by(() => {
    const all = status?.gpu?.devices ?? []
    return all.find((d) => d.vendor === (encoder ? ENCODERS[encoder]?.vendor : undefined)) ?? all[0] ?? null
  })
  const encoderText = $derived.by(() => {
    const id = encoder && encoder !== 'auto' ? encoder : gpu ? DEFAULTS[gpu.vendor] : null
    if (!id) return ''
    const name = ENCODERS[id]?.name ?? id
    if (!gpu || ENCODERS[id]?.vendor !== gpu.vendor) return name
    if (gpu.encoder_sessions != null) {
      const fps = gpu.encoder_fps ? `, ${t('system.server.fps', { n: gpu.encoder_fps })}` : ''
      const latency = gpu.encoder_latency_us ? ` · ${t('system.server.perFrame', { time: ms(gpu.encoder_latency_us / 1000) })}` : ''
      return `${name} · ${gpu.encoder_sessions ? `${tn('system.server.streams', gpu.encoder_sessions)}${fps}` : t('system.server.idle')}${latency}`
    }
    return `${name} · ${!gpu.encoding ? t('system.server.idle') : gpu.encoder_utilization ? t('system.server.streamingLoad', { n: gpu.encoder_utilization }) : t('system.server.streaming')}`
  })
  const PSTATES: Record<number, string> = { 0: 'max', 2: 'high', 5: 'reduced', 8: 'idle' }
  const facts = $derived(
    (
      [
        [t('system.server.os'), status?.os],
        [t('system.server.gpu'), gpu && ((gpu.driver ?? status?.gpu?.driver) ? t('system.server.gpuDriver', { name: gpu.name, driver: gpu.driver ?? status?.gpu?.driver }) : gpu.name)],
        [t('system.server.encoder'), encoderText],
        [t('system.server.power'), gpu && [gpu.pstate != null && (PSTATES[gpu.pstate] ? t(`system.server.pstate.${PSTATES[gpu.pstate]}`) : `P${gpu.pstate}`), gpu.temperature_c != null && `${gpu.temperature_c} °C`, gpu.power_w != null && `${Math.round(gpu.power_w)} W`].filter(Boolean).join(' · ')],
        [t('system.server.load'), gpu?.gpu_utilization != null && `${gpu.gpu_utilization} %`],
        ['KyberNow Station', status?.admin_version],
        ['Kyber', status?.kyber_version ?? KYBER_VERSION],
      ] as [string, string | false | null | undefined][]
    ).filter((x) => x[1]),
  )
  const tray = $derived(field('network.tray'))
</script>

<div class="w-corps">
  <Title title={t('cristal.help.stationTitle')} text={t('cristal.help.station')} />
  <div class="w-col large">
    {#if progress()}
      <div class="w-band" role="status"><Dot state="waiting" /><p>{progress()}</p></div>
    {/if}
    <h2>{t('system.update.title')}</h2>
    <ul class="w-liste reg">
      {#if update?.available && update.latest}
        <li>
          <div>
            <b>KyberNow Station {update.latest}</b>
            <small>{[update.prerelease && t('system.update.prerelease'), publishedText].filter(Boolean).join(' · ')}</small>
            {#if notes.length}<ul class="w-notes">{#each notes as n (n)}<li>{n}</li>{/each}</ul>{/if}
            {#if update.page}<small><a href={update.page} target="_blank" rel="noreferrer">{t('system.update.allNotes')}</a></small>{/if}
            {#if update.installable}<small>{t('system.update.installHint', { current: update.current })}</small>
            {:else if update.requires_setup || !update.verify_error}<small>{update.verify_error ?? t('system.update.needsSetup')} {t('system.update.youHave', { current: update.current })}</small>
            {:else}<small>{t('system.update.refused', { current: update.current })}</small><pre class="w-code">{update.verify_error}</pre>{/if}
            {#if update.install_error}<pre class="w-code">{update.install_error}</pre>{/if}
            <Confirm open={station.asking?.task === 'update'} text={station.asking?.text ?? ''} yes={a('banner.update')} onyes={() => start('update', true)} oncancel={() => (station.asking = null)} />
          </div>
          {#if update.installable}<Button kind="primary" disabled={busy()} onclick={() => start('update')}>{a('banner.update')}</Button>
          {:else if update.requires_setup || !update.verify_error}<Button href={update.page ?? undefined} target="_blank" rel="noreferrer">{t('system.update.download', { file: update.setup ?? 'KyberNow-Station-Setup.exe' })}</Button>{/if}
        </li>
      {:else}
        <Row title={update?.error ? t('system.update.githubDown', { error: update.error }) : latest}>
          {#snippet below()}{#if update?.install_error}<pre class="w-code">{update.install_error}</pre>{/if}{/snippet}
          <Button size="small" disabled={checking} onclick={check}>{t(checking ? 'system.update.checking' : 'system.update.checkNow')}</Button>
        </Row>
      {/if}
      {#if update}
        <Row title={t('system.update.channelLabel')}>
          <Choice label={t('system.update.channelLabel')} options={[{ value: 'stable', label: t('system.update.stable') }, { value: 'beta', label: t('system.update.beta') }]} value={update.channel} disabled={checking} onpick={(v) => setChannel(v as UpdateChannel)} />
        </Row>
      {/if}
    </ul>

    <h2>{t('cristal.station.power')}</h2>
    <ul class="w-liste reg">
      {#if computer.now}
        <Row title={t('system.awake.title')} text={t('system.awake.help')}><Toggle label={t('system.awake.title')} on={computer.now.awake.session} disabled={computer.busy} onchange={(v) => change(() => api.setAwake(v))} /></Row>
        {#if computer.now.startup}
          {@const on = computer.now.startup.with_computer}
          <Row title={t('system.startup.title')} text={t(on ? 'system.startup.help' : 'system.startup.off')}>
            {#snippet below()}<Confirm open={startupAsk} text={t('system.startup.confirmOff')} yes={t('cristal.station.turnOff')} onyes={() => ((startupAsk = false), change(() => api.setStartup(false, true)))} oncancel={() => (startupAsk = false)} />{/snippet}
            <Toggle label={t('system.startup.title')} {on} disabled={computer.busy} onchange={(v) => (v ? change(() => api.setStartup(true, false)) : (startupAsk = true))} />
          </Row>
        {/if}
      {/if}
      {#if tray}<Row title={t('system.server.trayTitle')} text="{tray.help} {t('system.server.trayNote')}"><Toggle label={tray.label} on={!!value('network.tray')} onchange={(v) => setValues({ 'network.tray': v })} /></Row>{/if}
      <Row title={t('system.lang.title')} text={t('system.lang.help')}>
        <Choice label={t('common.language')} options={[{ value: 'auto', label: t('common.langAuto') }, { value: 'fr', label: t('common.langFr') }, { value: 'en', label: t('common.langEn') }]} value={i18n.choice} onpick={(v) => setLangChoice(v as LangChoice)} />
      </Row>
      <Row title={t('common.sounds')} text={t('common.soundsAdmin')}><Toggle label={t('common.sounds')} on={sounds.on} onchange={setSounds} /></Row>
    </ul>

    <h2>{t('cristal.station.facts')}</h2>
    <dl class="w-fiche">{#each facts as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>
  </div>
</div>
