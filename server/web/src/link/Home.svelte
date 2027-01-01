<!--
  Accueil (docs/link-ui.md) : à côté du bloc, l'état de l'ordinateur, son nom,
  l'écran que la session demandera, « Se connecter », les réglages et le
  profil. Ce que sait ce navigateur a sa fenêtre. Ordinateur
  prêté à un ami (docs/pret.md) : « Prêté à Léa » et « Reprendre
  l'ordinateur » à la place de « Se connecter ».
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { poll } from '../lib/poll'
  import { backend, type Info, type Live } from './backend'
  import { supportedCodecs, type CodecSupport } from './engine'
  import { choose, preferredProtocol } from './plan'
  import { offer, probeAtLoad } from './pyrowave/state.svelte'
  import { canFullscreen, isIsolated, measureRefresh, screenMode } from './device'
  import { isCustom, pickProfile, PROFILES, type Prefs, type Profile } from './prefs'
  import { Button, Choice, Dot, Icon } from '$cristal'
  import Know from './Know.svelte'
  import { room, show } from './dive.svelte'
  import Settings from './Settings.svelte'
  import { micAvailable } from './micro.svelte'
  import { w } from './text'
  import { t } from '../lib/i18n/index.svelte'
  import { tName } from './names'
  import { adminLend, type LendView } from '../lib/api'
  import { errorText } from '../lib/store.svelte'
  import { countdown, isLent, lentLine, takingBack } from '../lib/lend'

  let {
    hostname,
    prefs = $bindable(),
    notice = '',
    onConnect,
    onSignedOut,
    onJoin,
  }: { hostname: string; prefs: Prefs; notice?: string; onConnect: () => void; onSignedOut: () => void; onJoin: () => void } = $props()

  let live = $state<Live | null>(null)
  let info = $state<Info | null>(null)
  let codecs = $state<CodecSupport[] | null>(null)
  let codecError = $state(false)
  let refresh = $state(60)
  let sheet = $state<'' | 'settings' | 'know'>('')
  let settingsButton: HTMLButtonElement | null = $state(null)
  let settingsLink: HTMLButtonElement | null = $state(null)
  let knowButton: HTMLButtonElement | null = $state(null)
  /** Le prêt de l'ordinateur (`GET /api/lend`), quand la Station le connaît. */
  let lend = $state<LendView | null>(null)
  let lendBusy = $state(false)
  let lendError = $state('')
  let now = $state(Date.now() / 1000)
  const lent = $derived(isLent(lend) ? lend : null)
  const noticeAt = $derived(takingBack(lend))

  const wanted = $derived(screenMode(refresh, prefs))
  // PyroWave : jamais pris par Auto ; offert si l'ordinateur le propose et que ce navigateur le décode.
  const plan = $derived(codecs ? choose(prefs, wanted, codecs, undefined, offer(info)) : null)
  const mode = $derived(plan?.codec === 'h264' ? plan.mode : wanted)
  // Lu une fois le moteur chargé (avec les formats) : corrigé, il change le transport en tactile.
  const protocol = $derived(codecs ? preferredProtocol() : null)
  /** Ce navigateur ne lit pas le format demandé, ou aucun. */
  const reads = (codec: string) => !!codecs?.some((c) => c.codec === codec)
  const unreadable = $derived(!!codecs && (!codecs.length || (prefs.codec === 'hevc' && !reads('hevc'))))
  const blocked = $derived(!isIsolated ? 'isolation' : codecError ? 'engine' : unreadable ? 'format' : null)
  const custom = $derived(isCustom(prefs))
  // Le bloc s'éteint avec le serveur d'image.
  $effect(() => {
    room.life = codecError ? 0 : 1
  })

  /** L'écran que la session demandera : celui de cet appareil, si l'ordinateur sait en créer un. */
  /** Avec PyroWave, la définition ramenée s'il le faut (docs/pyrowave.md, « Définition ramenée »). */
  const shown = $derived(plan?.pyrowave?.mode ?? mode)
  const displayText = $derived.by(() => {
    if (!prefs.virtualDisplay || info?.virtual_display.available === false) return t('web.home.displaysAsIs')
    // L'écran entier, le plus souvent ; la page, quand elle en a la taille (tablette, app sur l'écran d'accueil).
    const page = Math.abs(shown.width - innerWidth * devicePixelRatio) < 3 && Math.abs(shown.height - innerHeight * devicePixelRatio) < 3
    return page ? w('displayAtHzSizedFor', { definition: `${shown.width} × ${shown.height}`, hz: shown.refresh }) : t('web.home.displaySized', { width: shown.width, height: shown.height, refresh: shown.refresh })
  })

  /** Le nom peut passer à la ligne après un point (« pc-salon.home »), pas au milieu d'un mot. */
  const displayName = $derived(hostname.replace(/([._])/g, '$1\u200b'))
  const profileNote = $derived(custom ? t('web.profile.customNote') : w(`profileHelp.${PROFILES.indexOf(prefs.profile)}`))

  /** L'accueil est encore à l'écran : une réponse arrivée après le démontage est jetée (WEB-12). */
  let alive = true

  async function loadPreview() {
    const width = Math.min(1920, Math.round(window.innerWidth * (window.devicePixelRatio || 1)))
    const next = await backend.preview(width).catch(() => null)
    if (next && !alive) {
      URL.revokeObjectURL(next.url)
      return
    }
    if (next) show(next.url)
  }

  async function loadState() {
    const [l, i] = await Promise.all([backend.live().catch(() => null), backend.info().catch(() => null)])
    if (!alive) return
    live = l
    if (i) info = i
    // PyroWave proposé par la Station : la sonde de ce navigateur, une fois par page (WEB-17).
    if (i?.pyrowave?.available) probeAtLoad()
    if (i?.lend?.available) lend = await adminLend.view().catch(() => lend)
  }

  /** « Reprendre l'ordinateur » (préavis de 2 min pour l'ami), ou « Reprendre tout de suite ». */
  async function takeBack(right: boolean) {
    lendBusy = true
    lendError = ''
    try {
      lend = await adminLend.takeBack(right)
    } catch (e) {
      lendError = errorText(e)
    } finally {
      lendBusy = false
    }
  }

  // Le préavis compte à la seconde, et l'état est relu plus souvent pendant un prêt.
  $effect(() => {
    if (!lent) return
    const tick = setInterval(() => (now = Date.now() / 1000), 1000)
    const reread = setInterval(loadState, 3000)
    return () => {
      clearInterval(tick)
      clearInterval(reread)
    }
  })

  function loadCodecs() {
    codecError = false
    supportedCodecs()
      .then((c) => (codecs = c))
      .catch(() => (codecError = true))
  }

  onMount(() => {
    measureRefresh().then((hz) => (refresh = hz))
    loadCodecs()
    // Relevés en pause onglet masqué (WEB-12 : la capture de l'écran coûte à la Station).
    const stops = [poll(loadState, 8000), poll(loadPreview, 30000)]
    return () => {
      alive = false
      for (const stop of stops) stop()
    }
  })

  function connect() {
    if (blocked === 'isolation') {
      location.reload()
      return
    }
    if (blocked === 'format') {
      prefs.codec = 'h264'
      return
    }
    if (blocked === 'engine') {
      // Le moteur se recharge : Kyber a pu repartir entre-temps.
      loadCodecs()
      return
    }
    // Le plein écran se demande dans le clic lui-même.
    if (prefs.fullscreen && canFullscreen && !document.fullscreenElement) {
      document.documentElement.requestFullscreen({ navigationUI: 'hide' }).catch(() => {})
    }
    onConnect()
  }

  /** Pourquoi on ne peut pas se connecter, et ce qui peut l'arranger. */
  const wrong = $derived(
    blocked === 'isolation'
      ? { title: w('thisPageCouldntGetReady'), text: w('thePictureNeedsItTo'), act: w('reloadThePage') }
      : blocked === 'engine'
        ? { title: w('theComputerIsntResponding'), text: w('itsPictureServerHasStopped'), act: t('web.home.retry') }
        : blocked === 'format'
          ? { title: w('thisBrowserCantReadThe'), text: w('tryTheH264Format'), act: reads('h264') ? w('switchToH264') : '' }
          : null,
  )
  const profiles = $derived([...PROFILES.map((p, i) => ({ value: p as string, label: w(`profiles.${i}`) })), ...(custom ? [{ value: 'custom', label: t('web.profile.custom') }] : [])])
</script>

<nav class="corner"><Button kind="bare" onclick={onJoin}>{w('joinWithACode')}</Button><Button kind="bare" href="/">{w('openAdmin')}</Button></nav>
<main class="col">
  {#if notice}<p class="said" role="status"><Icon name="ok" />{notice}</p>{/if}
  <p class="state">
    <Dot state={codecError ? 'alert' : lent || live ? 'waiting' : 'on'} />
    <b>{codecError ? w('notResponding') : lent ? lentLine(lent) : live ? t('web.home.live', { name: live.name }) : codecs || !isIsolated ? w('online') : t('web.home.searching')}</b>
    {#if info?.os}<span class="kn-second">{info.os}</span>{/if}
  </p>
  <h1>{displayName}</h1>
  {#if wrong}
    <div class="wrong" role="alert">
      <b>{wrong.title}</b>
      <p>{wrong.text}</p>
    </div>
  {:else}
    <p class="kn-second">{displayText}</p>
  {/if}
  {#if lendError}<p class="kn-error" role="alert">{lendError}</p>{/if}
  <div class="acts">
    {#if lent}
      <!-- Ordinateur prêté : le reprendre (préavis de 2 min), ou tout de suite pendant le préavis. Même quand l'image ne vient pas. -->
      <Button kind="primary" size="large" disabled={lendBusy || lent.state === 'ending'} onclick={() => takeBack(noticeAt !== null)}>{t(noticeAt !== null ? 'lend.host.takeBackNow' : 'lend.host.takeBack')}</Button>
    {/if}
    {#if wrong}
      {#if wrong.act}<Button kind={lent ? 'outline' : 'primary'} size="large" onclick={connect}>{wrong.act}</Button>{/if}
      {#if blocked === 'engine'}<Button size="large" href="/">{w('openAdmin')}</Button>{/if}
    {:else}
      {#if !lent}<Button kind="primary" size="large" onclick={connect}>{w('connect')}</Button>{/if}
      <Button size="large" bind:el={settingsButton} aria-label={tName('web.home.settingsFor', 'name', hostname)} onclick={() => (sheet = 'settings')}>{w('settings')}</Button>
    {/if}
  </div>
  {#if noticeAt !== null}<p class="kn-second" role="timer">{t('lend.host.takingBack', { time: countdown(noticeAt - now) })}</p>{/if}
  {#if !wrong}
    <div class="profile">
      <div class="pick"><Choice label={w('profile')} options={profiles} value={custom ? 'custom' : prefs.profile} onpick={(v) => (v === 'custom' ? (sheet = 'settings') : pickProfile(prefs, v as Profile))} /></div>
      <p class="kn-second">{profileNote}</p>
    </div>
  {/if}
  <p class="more">
    {#if wrong}<button type="button" class="link" bind:this={settingsLink} onclick={() => (sheet = 'settings')}>{w('settings')}</button>
    {:else}{micAvailable() ? t('cristal.web.noHdrCamera') : w('inABrowserNoHdr')}{/if}
    <button type="button" class="link" bind:this={knowButton} onclick={() => (sheet = 'know')}>{w('whatThisBrowserCanDo')}</button>
  </p>
</main>

<Settings open={sheet === 'settings'} from={() => settingsButton ?? settingsLink} bind:prefs {hostname} {mode} {plan} {codecs} {protocol} blocked={!!blocked} {info} onClose={() => (sheet = '')} onKnow={() => (sheet = 'know')} {onSignedOut} />
<Know open={sheet === 'know'} from={() => knowButton ?? settingsButton ?? settingsLink} {codecs} {info} {plan} {protocol} {mode} onClose={() => (sheet = '')} />
