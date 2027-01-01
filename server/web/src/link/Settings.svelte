<!--
  Réglages (docs/link-ui.md) : le quotidien d'abord, comme dans les maquettes de la 0.90 ; ce qu'on règle rarement
  (écran virtuel, débit, transport, micro, statistiques, Station) sous « Tous les réglages ». Gardés dans ce navigateur.
-->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Choice, Field, Icon, Surface, Toggle } from '$cristal'
  import { i18n, setLangChoice, t, type LangChoice } from '../lib/i18n/index.svelte'
  import type { Info } from './backend'
  import { deviceKind, isAppleDevice, isFirefox, isStandalone, isTouch, type Mode } from './device'
  import { fit, screenMode, sizeChosen, type Size } from './size'
  import { stationIsMac } from './keyswap'
  import type { CodecSupport } from './engine'
  import type { Plan } from './plan'
  import { choose, MAX_MBPS, MAX_MBPS_PYROWAVE, MIN_MBPS, viaRelay, websocketReason } from './plan'
  import { whyText } from './pyrowave/state.svelte'
  import { type Codec, type MouseMode, type Prefs, type TouchMode, type Transport } from './prefs'
  import { sessionMenu, setSessionMenu, type SessionMenu } from './floatmenu.svelte'
  import { listMicrophones, micAvailable, micOn, probeMicrophone, setMicOn, type MicDevice } from './micro.svelte'
  import Stats from './Stats.svelte'
  import StationPanel from './StationPanel.svelte'
  import { logout } from './backend'
  import { setSounds, sounds } from '../lib/sounds.svelte'
  import { load, tx } from '$cristal/texts'
  import { w } from './text'
  import { downloadJournal } from './journal'

  let {
    open,
    from,
    prefs = $bindable(),
    hostname,
    mode,
    plan,
    codecs,
    protocol,
    blocked,
    info,
    screen = false,
    onClose,
    onKnow,
    onSignedOut,
  }: {
    open: boolean
    from: () => Element | null | undefined
    prefs: Prefs
    hostname: string
    mode: Mode
    plan: Plan | null
    codecs: CodecSupport[] | null
    protocol: 'kymux' | 'websocket' | null
    blocked: boolean
    info: Info | null
    /** Ouvert depuis le relais, au nom d'un compte : rien n'est gardé, et rien de la Station ne se règle d'ici. */
    screen?: boolean
    onClose: () => void
    onKnow: () => void
    onSignedOut: () => void
  } = $props()

  // Les mots de « Définition » sont ceux des apps : lus avec le panneau.
  let words = $state(false)
  $effect(() => {
    const lang = i18n.lang
    // Hors de l'effet : charger touche aux textes qu'il lirait, et il repartirait sans fin.
    if (open) untrack(() => void load(['settings'], lang).then(() => (words = true)))
  })

  /** « Définition » : ce que l'écran créé par l'ordinateur mesure. Gardée sur cet appareil. */
  const size = $derived(sizeChosen(prefs))
  const own = $derived(screenMode(mode.refresh, { size: 'match', custom: null }))
  /** Ce qui sera demandé, même pendant une session qui a encore l'ancienne taille. */
  const next = $derived(codecs ? choose(prefs, screenMode(mode.refresh, prefs), codecs, protocol ?? undefined).mode : screenMode(mode.refresh, prefs))
  const resize = (width: number, height: number) => (prefs.custom = fit(width, height))
  function pickSize(v: Size) {
    if (v === 'custom' && !prefs.custom) resize((own.width * 75) / 100, (own.height * 75) / 100)
    prefs.size = v
  }

  /** PyroWave dans « Format vidéo » (docs/link-ui.md, « PyroWave ») : montré seulement quand
   * l'ordinateur le connaît, inactif avec sa raison s'il ne le propose pas ou que ce navigateur ne le
   * décode pas ; jamais pris par Auto (un navigateur ne sait pas s'il est relié par câble). */
  const pyroKnown = $derived(!!info?.pyrowave)
  const pyroReason = $derived((pyroKnown && whyText(info, hostname)) || '')
  // Choisi mais plus offert : le choix est gardé (il revient avec l'ordinateur qui le propose), Auto s'applique.
  const pyroChosen = $derived(prefs.codec === 'pyrowave' && !!plan?.pyrowave)
  const formatHelp = $derived.by(() => {
    if (pyroChosen) return t('web.settings.pyrowaveHelp')
    const auto = isFirefox ? t('web.settings.formatFirefox') : w('steamChoices.autoUsesHevcWhenThe')
    if (!pyroKnown) return auto
    if (pyroReason) return `${auto} ${pyroReason}`
    return prefs.codec === 'auto' ? `${auto} ${t('web.settings.pyrowaveAutoNote')}` : auto
  })
  const formatName = (p: Plan) => (p.codec === 'pyrowave' ? 'PyroWave' : p.codec === 'hevc' ? 'HEVC' : 'H.264')
  /** « Ctrl agit comme ⌘ » : face à une Station Mac, pour un clavier de PC (un clavier d'Apple a sa touche ⌘). */
  const controlAsCommand = $derived(stationIsMac(info?.os) && !isAppleDevice)
  /** Chemin de l'image dans ce navigateur, et pourquoi (relu quand le moteur
   * est chargé : `plan` arrive avec lui). */
  const pathText = $derived.by(() => {
    void plan
    const reason = websocketReason()
    return reason === 'relay'
      ? t('web.settings.pathRelay')
      : reason === 'touch'
        ? t('web.settings.pathTouch')
        : reason === 'webkit'
          ? t('web.settings.pathWebkit')
          : reason === 'firefox'
            ? t('web.settings.pathFirefox')
            : reason === 'unsupported'
              ? t('web.settings.pathUnsupported')
              : t('web.settings.pathDirect')
  })

  /** « Micro » (docs/link-ui.md) : seulement quand ce navigateur et le moteur savent l'envoyer.
   * Un micro choisi absent reste dans la liste (il revient quand on le rebranche). */
  let micDevices = $state<MicDevice[]>([])
  const micListed = $derived(
    prefs.micDevice && !micDevices.some((d) => d.id === prefs.micDevice) ? [...micDevices, { id: prefs.micDevice, label: t('micro.app_setting') }] : micDevices,
  )
  async function refreshMics() {
    if (!micAvailable()) return
    micDevices = await listMicrophones()
  }
  probeMicrophone().then(refreshMics)

  onMount(() => {
    navigator.mediaDevices?.addEventListener?.('devicechange', refreshMics)
    return () => navigator.mediaDevices?.removeEventListener?.('devicechange', refreshMics)
  })
  /** Ce qu'on règle rarement, sous le reste. */
  let more = $state(false)
  async function signOut() {
    await logout()
    onClose()
    onSignedOut()
  }
</script>

{#snippet toggle(title: string, help: string, on: boolean, change: (v: boolean) => void)}<div class="set"><div><b>{title}</b>{#if help}<p>{help}</p>{/if}</div><Toggle label={title} {on} onchange={change} /></div>{/snippet}

<Surface {open} onclose={onClose} {from} labelledby="t-reg" class="sheet-side" focus=".shut" items="header > *, .set, .two">
  <header><h2 id="t-reg">{w('settings')}</h2><button type="button" class="shut" aria-label={t('web.settings.close')} onclick={onClose}><Icon name="non" /></button></header>
  <p class="kn-second kept">{screen ? t('cristal.fromRelay.nothingKept') : w('keptInThisBrowser')}</p>
  <div class="rows">
    <div class="set">
      <div><b>{w('steamChoices.videoFormat')}</b><p>{formatHelp}</p></div>
      <Choice
        label={w('steamChoices.videoFormat')}
        options={[{ value: 'auto', label: 'Auto' }, { value: 'hevc', label: 'HEVC' }, { value: 'h264', label: 'H.264' }, ...(pyroKnown ? [{ value: 'pyrowave', label: 'PyroWave', why: pyroReason || undefined }] : [])]}
        value={prefs.codec === 'pyrowave' && (!pyroKnown || pyroReason) ? 'auto' : prefs.codec}
        onpick={(v) => {
          prefs.codec = v as Codec
          // Le débit réglé à la main pour HEVC serait un plafond bien trop bas pour PyroWave.
          if (v === 'pyrowave' && prefs.bitrate !== null && prefs.bitrate <= MAX_MBPS) prefs.bitrate = null
        }}
      />
      {#if pyroChosen && plan?.pyrowave}
        <p>{plan.pyrowave.warning === 'relay' || viaRelay() ? t('web.settings.pyrowaveWarnRelay') : t('web.settings.pyrowaveWarnNetwork')}{#if plan.yuv444}{' '}{t('web.settings.pyrowave444')}{/if}</p>
      {/if}
    </div>
    {#if isTouch}
      <div class="set">
        <div><b>{t('web.settings.touch')}</b><p>{prefs.touch === 'trackpad' ? t('web.settings.trackpadDesc') : t('web.settings.directDesc')}</p></div>
        <Choice label={t('web.settings.touch')} options={[{ value: 'trackpad', label: t('web.settings.trackpad') }, { value: 'direct', label: t('web.settings.direct') }]} value={prefs.touch} onpick={(v) => (prefs.touch = v as TouchMode)} />
      </div>
    {:else}
      <div class="set">
        <div><b>{w('steamChoices.mouse')}</b><p>{w('steamChoices.ctrlAltShiftShowsThe')}</p></div>
        <Choice label={w('steamChoices.mouse')} options={(['auto', 'bureau', 'jeu'] as MouseMode[]).map((v, i) => ({ value: v, label: w(`steamChoices.souris.${i}`) })).slice(screen ? 1 : 0)} value={prefs.mouse} onpick={(v) => (prefs.mouse = v)} />
      </div>
    {/if}
    {@render toggle(w('steamChoices.fullScreen'), w('steamChoices.thePictureFillsTheScreen'), prefs.fullscreen, (v) => (prefs.fullscreen = v))}
    {@render toggle(w('steamChoices.sound'), w('steamChoices.theComputersSoundInStereo'), prefs.audio, (v) => (prefs.audio = v))}
    {@render toggle(w('steamChoices.sharedClipboard'), w('steamChoices.theBrowserAsksForPermission'), prefs.clipboard, (v) => (prefs.clipboard = v))}
    <div class="set">
      <div><b>{w('steamChoices.language')}</b><p>{w('steamChoices.autoFollowsThisBrowsersLanguage')}</p></div>
      <Choice label={w('steamChoices.language')} options={[{ value: 'auto', label: t('common.langAuto') }, { value: 'fr', label: t('common.langFr') }, { value: 'en', label: t('common.langEn') }]} value={i18n.choice} onpick={(v) => setLangChoice(v as LangChoice)} />
    </div>
    <div class="two">
      <Button icon="oeil2" onclick={onKnow}>{w('whatThisBrowserCanDo')}</Button>
      <Button kind="bare" icon="telecharger" title={t('web.settings.journalHelp')} onclick={() => downloadJournal(info?.station?.version ?? '', i18n.lang === 'en')}>{w('steamChoices.downloadTheLog')}</Button>
    </div>
    {#if !screen}<div class="set last"><div><b>{w('steamChoices.signOutOfAdmin')}</b><p>{w('steamChoices.thisBrowserWillAskFor')}</p></div><Button size="small" onclick={signOut}>{w('steamChoices.signOutOfAdmin')}</Button></div>{/if}

    <!-- Les maquettes montrent le quotidien ; ce qu'on règle rarement vient dessous. -->
    <div class="rest">
      <Button aria-expanded={more} onclick={() => (more = !more)}>{t(more ? 'cristal.web.less' : 'cristal.web.more')}</Button>
      {#if more}
        <h3>{t('common.general')}</h3>
        {@render toggle(t('common.sounds'), t('common.soundsHelp'), sounds.on, setSounds)}

        <h3>{t('web.settings.picture')}</h3>
        {@render toggle(t('web.settings.virtualDisplay'), info && !info.virtual_display.available ? t('web.settings.virtualMissing') : t('web.settings.virtualHelp'), prefs.virtualDisplay, (v) => (prefs.virtualDisplay = v))}
        {#if words}
          <div class="set">
            <div><b>{tx('settings', 'setting.def.label')}</b><p>{t(prefs.virtualDisplay && info?.virtual_display.available !== false ? 'web.settings.sizeHelp' : 'web.settings.sizeNeeds', { width: next.width, height: next.height })}</p></div>
            <Choice label={tx('settings', 'setting.def.label')} options={(['match', 'max4k', 'custom'] as Size[]).map((value, i) => ({ value, label: tx('settings', `value.def.${i}`) }))} value={size} onpick={(v) => pickSize(v as Size)} />
            {#if size === 'custom'}
              <div class="custom">
                <Field label={tx('settings', 'customResolution.width')} class="kn-code-text" inputmode="numeric" value={String(prefs.custom?.width ?? '')} onchange={(e) => (e.currentTarget.value = String(resize(Number(e.currentTarget.value), prefs.custom!.height).width))} />
                <Field label={tx('settings', 'customResolution.height')} class="kn-code-text" inputmode="numeric" value={String(prefs.custom?.height ?? '')} onchange={(e) => (e.currentTarget.value = String(resize(prefs.custom!.width, Number(e.currentTarget.value)).height))} />
                <div>{#each [75, 50] as n (n)}<Button size="small" onclick={() => resize((own.width * n) / 100, (own.height * n) / 100)}>{t('web.settings.sizeShare', { n })}</Button>{/each}</div>
              </div>
            {/if}
          </div>
        {/if}
        <div class="set">
          <div><b>{t('web.settings.bitrate')}</b><p>{prefs.bitrate ? t('web.settings.bitrateManual') : t('web.settings.bitrateAuto')}{#if !prefs.bitrate && plan}{` : ${plan.mbps} Mbit/s, ${formatName(plan)}${plan.yuv444 ? ' 4:4:4' : ''}`}{/if}</p></div>
          <Choice label={t('web.settings.bitrate')} options={[{ value: 'auto', label: t('web.settings.auto') }, { value: 'manual', label: t('web.settings.manual') }]} value={prefs.bitrate ? 'manual' : 'auto'} onpick={(v) => (prefs.bitrate = v === 'auto' ? null : (plan?.mbps ?? 40))} />
          {#if prefs.bitrate}<div class="range"><input type="range" min={MIN_MBPS} max={pyroChosen ? MAX_MBPS_PYROWAVE : MAX_MBPS} step={pyroChosen ? 50 : 5} bind:value={prefs.bitrate} aria-label={t('web.settings.bitrateAria')} /><span class="kn-code-text">{prefs.bitrate} Mbit/s</span></div>{/if}
          {#if plan?.pyrowave?.lowered}<p>{t('web.settings.pyrowaveLowered', { width: plan.pyrowave.lowered.width, height: plan.pyrowave.lowered.height, mbps: plan.pyrowave.lowered.mbps })}</p>{/if}
        </div>

        <h3>{t('web.settings.controls')}</h3>
        {#if isTouch}
          {@render toggle(t('web.settings.autoKeyboard'), t('web.settings.autoKeyboardHelp'), prefs.autoKeyboard, (v) => (prefs.autoKeyboard = v))}
        {:else}
          <!-- « Menu de session » (docs/link-ui.md, « Bouton flottant ») : retenu pour cet ordinateur dans ce navigateur. -->
          <div class="set">
            <div><b>{t('web.settings.sessionMenu')}</b><p>{t('web.settings.sessionMenuHelp')}</p></div>
            <Choice label={t('web.settings.sessionMenu')} options={[{ value: 'bar', label: t('web.settings.sessionMenuBar') }, { value: 'button', label: t('web.settings.sessionMenuButton') }]} value={sessionMenu(hostname)} onpick={(v) => setSessionMenu(hostname, v as SessionMenu)} />
          </div>
        {/if}
        <!-- Face à une Station Mac seulement : allumé tant qu'on ne l'a pas éteint (docs/link-ui.md). -->
        {#if controlAsCommand}{@render toggle(t('web.settings.controlAsCommand'), t('web.settings.controlAsCommandHelp'), prefs.controlAsCommand, (v) => (prefs.controlAsCommand = v))}{/if}

        {#if micAvailable()}
          <h3>{t('micro.label')}</h3>
          {@render toggle(t('micro.label'), t('micro.setting_help'), micOn(hostname), (v) => setMicOn(hostname, v))}
          <div class="set">
            <div><b>{t('micro.app_setting')}</b></div>
            <label class="field pick"><span class="kn-sr">{t('micro.app_setting')}</span><select value={prefs.micDevice} onchange={(e) => (prefs.micDevice = e.currentTarget.value)}><option value="">{t('micro.system_default')}</option>{#each micListed as d (d.id)}<option value={d.id}>{d.label}</option>{/each}</select></label>
          </div>
          {@render toggle(t('micro.echo'), t('micro.echo_help'), prefs.micProcessing, (v) => (prefs.micProcessing = v))}
        {/if}

        <h3>{t('web.settings.network')}</h3>
        <div class="set">
          <div><b>{t('web.settings.transport')}</b><p>{t('web.settings.transportHelp')}{#if prefs.transport === 'auto'}{' '}{t('web.settings.transportAuto')}{/if}</p></div>
          <Choice label={t('web.settings.transport')} options={[{ value: 'auto', label: t('web.settings.auto') }, { value: 'rapide', label: t('web.settings.fast') }, { value: 'fiable', label: t('web.settings.reliable') }]} value={prefs.transport} onpick={(v) => (prefs.transport = v as Transport)} />
        </div>
        <div class="set"><div><b>{t('web.settings.path')}</b><p>{pathText}</p></div></div>

        {#if !screen}
          <h3>{t('web.settings.stats')}</h3>
          <Stats {info} />

          <h3>{t('web.settings.station')}</h3>
          <StationPanel {info} />
        {/if}

        {#if isTouch && (deviceKind() === 'phone' || !isStandalone)}
          <h3>{t('web.settings.thisApp')}</h3>
          {#if deviceKind() === 'phone'}<div class="set"><div><b>{t('web.settings.rotateTitle')}</b><p>{t('web.settings.rotate')}</p></div></div>{/if}
          {#if !isStandalone}<div class="set"><div><b>{t('web.settings.homeScreenTitle')}</b><p>{t('web.settings.homeScreen')}</p></div></div>{/if}
        {/if}
      {/if}
    </div>
  </div>
</Surface>
