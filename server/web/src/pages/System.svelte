<!--
  Système : mises à jour, le serveur et la carte graphique, les journaux, et
  les réglages fins de Kyber (Avancé).
-->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { api, ApiError, KYBER_VERSION, type ComputerSettings, type GpuVendor, type LogFile, type UpdateChannel, type UpdateStatus, type WakingComputer } from '../lib/api'
  import { app, errorText, field, kyber, loadKyber, markRestartPending, notify, refreshStatus, setValues, value } from '../lib/store.svelte'
  import Icon from '../lib/Icon.svelte'
  import Segmented from '../lib/Segmented.svelte'
  import Switch from '../lib/Switch.svelte'
  import LangChoice from '../lib/LangChoice.svelte'
  import { i18n, locale, t, tn } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { ms } from '../lib/format'

  const status = $derived(app.status)

  // Mises à jour

  let update = $state<UpdateStatus | null>(null)
  let checking = $state(false)
  let installing = $state<string | null>(null)

  async function loadUpdate() {
    try {
      update = await api.update()
      if (update.checked_seconds_ago === null) await check()
    } catch (e) {
      notify('error', errorText(e))
    }
  }

  async function check() {
    checking = true
    try {
      update = await api.updateCheck()
      if (update.error) notify('error', t('system.update.githubError', { error: update.error }))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      checking = false
    }
  }

  const CHANNELS: { value: UpdateChannel; label: string }[] = $derived([
    { value: 'stable', label: t('system.update.stable') },
    { value: 'beta', label: t('system.update.beta') },
  ])

  async function setChannel(channel: UpdateChannel) {
    checking = true
    try {
      update = await api.updateChannel(channel)
      if (update.error) notify('error', t('system.update.githubError', { error: update.error }))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      checking = false
    }
  }

  // Un appareil en session : la console répond 409 ; on demande avant de couper.
  async function startUpdate(run: (force: boolean) => Promise<{ version: string }>) {
    try {
      let r
      try {
        r = await run(false)
      } catch (e) {
        if (!(e instanceof ApiError && e.status === 409) || !confirm(t('system.update.confirmForce', { message: e.message }))) throw e
        r = await run(true)
      }
      installing = r.version
      waitForRestart(r.version)
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) return
      notify('error', errorText(e))
    }
  }

  async function install() {
    if (!update?.latest) return
    await startUpdate(api.updateInstall)
  }

  async function rollback() {
    const previous = update?.rollback
    if (!previous || !confirm(t('system.update.confirmRollback', { version: previous }))) return
    await startUpdate(api.updateRollback)
  }

  // La Station s'arrête (Admin compris), remplace ses fichiers et repart : on la guette. La minuterie est celle de la
  // page, arrêtée à son démontage (WEB-05) : Admin redémarré, la page passe à la connexion, et la minuterie laissée
  // seule y affichait « délai dépassé » après une mise à jour réussie.
  let restartTimer: ReturnType<typeof setInterval> | undefined
  $effect(() => () => clearInterval(restartTimer))

  function waitForRestart(version: string) {
    const started = Date.now()
    clearInterval(restartTimer)
    const timer = setInterval(async () => {
      try {
        const s = await api.update()
        if (s.install_error) {
          clearInterval(timer)
          installing = null
          update = s
          notify('error', s.install_error.split('\n')[0])
          return
        }
        if (s.current === version) {
          clearInterval(timer)
          installing = null
          update = s
          notify('ok', t('system.update.installed', { version }))
          refreshStatus()
        }
      } catch {
        // console en cours de redémarrage
      }
      if (Date.now() - started > 300_000) {
        clearInterval(timer)
        installing = null
        notify('error', t('system.update.timeout'))
      }
    }, 3000)
    restartTimer = timer
  }

  const notes = $derived(
    (update?.notes ?? '')
      .split('\n')
      .map((l) => l.trim())
      .filter((l) => l.startsWith('- '))
      .map((l) => l.slice(2).replace(/\*\*/g, ''))
      .slice(0, 6),
  )
  const latestLine = $derived.by(() => {
    const version = update?.current ?? status?.admin_version ?? ''
    const ago = update?.checked_seconds_ago
    if (ago == null) return t('system.update.latest', { version })
    if (ago < 120) return t('system.update.latestJustNow', { version })
    return t('system.update.latestMinutes', { version, n: Math.round(ago / 60) })
  })
  const published = $derived(update?.published ? new Date(update.published) : null)
  const publishedLabel = $derived(
    !published
      ? ''
      : published.toDateString() === new Date().toDateString()
        ? t('system.update.publishedToday')
        : t('system.update.publishedOn', { date: published.toLocaleDateString(locale(), { day: 'numeric', month: 'long' }) }),
  )

  // Serveur

  let serviceBusy = $state(false)

  async function service(action: 'start' | 'stop') {
    if (action === 'stop' && !confirm(t('system.server.confirmStop'))) return
    serviceBusy = true
    try {
      await api.service(action)
      notify('ok', t(action === 'stop' ? 'system.server.stopped' : 'system.server.started'))
      await refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      serviceBusy = false
    }
  }

  // La Station entière (Kyber et Admin) redémarre : un appareil en session,
  // Admin répond 409 (`session`) et l'on demande avant de couper.
  let stationRestarting = $state(false)
  let stationTimer: ReturnType<typeof setInterval> | undefined

  // Veille et démarrage : les mêmes réglages que dans l'app (`/api/computer`).

  let computer = $state<ComputerSettings | null>(null)
  let computerBusy = $state(false)

  $effect(() => {
    api.computer().then((c) => (computer = c), (e) => notify('error', errorText(e)))
  })

  async function changeComputer(change: () => Promise<Partial<ComputerSettings>>) {
    computerBusy = true
    try {
      const changed = await change()
      if (computer) computer = { ...computer, ...changed }
    } catch (e) {
      notify('error', errorText(e))
      // L'interrupteur revient à ce que dit l'ordinateur.
      computer = await api.computer().catch(() => computer)
    } finally {
      computerBusy = false
    }
  }

  function setStartup(on: boolean) {
    if (!on && !confirm(t('system.startup.confirmOff'))) return
    void changeComputer(() => api.setStartup(on, !on))
  }

  async function restartStation() {
    serviceBusy = true
    try {
      try {
        await api.stationRestart(false)
      } catch (e) {
        if (!(e instanceof ApiError && e.code === 'session')) throw e
        if (!confirm(t('system.station.confirmForce', { message: e.message }))) return
        await api.stationRestart(true)
      }
      stationRestarting = true
      waitForStation()
      // La carte d'attente est en haut de la page : on la montre.
      tick().then(() => document.getElementById('redemarrage')?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      serviceBusy = false
    }
  }

  // Admin s'arrête avec la Station, et ses sessions avec lui : on attend que
  // `GET /api/session` réponde de nouveau, après une coupure ou sans la
  // session d'avant (Admin redémarré). L'écran de connexion prend la suite.
  function waitForStation() {
    const started = Date.now()
    let down = false
    clearInterval(stationTimer)
    stationTimer = setInterval(async () => {
      try {
        const s = await api.session()
        if (down || !s.authenticated) {
          clearInterval(stationTimer)
          stationRestarting = false
          notify('ok', t('system.station.restarted'))
          refreshStatus()
          return
        }
      } catch {
        down = true
      }
      if (Date.now() - started > 180_000) {
        clearInterval(stationTimer)
        stationRestarting = false
        notify('error', t('system.station.timeout'))
      }
    }, 2000)
  }

  $effect(() => () => clearInterval(stationTimer))

  // La carte qui encode : celle de l'encodeur réglé, sinon la première
  // (NVIDIA, puis AMD, puis Intel, comme à l'installation ; la puce sur Mac).
  const ENCODERS: Record<string, { vendor?: GpuVendor; name: string }> = {
    nvenc: { vendor: 'nvidia', name: 'NVENC' },
    amf: { vendor: 'amd', name: 'AMF' },
    qsv: { vendor: 'intel', name: 'Quick Sync' },
    videotoolbox: { vendor: 'apple', name: 'VideoToolbox' },
    x264: { name: 'x264' },
  }
  const VENDOR_ENCODER: Record<GpuVendor, string> = { nvidia: 'nvenc', amd: 'amf', intel: 'qsv', apple: 'videotoolbox' }
  const encoderValue = $derived(kyber.loaded ? value<string>('video.encoder') : null)
  const gpu = $derived.by(() => {
    const devices = status?.gpu?.devices ?? []
    const vendor = encoderValue ? ENCODERS[encoderValue]?.vendor : undefined
    return devices.find((d) => d.vendor === vendor) ?? devices[0] ?? null
  })
  const encoderLine = $derived.by(() => {
    const id = encoderValue ?? (gpu ? VENDOR_ENCODER[gpu.vendor] : null)
    if (!id) return null
    const f = kyber.loaded ? field('video.encoder') : undefined
    const label = f?.kind.type === 'enum' ? f.kind.options.find((o) => o.value === id)?.label : undefined
    const name = ENCODERS[id]?.name
    if (!name || !gpu || ENCODERS[id].vendor !== gpu.vendor) return label ?? name ?? id
    // NVIDIA : sessions, images par seconde et latence de NVENC.
    if (gpu.encoder_sessions != null) {
      const fps = gpu.encoder_fps ? `, ${t('system.server.fps', { n: gpu.encoder_fps })}` : ''
      const latency = gpu.encoder_latency_us ? ` · ${t('system.server.perFrame', { time: ms(gpu.encoder_latency_us / 1000) })}` : ''
      return `${name} · ${gpu.encoder_sessions ? `${tn('system.server.streams', gpu.encoder_sessions)}${fps}` : t('system.server.idle')}${latency}`
    }
    const busy = gpu.encoding && gpu.encoder_utilization ? t('system.server.streamingLoad', { n: gpu.encoder_utilization }) : t('system.server.streaming')
    return `${name} · ${gpu.encoding ? busy : t('system.server.idle')}`
  })
  const PSTATES: Record<number, string> = { 0: 'max', 2: 'high', 5: 'reduced', 8: 'idle' }
  const serviceLine = $derived.by(() => {
    switch (status?.service.state) {
      case 'running':
        return { dot: 'ok', text: status.controller.reachable ? t('system.server.running') : t('system.server.runningStarting') }
      case 'starting':
        return { dot: 'warn', text: t('system.server.starting') }
      case 'stopping':
        return { dot: 'warn', text: t('system.server.stopping') }
      case 'stopped':
        return { dot: 'bad', text: t('system.server.stoppedState') }
      default:
        return { dot: 'bad', text: t('system.server.missing') }
    }
  })

  // Réveil par le réseau : la première carte (Ethernet d'abord), ce que
  // Windows en permet, et quoi faire sinon. Le Wi-Fi ne réveille pas toujours.
  const WAKE_KINDS: Record<string, string> = { ethernet: 'Ethernet', wifi: 'Wi-Fi' }
  const wakeLine = $derived.by(() => {
    const cards = status?.wake
    if (!cards) return null
    const card = cards[0]
    if (!card) return { dot: 'bad', state: t('system.wake.none'), text: t('system.wake.noneHelp'), card: '' }
    const kind = WAKE_KINDS[card.kind] ?? card.kind
    const wifi = card.kind === 'wifi' ? ` ${t('system.wake.wifiHelp')}` : ''
    const name = card.name ? t('system.wake.card', { kind, name: card.name }) : t('system.wake.cardKind', { kind })
    if (card.armed === true) return { dot: 'ok', state: t('system.wake.allowed'), text: t('system.wake.allowedHelp') + wifi, card: name }
    if (card.armed === false) return { dot: 'warn', state: t('system.wake.notAllowed'), text: t('system.wake.notAllowedHelp') + wifi, card: name }
    return { dot: 'warn', state: t('system.wake.unknown'), text: t('system.wake.unknownHelp') + wifi, card: name }
  })

  // Réveil entre ordinateurs (docs/reveil.md)

  const waking = $derived(computer?.waking ?? null)
  const WAKE_CODES = ['off', 'not_allowed', 'other_network', 'other_chosen', 'too_old', 'card']
  /** Ce que l'autre ordinateur peut pour celui-ci. */
  const wakesThis = (c: WakingComputer) =>
    t(c.wakes_this ? 'system.waking.canWakeThis' : `system.waking.code.${c.code && WAKE_CODES.includes(c.code) ? c.code : 'not_seen'}`, { name: c.name })
  // « Réveiller » : envoyé n'est pas réveillé. On relit l'ordinateur jusqu'à son retour, 3 min au plus.
  const WAKE_WAIT = 185_000
  let wakeBusy = $state<string | null>(null)
  let wakeTimer: ReturnType<typeof setTimeout> | undefined
  $effect(() => () => clearTimeout(wakeTimer))

  async function wakeComputer(id: string) {
    clearTimeout(wakeTimer)
    wakeBusy = id
    try {
      await api.wakeComputer(id)
      followWake(Date.now())
    } catch (e) {
      wakeBusy = null
      notify('error', errorText(e))
    }
  }

  async function followWake(since: number) {
    computer = await api.computer().catch(() => computer)
    if (computer?.waking?.last?.back_after != null || Date.now() - since > WAKE_WAIT) wakeBusy = null
    else wakeTimer = setTimeout(() => followWake(since), 3000)
  }

  const lastWake = $derived.by(() => {
    const l = waking?.last
    if (!l) return null
    const when = new Date(l.at * 1000).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' })
    const sent = t('system.waking.last', { name: l.name, when, by: l.by })
    return `${sent} ${l.back_after == null ? t(wakeBusy === l.id || Date.now() - l.at * 1000 < WAKE_WAIT ? 'system.waking.waiting' : 'system.waking.notBack') : t('system.waking.back', { seconds: l.back_after })}`
  })

  // Journaux

  const SOURCES = [
    { value: 'connexions', label: 'connections', match: (n: string) => n.startsWith('kyber/') && /controller/i.test(n) },
    { value: 'image', label: 'picture', match: (n: string) => n.startsWith('kyber/') && /(avserver|kyav|txproto)/i.test(n) },
    { value: 'commandes', label: 'commands', match: (n: string) => n.startsWith('kyber/') && /(input|kynput)/i.test(n) },
    { value: 'console', label: 'console', match: (n: string) => n.startsWith('kybernow/') },
  ]

  let files = $state<LogFile[]>([])
  let source = $state('connexions')
  let selected = $state('')
  let text = $state('')
  let filter = $state('')
  let follow = $state(true)
  let logError = $state('')
  let pre: HTMLPreElement | undefined = $state()

  const groups = $derived.by(() => {
    const known = SOURCES.map((s) => ({ ...s, files: files.filter((f) => s.match(f.name)) }))
    const rest = files.filter((f) => !SOURCES.some((s) => s.match(f.name)))
    return rest.length ? [...known, { value: 'autres', label: 'other', match: () => false, files: rest }] : known
  })
  const groupFiles = $derived(groups.find((g) => g.value === source)?.files ?? [])
  const shown = $derived(filter ? text.split('\n').filter((l) => l.toLowerCase().includes(filter.toLowerCase())).join('\n') : text)

  async function loadFiles() {
    try {
      files = (await api.logs()).files
      if (!groups.find((g) => g.value === source)?.files.length) source = groups.find((g) => g.files.length)?.value ?? source
    } catch (e) {
      logError = errorText(e)
    }
  }

  $effect(() => {
    // Le fichier le plus récent de la source choisie.
    if (!groupFiles.some((f) => f.name === selected)) selected = groupFiles[0]?.name ?? ''
  })

  /** Lecture en cours du journal : une seule à la fois, et la réponse d'un fichier quitté entre-temps est jetée (WEB-04). */
  let textBusy = false

  async function loadText() {
    if (!selected) {
      text = ''
      return
    }
    const file = selected
    if (textBusy) return
    textBusy = true
    try {
      const atBottom = !pre || pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 20
      const got = (await api.logTail(file, 500)).text
      if (file !== selected) return
      text = got
      logError = ''
      if (atBottom) {
        await tick()
        pre?.scrollTo({ top: pre.scrollHeight })
      }
    } catch (e) {
      if (file === selected) logError = errorText(e)
    } finally {
      textBusy = false
      // Changé pendant la lecture : le nouveau fichier tout de suite.
      if (file !== selected) void loadText()
    }
  }

  $effect(() => {
    void selected
    untrack(loadText)
  })

  $effect(() => {
    if (!follow) return
    return untrack(() => poll(loadText, 2000, { immediate: false }))
  })

  async function download() {
    if (!selected) return
    try {
      const full = (await api.logTail(selected, 5000)).text
      const url = URL.createObjectURL(new Blob([full], { type: 'text/plain' }))
      const a = document.createElement('a')
      a.href = url
      a.download = selected.split('/').pop() ?? 'journal.log'
      a.click()
      URL.revokeObjectURL(url)
    } catch (e) {
      notify('error', errorText(e))
    }
  }

  function lineClass(line: string): string {
    return /\b(ERROR|ERR|FATAL)\b/.test(line) ? 'err' : /\bWARN(ING)?\b/.test(line) ? 'warn' : ''
  }

  const LEVELS = $derived(['error', 'info', 'debug'].map((v) => ({ value: v, label: t(`system.logs.levels.${v}`) })))
  const LOG_FIELDS = ['logs.controller', 'logs.avserver', 'logs.inputserver']
  const level = $derived.by(() => {
    const v = LOG_FIELDS.map((id) => value<string>(id))
    return v.every((x) => x === v[0]) ? v[0] : ''
  })

  // Avancé

  let raw = $state<string | null>(null)
  let rawOriginal = $state('')
  let rawError = $state('')
  let rawBusy = $state(false)
  let passwordOpen = $state(false)
  let current = $state('')
  let next = $state('')
  let confirmNext = $state('')

  async function openRaw() {
    if (raw !== null) {
      raw = null
      return
    }
    try {
      rawOriginal = (await api.rawConfig()).text
      raw = rawOriginal
      rawError = ''
    } catch (e) {
      notify('error', errorText(e))
    }
  }

  async function saveRaw() {
    if (raw === null) return
    rawBusy = true
    try {
      await api.updateRawConfig(raw)
      rawOriginal = raw
      rawError = ''
      markRestartPending()
      kyber.loaded = false
      await loadKyber()
      notify('ok', t('system.advanced.saved'))
    } catch (e) {
      rawError = errorText(e)
    } finally {
      rawBusy = false
    }
  }

  async function changePassword(event: SubmitEvent) {
    event.preventDefault()
    if (next !== confirmNext) {
      notify('error', t('system.password.mismatch'))
      return
    }
    try {
      await api.changePassword(current, next)
      current = next = confirmNext = ''
      passwordOpen = false
      notify('ok', t('system.password.changed'))
    } catch (e) {
      notify('error', errorText(e))
    }
  }

  let minBitrate = $state<number | null>(null)
  let port = $state<number | null>(null)
  $effect(() => {
    if (kyber.loaded && minBitrate === null) minBitrate = Number(value('video.minimum_bitrate')) / 1_000_000
    if (kyber.loaded && port === null) port = Number(value('network.port'))
  })

  function choiceHint(id: string): string {
    const f = field(id)
    return f?.kind.type === 'enum' ? (f.kind.options.find((o) => o.value === value(id))?.hint ?? f.help) : (f?.help ?? '')
  }

  // L'état des mises à jour porte des textes du serveur (notes, erreurs) :
  // on le redemande quand la langue change.
  $effect(() => {
    void i18n.lang
    untrack(loadUpdate)
  })

  $effect(() =>
    untrack(() => {
      loadKyber()
      return poll(loadFiles, 15000)
    }),
  )
</script>

<header class="space-head with-tabs">
  <div>
    <span class="lbl">KyberNow Station {status?.admin_version ?? ''} · Kyber {status?.kyber_version ?? KYBER_VERSION}</span>
    <h1>{t('system.title')}</h1>
    <p>{t('system.intro')}</p>
    <nav class="tabs" aria-label={t('system.sections')}>
      <a href="#/systeme/maj" class:current={app.section === 'maj' || !app.section}>{t('system.tabs.updates')}</a>
      <a href="#/systeme/serveur" class:current={app.section === 'serveur'}>{t('system.tabs.server')}</a>
      <a href="#/systeme/journaux" class:current={app.section === 'journaux'}>{t('system.tabs.logs')}</a>
      <a href="#/systeme/avance" class:current={app.section === 'avance'}>{t('system.tabs.advanced')}</a>
    </nav>
  </div>
</header>

<div class="space-body">
  {#if stationRestarting}
    <!-- La Station redémarre (Admin compris) : la page attend son retour. -->
    <section id="redemarrage" class="card feature update" aria-live="polite">
      <div class="update-text">
        <span class="lbl signal">{t('system.station.restarting')}</span>
        <h2 class="disp big">KyberNow Station</h2>
        <p class="lead">{t('system.station.restartingLead')}</p>
      </div>
      <div class="progress" aria-hidden="true"><span></span></div>
    </section>
  {/if}

  <!-- Mises à jour -->
  {#if installing}
    <section id="maj" class="card feature update" aria-live="polite">
      <div class="update-text">
        <span class="lbl signal">{t('system.update.installing')}</span>
        <h2 class="disp big">KyberNow Station {installing}</h2>
        <p class="lead">{t('system.update.installingLead')}</p>
      </div>
      <div class="progress" aria-hidden="true"><span></span></div>
    </section>
  {:else if update?.available && update.latest}
    <section id="maj" aria-labelledby="t-maj" class="card feature update">
      <div class="update-text">
        <span class="lbl signal">{update.prerelease ? t('system.update.prerelease') : t('system.update.newVersion')} · {publishedLabel}</span>
        <h2 id="t-maj" class="disp big">KyberNow Station {update.latest}</h2>
        {#if notes.length}
          <ul>{#each notes as n}<li>{n}</li>{/each}</ul>
        {/if}
        {#if update.page}<a href={update.page} target="_blank" rel="noreferrer">{t('system.update.allNotes')}</a>{/if}
      </div>
      <div class="update-action">
        {#if update.installable}
          <button type="button" class="primary lit" onclick={install}>{t('system.update.installNow')}</button>
          <span>{t('system.update.installHint', { current: update.current })}</span>
          {#if update.install_error}
            <pre class="install-error">{update.install_error}</pre>
          {/if}
        {:else if update.requires_setup || !update.verify_error}
          <a class="ghost" href={update.page ?? '#'} target="_blank" rel="noreferrer">{t('system.update.download', { file: update.setup ?? 'KyberNow-Station-Setup.exe' })}</a>
          <span>{update.verify_error ?? t('system.update.needsSetup')} {t('system.update.youHave', { current: update.current })}</span>
        {:else}
          <!-- Manifeste absent, mal signé, ou d'un autre canal : rien n'est installé. -->
          <span>{t('system.update.refused', { current: update.current })}</span>
          <pre class="install-error">{update.verify_error}</pre>
        {/if}
        {@render channelPicker()}
        {@render rollbackButton()}
      </div>
    </section>
  {:else}
    <section id="maj" aria-labelledby="t-maj" class="card uptodate">
      <div class="card-head">
        <div>
          <h2 id="t-maj">{t('system.update.title')}</h2>
          <span class="sub">
            {#if update?.error}{t('system.update.githubDown', { error: update.error })}{:else}{latestLine}{/if}
          </span>
        </div>
        <button type="button" class="ghost" disabled={checking} onclick={check}>{checking ? t('system.update.checking') : t('system.update.checkNow')}</button>
      </div>
      {#if update?.install_error}
        <!-- Échec signalé après un retour à la version précédente. -->
        <pre class="install-error">{update.install_error}</pre>
      {/if}
      {@render channelPicker()}
      {@render rollbackButton()}
    </section>
  {/if}

  {#snippet rollbackButton()}
    {#if update?.rollback}
      <button type="button" class="ghost rollback" onclick={rollback}>{t('system.update.rollback', { version: update.rollback })}</button>
    {/if}
  {/snippet}

  {#snippet channelPicker()}
    {#if update}
      <div class="channel">
        <span>{t('system.update.channel')}</span>
        <Segmented label={t('system.update.channelLabel')} options={CHANNELS} value={update.channel} disabled={checking} onchange={setChannel} />
      </div>
    {/if}
  {/snippet}

  <!-- Serveur -->
  <section id="serveur" aria-labelledby="t-srv" class="card">
    <div class="card-head">
      <div>
        <h2 id="t-srv">{t('system.server.title')}</h2>
        <span class="state"><span class="dot {serviceLine.dot}"></span>{serviceLine.text}{status?.service.simulated ? ` ${t('system.server.simulated')}` : ''}</span>
        <span class="sub hint" id="station-hint">{t('system.station.restartHint')}</span>
      </div>
      <div class="buttons">
        {#if status?.service.state === 'stopped'}
          <button type="button" class="ghost" disabled={serviceBusy || stationRestarting} onclick={() => service('start')}><Icon name="play" size={15} />{t('system.server.start')}</button>
        {/if}
        <button type="button" class="ghost" disabled={serviceBusy || stationRestarting || !!installing} aria-describedby="station-hint" onclick={restartStation}><Icon name="restart" size={15} />{t('system.station.restart')}</button>
        {#if status?.service.state !== 'stopped'}
          <button type="button" class="ghost" disabled={serviceBusy || stationRestarting} onclick={() => service('stop')}><Icon name="stop" size={15} />{t('system.server.stop')}</button>
        {/if}
      </div>
    </div>
    {#if kyber.loaded && field('network.tray')}
      {@const f = field('network.tray')!}
      <div class="set">
        <div><h3>{t('system.server.trayTitle')}</h3><p>{f.help} {t('system.server.trayNote')}</p></div>
        <Switch label={f.label} checked={!!value('network.tray')} onchange={(v) => setValues({ 'network.tray': v })} />
      </div>
    {/if}
    {#if computer}
      <div class="set">
        <div><h3>{t('system.awake.title')}</h3><p>{t('system.awake.help')}</p></div>
        <Switch label={t('system.awake.title')} checked={computer.awake.session} disabled={computerBusy} onchange={(v) => changeComputer(() => api.setAwake(v))} />
      </div>
      <div class="set">
        <div>
          <h3 id="idle-title">{t('system.idle.title')}</h3>
          <p>{computer.idle.minutes ? t('system.idle.after', { warn: computer.idle.minutes - 2, end: computer.idle.minutes }) : t('system.idle.never')}</p>
          {#if computer.idle.minutes}<p>{t('system.idle.help')}</p>{/if}
        </div>
        <select aria-labelledby="idle-title" value={String(computer.idle.minutes)} disabled={computerBusy} onchange={(e) => changeComputer(() => api.setIdle(Number(e.currentTarget.value)))}>
          {#each computer.idle.choices as minutes (minutes)}
            <option value={String(minutes)}>{minutes ? t('system.idle.minutes', { minutes }) : t('system.idle.off')}</option>
          {/each}
        </select>
      </div>
      {#if computer.startup}
        <div class="set">
          <div><h3>{t('system.startup.title')}</h3><p>{t(computer.startup.with_computer ? 'system.startup.help' : 'system.startup.off')}</p></div>
          <Switch label={t('system.startup.title')} checked={computer.startup.with_computer} disabled={computerBusy} onchange={setStartup} />
        </div>
      {/if}
    {/if}
    {#if wakeLine}
      <div class="set">
        <div>
          <h3>{t('system.wake.title')}</h3>
          <p>{wakeLine.text}</p>
          {#if wakeLine.card}<p class="wake-card">{wakeLine.card}{status?.service.simulated ? ` ${t('system.server.simulated')}` : ''}</p>{/if}
        </div>
        <span class="state"><span class="dot {wakeLine.dot}"></span>{wakeLine.state}</span>
      </div>
    {/if}
    {#if waking}
      <div class="set">
        <div>
          <h3>{t('system.waking.others')}</h3>
          <p>{t(waking.others ? 'system.waking.othersHelp' : 'system.waking.othersOff')}</p>
          {#if lastWake}<p role="status">{lastWake}</p>{/if}
        </div>
        <Switch label={t('system.waking.others')} checked={waking.others} disabled={computerBusy} onchange={(v) => changeComputer(() => api.setWakesOthers(v))} />
      </div>
      {#if waking.computers.length === 0}
        <p class="wake-none">{t('system.waking.none')}</p>
      {:else}
        <div class="set">
          <div><h3><label for="woken-by">{t('system.waking.by')}</label></h3><p>{t('system.waking.byHelp')}</p></div>
          <select id="woken-by" value={waking.by ?? ''} disabled={computerBusy} onchange={(e) => changeComputer(() => api.setWokenBy(e.currentTarget.value || null))}>
            <option value="">{t('system.waking.auto')}</option>
            {#each waking.computers as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
          </select>
        </div>
        {#each waking.computers as c (c.id)}
          <div class="set">
            <div><h3>{t('system.waking.allow', { name: c.name })}</h3><p>{c.from_here ? '' : `${t('system.waking.notYet', { name: c.name })} `}{wakesThis(c)}</p></div>
            <span class="wake-one">
              {#if c.from_here}
                <button type="button" class="ghost" disabled={wakeBusy !== null || !c.allowed || !waking.others} onclick={() => wakeComputer(c.id)}>{t(wakeBusy === c.id ? 'system.waking.sent' : 'system.waking.wake')}</button>
              {/if}
              <button type="button" class="ghost" disabled={computerBusy} onclick={() => changeComputer(() => api.forgetWakeComputer(c.id))}>{t('system.waking.forget')}</button>
              <Switch label={t('system.waking.allow', { name: c.name })} checked={c.allowed} disabled={computerBusy || !waking.others} onchange={(v) => changeComputer(() => api.setWakes(c.id, v))} />
            </span>
          </div>
        {/each}
      {/if}
      {#each waking.forgotten as c (c.id)}
        <div class="set">
          <div><p>{t('system.waking.forgotten', { name: c.name })}</p></div>
          <button type="button" class="ghost" disabled={computerBusy} onclick={() => changeComputer(() => api.setWakes(c.id, true))}>{t('system.waking.restore')}</button>
        </div>
      {/each}
    {/if}
    <div class="kv-grid">
      <div>
        <div class="kv"><span>{t('system.server.gpu')}</span><span>{gpu ? ((gpu.driver ?? status?.gpu?.driver) ? t('system.server.gpuDriver', { name: gpu.name, driver: gpu.driver ?? status?.gpu?.driver }) : gpu.name) : status ? t('system.server.noGpu') : '—'}</span></div>
        {#if encoderLine}
          <div class="kv"><span>{t('system.server.encoder')}</span><span>{encoderLine}</span></div>
        {/if}
        {#if gpu && (gpu.pstate != null || gpu.temperature_c != null || gpu.power_w != null)}
          <div class="kv"><span>{t('system.server.power')}</span><span>{gpu.pstate != null ? (PSTATES[gpu.pstate] ? t(`system.server.pstate.${PSTATES[gpu.pstate]}`) : `P${gpu.pstate}`) : '—'}{gpu.temperature_c != null ? ` · ${gpu.temperature_c} °C` : ''}{gpu.power_w != null ? ` · ${Math.round(gpu.power_w)} W` : ''}</span></div>
        {:else if gpu?.gpu_utilization != null}
          <div class="kv"><span>{t('system.server.load')}</span><span>{gpu.gpu_utilization} %</span></div>
        {/if}
      </div>
      <div>
        <div class="kv"><span>{t('system.server.address')}</span><span class="mono small">{status?.lan_ip ?? '—'}</span></div>
        <div class="kv"><span>{t('system.server.ports')}</span><span class="mono small">{t('system.server.portsValue', { stream: status?.controller.port ?? '—', console: location.port || '443' })}</span></div>
        <div class="kv"><span>{t('system.server.os')}</span><span>{status?.os ?? '—'}</span></div>
      </div>
    </div>
  </section>

  <!-- Journaux -->
  <section id="journaux" aria-labelledby="t-log" class="card logs">
    <div class="card-head">
      <h2 id="t-log">{t('system.logs.title')}</h2>
      <Segmented label={t('system.logs.log')} options={groups.map((g) => ({ value: g.value, label: t(`system.logs.sources.${g.label}`) }))} value={source} onchange={(v) => (source = v)} />
    </div>
    <div class="log-tools">
      <label for="filter" class="sr-only">{t('system.logs.filter')}</label>
      <input id="filter" type="search" placeholder={t('system.logs.filterPlaceholder')} bind:value={filter} />
      {#if groupFiles.length > 1}
        <label for="file" class="sr-only">{t('system.logs.file')}</label>
        <select id="file" bind:value={selected}>{#each groupFiles as f (f.name)}<option value={f.name}>{f.name.split('/').pop()}</option>{/each}</select>
      {/if}
      <button type="button" class="ghost follow" class:on={follow} aria-pressed={follow} onclick={() => (follow = !follow)}><span class="dot" class:live={follow}></span>{t('system.logs.follow')}</button>
      <button type="button" class="ghost" disabled={!selected} onclick={download}><Icon name="download" size={15} />{t('system.logs.download')}</button>
    </div>
    <pre class="mono" bind:this={pre}>{#if logError}<span class="err">{logError}</span>{:else if !selected}<span class="muted">{t('system.logs.empty')}</span>{:else}{#each shown.split('\n') as line}<span class={lineClass(line)}>{line}
</span>{/each}{/if}</pre>
    {#if kyber.loaded}
      <div class="set">
        <div><h3>{t('system.logs.level')}</h3><p>{t('system.logs.levelHelp')}</p></div>
        <Segmented label={t('system.logs.level')} options={LEVELS} value={level} onchange={(v) => setValues(Object.fromEntries(LOG_FIELDS.map((id) => [id, v])))} />
      </div>
    {/if}
  </section>

  <!-- Avancé -->
  <section id="avance" aria-labelledby="t-adv" class="card">
    <div class="card-head">
      <div>
        <h2 id="t-adv">{t('system.advanced.title')}</h2>
        <span class="sub wide">{t('system.advanced.intro')}</span>
      </div>
    </div>
    {#if kyber.loaded}
      {@const encoder = field('video.encoder')}
      {@const backend = field('video.backend')}
      {@const gpuPriority = field('video.gpu_priority')}
      {@const intra = field('video.intra_refresh')}
      {@const listen = field('network.listen_mode')}
      {@const sendQueue = field('network.datagram_send_queue')}
      {#if encoder?.kind.type === 'enum'}
        <div class="set">
          <div><label class="title" for="enc">{t('system.advanced.encoder')}</label><p>{choiceHint('video.encoder')}</p></div>
          <select id="enc" value={value<string>('video.encoder')} onchange={(e) => setValues({ 'video.encoder': e.currentTarget.value })}>
            {#each encoder.kind.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
          </select>
        </div>
      {/if}
      {#if backend?.kind.type === 'enum'}
        <div class="set">
          <div><h3>{t('system.advanced.backend')}</h3><p>{choiceHint('video.backend')}</p></div>
          <Segmented label={t('system.advanced.backend')} options={backend.kind.options.map((o) => ({ value: o.value, label: o.label.replace(/\s*\(.*\)/, '') }))} value={value<string>('video.backend')} onchange={(v) => setValues({ 'video.backend': v })} />
        </div>
      {/if}
      {#if gpuPriority?.kind.type === 'enum'}
        <div class="set">
          <div><h3>{gpuPriority.label}</h3><p>{choiceHint('video.gpu_priority')}</p></div>
          <Segmented label={gpuPriority.label} options={gpuPriority.kind.options} value={value<string>('video.gpu_priority')} onchange={(v) => setValues({ 'video.gpu_priority': v })} />
        </div>
      {/if}
      {#if intra}
        <div class="set">
          <div><h3>{intra.label}</h3><p>{intra.help}</p></div>
          <Switch label={intra.label} checked={!!value('video.intra_refresh')} onchange={(v) => setValues({ 'video.intra_refresh': v })} />
        </div>
      {/if}
      <div class="set">
        <div><label class="title" for="minbr">{t('system.advanced.minBitrate')}</label><p>{field('video.minimum_bitrate')?.help}</p></div>
        <form class="inline-number" onsubmit={(e) => (e.preventDefault(), setValues({ 'video.minimum_bitrate': Math.round((minBitrate ?? 0) * 1_000_000) }))}>
          <input id="minbr" type="number" min="1" max="1000" step="1" bind:value={minBitrate} /><span class="unit">Mbit/s</span>
          <button type="submit" class="ghost small">{t('system.advanced.save')}</button>
        </form>
      </div>
      <div class="set">
        <div><label class="title" for="port">{t('system.advanced.port')}</label><p>{t('system.advanced.portHelp')}</p></div>
        <form class="inline-number" onsubmit={(e) => (e.preventDefault(), confirm(t('system.advanced.confirmPort')) && setValues({ 'network.port': port }))}>
          <input id="port" type="number" min="1024" max="65535" bind:value={port} />
          <button type="submit" class="ghost small">{t('system.advanced.save')}</button>
        </form>
      </div>
      {#if listen?.kind.type === 'enum'}
        <div class="set">
          <div><h3>{listen.label}</h3><p>{choiceHint('network.listen_mode')}</p></div>
          <Segmented label={listen.label} options={listen.kind.options} value={value<string>('network.listen_mode')} onchange={(v) => setValues({ 'network.listen_mode': v })} />
        </div>
      {/if}
      {#if sendQueue?.kind.type === 'enum'}
        <div class="set">
          <div><h3>{sendQueue.label}</h3><p>{choiceHint('network.datagram_send_queue')}</p></div>
          <Segmented label={sendQueue.label} options={sendQueue.kind.options} value={value<string>('network.datagram_send_queue')} onchange={(v) => setValues({ 'network.datagram_send_queue': v })} />
        </div>
      {/if}
      {#each ['auth.basic_enabled', 'auth.jwt_enabled'] as id (id)}
        {@const f = field(id)}
        {#if f}
          <div class="set">
            <div><h3>{f.label}</h3><p>{f.help}{f.caution ? ` ${f.caution}` : ''}</p></div>
            <Switch label={f.label} checked={!!value(id)} onchange={(v) => setValues({ [id]: v })} />
          </div>
        {/if}
      {/each}
    {/if}
    <div class="set">
      <div><h3>{t('system.advanced.config')}</h3><p>{t('system.advanced.configHelp')}</p></div>
      <button type="button" class="ghost" aria-expanded={raw !== null} onclick={openRaw}>{raw === null ? t('system.advanced.openEditor') : t('system.advanced.closeEditor')}</button>
      {#if raw !== null}
        <div class="editor">
          <label for="raw" class="sr-only">{t('system.advanced.editorLabel')}</label>
          <textarea id="raw" rows="18" spellcheck="false" bind:value={raw}></textarea>
          {#if rawError}<div class="notice bad" role="alert"><Icon name="warning" /><span>{rawError}</span></div>{/if}
          <div class="buttons">
            <button type="button" class="ghost" disabled={raw === rawOriginal} onclick={() => (raw = rawOriginal)}>{t('system.advanced.revert')}</button>
            <button type="button" class="ghost" disabled={rawBusy || raw === rawOriginal} onclick={saveRaw}>{rawBusy ? t('system.advanced.saving') : t('system.advanced.save')}</button>
          </div>
        </div>
      {/if}
    </div>
    <div class="set">
      <div><h3>{t('system.lang.title')}</h3><p>{t('system.lang.help')}</p></div>
      <LangChoice />
    </div>
    <div class="set">
      <div><h3>{t('system.password.title')}</h3><p>{t('system.password.help')}</p></div>
      <button type="button" class="ghost" aria-expanded={passwordOpen} onclick={() => (passwordOpen = !passwordOpen)}>{passwordOpen ? t('system.password.cancel') : t('system.password.change')}</button>
      {#if passwordOpen}
        <form class="password" onsubmit={changePassword}>
          <div class="field"><label for="cur">{t('system.password.current')}</label><input id="cur" type="password" required autocomplete="current-password" bind:value={current} /></div>
          <div class="field"><label for="nx">{t('system.password.next')}</label><input id="nx" type="password" minlength="10" required autocomplete="new-password" bind:value={next} /></div>
          <div class="field"><label for="cf">{t('system.password.confirm')}</label><input id="cf" type="password" minlength="10" required autocomplete="new-password" bind:value={confirmNext} /></div>
          <button type="submit" class="ghost">{t('system.password.submit')}</button>
        </form>
      {/if}
    </div>
  </section>
</div>

<style>
  .update {
    display: flex;
    flex-wrap: wrap;
    gap: 24px 36px;
  }

  .update-text {
    flex: 1 1 380px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .lbl.signal {
    color: var(--signal-light);
  }

  .big {
    font-size: 30px;
    font-weight: 650;
    letter-spacing: -0.03em;
  }

  .update ul {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 14px;
    line-height: 1.5;
    color: var(--text-2);
  }

  .update a {
    font-size: 13px;
  }

  .lead {
    font-size: 14.5px;
    line-height: 1.55;
    color: var(--text-2);
    max-width: 56ch;
  }

  .update-action {
    flex: 1 1 260px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    justify-content: center;
    align-items: flex-start;
  }

  .channel {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--faint);
  }

  .uptodate .channel {
    margin-top: 14px;
  }

  .uptodate .rollback {
    margin-top: 10px;
  }

  .install-error {
    margin: 0;
    max-width: 100%;
    /* Pas la hauteur fixe du journal (règle pre ci-dessous). */
    height: auto;
    max-height: 14rem;
    overflow: auto;
    padding: 0.75rem;
    border-radius: 8px;
    background: var(--bad-bg);
    border: 1px solid var(--bad-line);
    color: var(--bad-text);
    font: 12px/1.45 ui-monospace, SFMono-Regular, Menlo, monospace;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .update-action span {
    font-size: 13px;
    line-height: 1.5;
    color: var(--faint);
    max-width: 34ch;
  }

  .progress {
    flex: 1 1 100%;
    height: 3px;
    border-radius: 2px;
    background: rgb(255 255 255 / 0.1);
    overflow: hidden;
  }

  .progress span {
    display: block;
    width: 30%;
    height: 100%;
    background: var(--signal);
    box-shadow: 0 0 8px var(--signal);
    animation: slide 1.6s var(--ease-out) infinite;
  }

  @keyframes slide {
    from {
      translate: -100% 0;
    }
    to {
      translate: 340% 0;
    }
  }

  .uptodate {
    padding-bottom: 12px;
  }

  .card-head .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    color: var(--text-2);
  }

  .card-head .wide {
    max-width: 70ch;
  }

  .card-head .hint {
    max-width: 48ch;
  }

  .set .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    color: var(--text-2);
    white-space: nowrap;
  }

  .set .wake-card,
  .wake-none {
    color: var(--text-2);
  }

  .wake-none {
    font-size: 13.5px;
    margin: 0 0 12px;
  }

  .wake-one {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  @media (max-width: 560px) {
    .wake-one {
      flex-wrap: wrap;
    }
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .kv-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr));
    gap: 0 36px;
    margin: 4px 0 12px;
  }

  .small {
    font-size: 12.5px;
  }

  .logs {
    padding-bottom: 12px;
  }

  .logs .card-head {
    align-items: center;
  }

  .log-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    margin-bottom: 12px;
  }

  .log-tools input {
    flex: 1 1 240px;
    height: 36px;
    font-size: 13px;
  }

  .log-tools select {
    height: 36px;
    font-size: 13px;
  }

  .follow.on {
    box-shadow: inset 0 0 0 1px rgb(154 140 255 / 0.55);
    color: var(--signal-light);
  }

  pre {
    height: 260px;
    margin: 0 0 6px;
    overflow: auto;
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--ink-0);
    box-shadow: inset 0 0 0 1px var(--line);
    font-size: 11.5px;
    line-height: 1.75;
    color: var(--muted);
    white-space: pre;
  }

  pre .warn {
    color: var(--warn-text);
  }

  pre .err {
    color: var(--bad-text);
  }

  .inline-number {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .inline-number input {
    width: 110px;
    height: 36px;
  }

  .unit {
    font-size: 13px;
    color: var(--faint);
  }

  .editor,
  .password {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .editor textarea {
    width: 100%;
    resize: vertical;
  }

  .editor .buttons {
    justify-content: flex-end;
  }

  .password {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr));
    align-items: end;
  }
</style>
