<!--
  Réglages de l'app : version, langue, ouverture à l'ouverture de session
  (sans fenêtre, dans l'icône près de l'horloge), canal des mises à jour,
  recherche et installation ; ce PC (ce que sa carte graphique décode, vérifié au
  lancement, son écran, son son) et « Sur batterie », qui vaut pour toutes
  les sessions.

  « Comptes » (docs/link-ui.md « Comptes KyberNow ») : chaque compte connecté (nom, e-mail, relais),
  « Gérer le compte » (sa page sur le relais, dans le navigateur) et « Se déconnecter » (confirmé :
  ses ordinateurs quittent cet appareil, les appairés restent) ; « Ajouter un compte » demande d'abord
  le relais (share.kybernow.app proposé, ou « Un autre relais… » tapé), puis la page du relais s'ouvre.
  « Un autre relais… » est vérifié pendant la frappe (docs/relais-prive-et-sso.md, 1) : 450 ms après la dernière
  touche, `account_probe` (`account::probe` du cœur) ; « Continuer » seulement pour un relais avec des comptes.
  Relais sans comptes à appareils approuvés (docs/relais-prive-et-sso.md, 3) : « Demander l'accès » sous l'aide
  (`account_request_access`), puis la décision du gestionnaire relue toutes les 5 s, 10 minutes au plus, tant que les
  réglages sont ouverts (`account_access_status`) ; en bas de « Comptes », « Code de cet appareil : {code} » (textes
  du cœur, le code sélectionnable).
  L'app ne crée ni ne supprime de compte : la page du compte le fait.

  « Revoir l'accueil » (docs/link-ui.md « Accueil et compte KyberNow ») : les trois écrans du premier lancement.

  « Raccourcis » (docs/link-ui.md « Raccourcis »), avant « À propos » : « Voir les raccourcis » ouvre la liste du cœur
  (toute la liste : une session face à un PC, puis une partie PlayStation), centrée sur la fenêtre ; « Rappel à chaque
  session » (allumé par défaut) : l'avis bref en bas de l'image à l'ouverture d'une session. Textes du cœur.
-->
<script lang="ts">
  import Sheet from './lib/Sheet.svelte'
  import ShortcutsPanel from './lib/ShortcutsPanel.svelte'
  import { onDestroy, onMount } from 'svelte'
  import Icon from './lib/Icon.svelte'
  import Mark from './lib/Mark.svelte'
  import Segmented from './lib/Segmented.svelte'
  import Switch from './lib/Switch.svelte'
  import type { AccessRequest, AccountView, AppInfo, Battery, DeviceCode, MicSettings, RelayProbe, ShortcutSheet, ShortcutTexts, ThisPc, Update } from './lib/api'
  import { invoke, values } from './lib/api'
  import { setLang, t } from './lib/i18n/index.svelte'

  let {
    update,
    progress,
    thisPc,
    battery,
    check: checkOnOpen = false,
    accounts = [],
    signingIn = false,
    signInError = null,
    lastRelay = null,
    onsignin,
    oncancelsignin,
    onbattery,
    onclose,
    oninstall,
    onwelcome,
  }: {
    update: Update | null
    progress: number | null
    thisPc: ThisPc | null
    battery: Battery
    /** Ouverts par « Rechercher des mises à jour » (menu de l'icône) : la recherche part tout de suite. */
    check?: boolean
    /** Les comptes KyberNow connectés sur ce PC. */
    accounts?: AccountView[]
    /** « Connexion au compte… » : la page du relais est ouverte, l'app attend son retour. */
    signingIn?: boolean
    /** Le refus de la dernière connexion (retour de la page du relais). */
    signInError?: string | null
    /** « Dernier relais » (sans compte, pas share.kybernow.app) : « Se connecter à {relais} » ouvre sa page directement. */
    lastRelay?: { relay: string; label: string } | null
    /** Ouvre la page de connexion du relais (`null` : le relais public) ; rend le refus, ou `null`. */
    onsignin: (relay: string | null) => Promise<string | null>
    oncancelsignin: () => void
    onbattery: (b: Battery) => void
    onclose: () => void
    oninstall: () => void
    /** « Revoir l'accueil » : les réglages se ferment, l'accueil du premier lancement s'ouvre. */
    onwelcome?: () => void
  } = $props()

  const decodes = $derived(
    thisPc
      ? [
          { k: 'H.264', v: thisPc.h264 },
          { k: 'HEVC', v: thisPc.hevc },
          { k: 'HEVC 4:4:4', v: thisPc.hevc444 },
          { k: 'AV1', v: thisPc.av1 },
        ]
      : [],
  )

  let info = $state<AppInfo | null>(null)
  /** « Envoyer le journal » : « Préparation du journal… » le temps que l'app l'écrive, puis la fenêtre « Partager ». */
  let preparingLog = $state(false)
  let logError = $state<string | null>(null)
  async function sendLog() {
    preparingLog = true
    logError = null
    try {
      await invoke('share_log')
    } catch (e) {
      logError = String(e)
    } finally {
      preparingLog = false
    }
  }
  let checking = $state(false)
  let checked = $state(false)
  let error = $state<string | null>(null)

  /** « Micro » et « Réduire l'écho et le bruit » (docs/link-ui.md « Micro ») ; absents sans micro sur ce PC. */
  let mic = $state<MicSettings | null>(null)

  /** La rubrique « Raccourcis » : ses textes (ceux du cœur), et la liste ouverte par « Voir les raccourcis ». */
  let shortcutTexts = $state<ShortcutTexts | null>(null)
  let shortcutSheet = $state<ShortcutSheet | null>(null)
  const loadShortcutTexts = () =>
    invoke<ShortcutTexts>('shortcuts_texts')
      .then((x) => (shortcutTexts = x))
      .catch(() => {})

  /** « Voir les raccourcis » : toute la liste de l'app (sans session : `id` absent). */
  async function seeShortcuts() {
    shortcutSheet = await invoke<ShortcutSheet | null>('shortcuts_sheet', {}).catch(() => null)
  }

  /** « Rappel à chaque session » : gardé sur ce PC, pour les sessions suivantes. */
  async function shortcutsReminder(on: boolean) {
    if (info) info.shortcuts_reminder = on
    try {
      const now = await invoke<boolean>('set_shortcuts_reminder', { on })
      if (info) info.shortcuts_reminder = now
    } catch (e) {
      if (info) info.shortcuts_reminder = !on
      error = String(e)
    }
  }

  onMount(() => {
    invoke<AppInfo>('app_info').then((i) => (info = i))
    loadShortcutTexts()
    invoke<string>('account_probe_checking').then((c) => (probeChecking = c), () => {})
    deviceTexts()
    invoke<MicSettings>('mic_settings')
      .then((m) => (mic = m))
      .catch(() => (mic = null))
    if (checkOnOpen && !update) check()
  })

  async function run(f: () => Promise<unknown>) {
    checking = true
    error = null
    try {
      await f()
      checked = true
    } catch (e) {
      error = String(e)
    } finally {
      checking = false
    }
  }

  /** Auto (langue de Windows), Français, English : appliquée tout de suite. */
  async function language(l: AppInfo['language']) {
    const before = info?.language
    if (info) info.language = l
    try {
      setLang(await invoke<string>('set_language', { language: l }))
      // Les textes du cœur (« Synchroniser les réglages des ordinateurs », « Vérification… ») suivent la langue.
      info = await invoke<AppInfo>('app_info')
      probeChecking = await invoke<string>('account_probe_checking')
      deviceTexts()
      loadShortcutTexts()
    } catch (e) {
      // Refusée : l'ancien choix revient.
      if (info && before) info.language = before
      error = String(e)
    }
  }

  const check = () => run(() => invoke<Update | null>('check_update'))

  /** « Synchroniser les réglages des ordinateurs » (comptes KyberNow) : gardé sur ce PC. */
  async function syncSettings(on: boolean) {
    if (info) info.sync_settings = on
    try {
      const now = await invoke<boolean>('set_sync_settings', { on })
      if (info) info.sync_settings = now
    } catch (e) {
      if (info) info.sync_settings = !on
      accountError = String(e)
    }
  }

  /** « Micro » : celui du système (`''`) ou un micro de ce PC ; une session en cours le prend tout de suite. */
  async function micDevice(device: string) {
    if (mic) mic.device = device || null
    await invoke('set_mic_device', { device: device || null }).catch((e) => (error = String(e)))
  }

  async function micVoice(on: boolean) {
    if (mic) mic.voice = on
    await invoke('set_mic_voice', { on }).catch((e) => (error = String(e)))
  }

  /** Un micro choisi débranché reste choisi (il revient quand on le rebranche) : il garde sa ligne. */
  const micOptions = $derived(
    mic ? [...mic.devices, ...(mic.device && !mic.devices.some((d) => d.id === mic!.device) ? [{ id: mic.device, name: t('appsheet.mic_unplugged') }] : [])] : [],
  )

  /** Ouvrir à l'ouverture de session : l'état rendu est celui que Windows suivra. */
  async function openAtLogin(on: boolean) {
    if (info) info.open_at_login = on
    try {
      const now = await invoke<boolean>('set_open_at_login', { on })
      if (info) info.open_at_login = now
    } catch (e) {
      error = String(e)
    }
  }
  // MARK: - Comptes

  /** « Ajouter un compte » : le choix du relais, puis, pour « Un autre relais… », son adresse. */
  let adding = $state<'relay' | 'other' | null>(null)
  let otherRelay = $state('')
  let accountError = $state<string | null>(null)
  /** « Se déconnecter » demandé pour ce compte : la confirmation. */
  let confirmOut = $state<string | null>(null)
  /** Une déconnexion en cours (le relais a 8 s pour répondre ; le compte est oublié de toute façon). */
  let signingOut = $state<string | null>(null)

  /** « Un autre relais… » vérifié : en cours, ce que dit le relais, ou le refus du cœur. */
  let probing = $state(false)
  let probe = $state<RelayProbe | null>(null)
  let probeError = $state<string | null>(null)
  /** « Vérification… », texte du cœur (`account_probe_checking`). */
  let probeChecking = $state('')
  /** La dernière vérification demandée : une réponse plus ancienne est écartée. */
  let probeSeq = 0

  /**
   * Comme l'installateur de la Station : 450 ms après la dernière touche, le relais tapé est vérifié (hors du fil de la
   * fenêtre, 8 s au plus) ; une frappe nouvelle écarte la réponse attendue.
   */
  $effect(() => {
    const value = otherRelay.trim()
    const seq = ++probeSeq
    probe = null
    probeError = null
    // Une variable à part : `probing` lu ici rendrait l'effet dépendant de sa propre réponse.
    const checking = adding === 'other' && !signingIn && !!value
    probing = checking
    // Un autre relais tapé : la demande d'accès du précédent ne vaut plus.
    resetAccess()
    if (!checking) return
    const timer = setTimeout(() => {
      invoke<RelayProbe>('account_probe', { relay: value }).then(
        (p) => seq === probeSeq && ((probe = p), (probing = false)),
        (e) => seq === probeSeq && ((probeError = String(e)), (probing = false)),
      )
    }, 450)
    return () => clearTimeout(timer)
  })

  // MARK: - Relais à appareils approuvés

  /** « Code de cet appareil : {code} » et son aide (`null` sans clé) ; « Demander l'accès ». Textes du cœur. */
  let deviceCode = $state<DeviceCode | null>(null)
  let accessLabel = $state('')
  function deviceTexts() {
    invoke<DeviceCode | null>('account_device_code').then((d) => (deviceCode = d), () => (deviceCode = null))
    invoke<string>('account_access_label').then((l) => (accessLabel = l), () => {})
  }
  /** Le texte du code coupé autour du code, pour le rendre sélectionnable d'un clic. */
  const deviceCodeParts = $derived.by(() => {
    if (!deviceCode) return null
    const i = deviceCode.text.indexOf(deviceCode.code)
    return i < 0 ? null : { before: deviceCode.text.slice(0, i), after: deviceCode.text.slice(i + deviceCode.code.length) }
  })

  /** La demande d'accès en cours (le texte du cœur), son refus, et la relecture (toutes les 5 s, 10 minutes au plus). */
  let access = $state<AccessRequest | null>(null)
  let accessError = $state<string | null>(null)
  let requesting = $state(false)
  let polling = $state(false)
  let pollTimer: ReturnType<typeof setTimeout> | null = null
  /** La demande en cours : une réponse d'une demande écartée est ignorée. */
  let accessSeq = 0
  const ACCESS_EVERY_MS = 5000
  const ACCESS_FOR_MS = 10 * 60 * 1000

  function stopPolling() {
    if (pollTimer) clearTimeout(pollTimer)
    pollTimer = null
    polling = false
  }

  function resetAccess() {
    accessSeq++
    stopPolling()
    access = null
    accessError = null
    requesting = false
  }

  /** « Demander l'accès » : la demande signée par la clé de cet appareil, puis la relecture de la décision. */
  async function requestAccess(relay: string) {
    const seq = ++accessSeq
    stopPolling()
    requesting = true
    accessError = null
    try {
      const r = await invoke<AccessRequest>('account_request_access', { relay })
      if (seq !== accessSeq) return
      access = r
      if (r.status === 'pending') poll(seq, r, Date.now() + ACCESS_FOR_MS)
    } catch (e) {
      if (seq === accessSeq) accessError = String(e)
    } finally {
      if (seq === accessSeq) requesting = false
    }
  }

  /** Relit la décision toutes les 5 s jusqu'à « Accès accordé. » ou au refus, 10 minutes au plus. */
  function poll(seq: number, request: AccessRequest, until: number) {
    polling = true
    pollTimer = setTimeout(async () => {
      pollTimer = null
      let next = request
      try {
        next = await invoke<AccessRequest>('account_access_status', { request: { relay: request.relay, code: request.code, status: request.status } })
        if (seq !== accessSeq) return
        access = next
        accessError = null
      } catch (e) {
        // Un relais muet un instant : le refus se lit, la relecture continue.
        if (seq !== accessSeq) return
        accessError = String(e)
      }
      if (next.status === 'pending' && Date.now() + ACCESS_EVERY_MS <= until) poll(seq, next, until)
      else polling = false
    }, ACCESS_EVERY_MS)
  }

  // Les réglages fermés : plus de relecture.
  onDestroy(() => {
    accessSeq++
    if (pollTimer) clearTimeout(pollTimer)
  })

  /** La page de connexion du relais (`relay` nul : le relais public) ; un refus reste sous les boutons. */
  async function signIn(relay: string | null) {
    accountError = await onsignin(relay)
    if (!accountError) adding = null
  }

  async function manage(key: string) {
    accountError = null
    try {
      await invoke('account_manage', { key })
    } catch (e) {
      accountError = String(e)
    }
  }

  async function signOut(key: string) {
    confirmOut = null
    signingOut = key
    try {
      await invoke('account_sign_out', { key })
    } finally {
      signingOut = null
    }
  }

  const channel = (c: 'stable' | 'beta') =>
    run(async () => {
      if (info) info.channel = c
      await invoke<Update | null>('set_channel', { channel: c })
    })
</script>

<Sheet onclose={onclose} animate={false}>
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="app-title">
    <button class="close" aria-label={t('common.close')} onclick={onclose}><Icon name="x" size={14} /></button>
    <h2 id="app-title"><Mark product="link" size={40} /></h2>

    <div class="line">
      <span>{t('appsheet.language')}</span>
      <Segmented
        label="Langue / Language"
        value={info?.language ?? 'auto'}
        options={[
          { value: 'auto', label: 'Auto' },
          { value: 'fr', label: 'Français' },
          { value: 'en', label: 'English' },
        ]}
        onchange={language}
      />
    </div>

    <div class="line">
      <span>{t('appsheet.open_at_login')}</span>
      <Switch label={t('appsheet.open_at_login')} checked={info?.open_at_login ?? false} disabled={!info} onchange={openAtLogin} />
    </div>
    <p class="help">{t('appsheet.open_at_login_help')}</p>

    <div class="line">
      <span>{t('appsheet.offered')}</span>
      <Segmented
        label={t('appsheet.channel')}
        value={info?.channel ?? 'stable'}
        options={[
          { value: 'stable', label: t('appsheet.stable') },
          { value: 'beta', label: t('appsheet.beta') },
        ]}
        onchange={channel}
      />
    </div>

    {#if update}
      <div class="update">
        <div>
          <div class="eyebrow">{t('appsheet.update')}</div>
          <div class="uv">KyberNow Link {update.version}{update.channel === 'beta' ? t('appsheet.beta_suffix') : ''}</div>
        </div>
        {#if progress !== null}
          <div class="bar" role="progressbar" aria-valuenow={progress} aria-valuemin={0} aria-valuemax={100}><span style:width="{progress}%"></span></div>
        {:else}
          <button class="primary" onclick={oninstall}>{t('app.install_relaunch')}</button>
        {/if}
      </div>
      {#if update.notes}<pre class="notes">{update.notes}</pre>{/if}
    {:else}
      <div class="row">
        <button class="ghost" disabled={checking} onclick={check}>{checking ? t('common.searching') : t('appsheet.check')}</button>
        {#if checked && !error}<span class="ok">{t('appsheet.up_to_date')}</span>{/if}
      </div>
    {/if}
    {#if error}<div class="error">{error}</div>{/if}

    <p class="help">{t('appsheet.help')}</p>

    {#if onwelcome}
      <div class="row">
        <button class="ghost" onclick={onwelcome}>{t('welcome.replay')}</button>
      </div>
    {/if}

    <div class="pc accounts">
      <div class="eyebrow">{t('account.section')}</div>
      {#each accounts as a (a.key)}
        <div class="account">
          <div class="who">
            <div class="aname">{a.name}</div>
            {#if a.email && a.email !== a.name}<div class="email">{a.email}</div>{/if}
            <div class="mono relay">{a.relay}</div>
          </div>
          <div class="buttons">
            {#if confirmOut === a.key}
              <button class="ghost danger" onclick={() => signOut(a.key)}>{t('account.sign_out')}</button>
              <button class="ghost" onclick={() => (confirmOut = null)}>{t('common.cancel')}</button>
            {:else}
              <button class="ghost" onclick={() => manage(a.key)}>{t('account.manage')}</button>
              <button class="ghost" disabled={signingOut === a.key} onclick={() => (confirmOut = a.key)}>{t('account.sign_out')}</button>
            {/if}
          </div>
        </div>
        {#if confirmOut === a.key}<p class="help confirm">{t('account.sign_out_confirm', { account: a.name })}</p>{/if}
      {:else}
        <p class="help">{t('account.none')}</p>
      {/each}

      {#if signingIn}
        <div class="row">
          <button class="ghost" disabled>{t('account.signing_in')}</button>
          <button class="ghost" onclick={oncancelsignin}>{t('common.cancel')}</button>
        </div>
      {:else if accounts.length === 0}
        <div class="row">
          <button class="primary" onclick={() => signIn(lastRelay?.relay ?? null)}
            >{lastRelay ? t('account.sign_in_to', { relay: lastRelay.label }) : t('account.sign_in')}</button
          >
          <button class="ghost" onclick={() => ((adding = 'other'), (accountError = null))}>{t('account.another_relay')}</button>
        </div>
      {:else if adding === 'relay'}
        <!-- Le relais d'abord : le relais public, ou un autre. -->
        <div class="row">
          <button class="primary" onclick={() => signIn(null)}>{values.default_relay}</button>
          <button class="ghost" onclick={() => (adding = 'other')}>{t('account.another_relay')}</button>
          <button class="ghost" onclick={() => (adding = null)}>{t('common.cancel')}</button>
        </div>
      {:else if adding !== 'other'}
        <div class="row">
          <button class="ghost" onclick={() => ((adding = 'relay'), (accountError = null))}>{t('account.add')}</button>
        </div>
      {/if}

      {#if adding === 'other' && !signingIn}
        <form class="other" onsubmit={(e) => (e.preventDefault(), probe?.accounts && signIn(probe.relay))}>
          <div class="otitle">{t('account.another_relay_title')}</div>
          <label class="relayfield">
            <span>{t('account.relay')}</span>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="field mono" bind:value={otherRelay} placeholder={t('account.relay_example')} autocomplete="off" spellcheck="false" autofocus />
          </label>
          <!-- Sous le champ : « Vérification… », puis ce que dit le relais (texte du cœur), ou le refus. -->
          {#if probing}
            <p class="probe" role="status">{probeChecking}</p>
          {:else if probe}
            <p class="probe" class:ok={probe.accounts} role="status">{probe.status}</p>
            {#if probe.help}<p class="help">{probe.help}</p>{/if}
            {#if !probe.accounts && probe.approval}
              <!-- Relais privé sans comptes : « Demander l'accès », puis la décision du gestionnaire. -->
              {#if access}
                <p class="probe" class:ok={access.status === 'accepted'} class:bad={access.status === 'denied'} role="status">{access.text}</p>
              {/if}
              {#if !access || (access.status === 'pending' && !polling)}
                <div class="row">
                  <button class="ghost" type="button" disabled={requesting || !accessLabel} onclick={() => probe && requestAccess(probe.relay)}>{accessLabel}</button>
                </div>
              {/if}
              {#if accessError}<p class="probe bad" role="status">{accessError}</p>{/if}
            {/if}
          {:else if probeError}
            <p class="probe bad" role="status">{probeError}</p>
          {/if}
          <p class="help">{t('account.relay_help')}</p>
          <div class="row">
            <button class="primary" type="submit" disabled={probing || !probe?.accounts}>{t('common.continue')}</button>
            <button class="ghost" type="button" onclick={() => ((adding = null), (accountError = null))}>{t('common.cancel')}</button>
          </div>
        </form>
      {/if}

      {#if accounts.length > 0 && info}
        <div class="line">
          <span>{info.sync_settings_title}</span>
          <Switch label={info.sync_settings_title} checked={info.sync_settings} onchange={syncSettings} />
        </div>
        <p class="help">{info.sync_settings_help}</p>
      {/if}

      {#if accountError || signInError}<div class="error">{accountError ?? signInError}</div>{/if}
      <p class="help">{t('account.sign_in_help')}</p>
      <p class="help">{t('account.section_help')}</p>

      {#if deviceCode}
        <!-- Relais privé : le code que son gestionnaire compare avant d'accepter ce PC (sélectionnable d'un clic). -->
        <p class="devicecode">
          {#if deviceCodeParts}{deviceCodeParts.before}<span class="mono code">{deviceCode.code}</span>{deviceCodeParts.after}{:else}{deviceCode.text}{/if}
        </p>
        <p class="help">{deviceCode.help}</p>
      {/if}
    </div>

    <div class="pc">
      <div class="eyebrow">{t('appsheet.this_pc')}</div>
      {#if thisPc}
        <div class="pcname">{thisPc.name}</div>
        <div class="mono gpu">{thisPc.gpu || t('appsheet.unknown_gpu')}</div>
        <div class="table mono">
          {#each decodes as d (d.k)}
            <div class="tr"><span>{d.k}</span><span class:ok={d.v} class:no={!d.v}>{d.v ? t('appsheet.hardware') : d.k === 'AV1' ? t('appsheet.no') : t('appsheet.processor')}</span></div>
          {/each}
          <div class="tr"><span>{t('appsheet.display')}</span><span>{thisPc.width} × {thisPc.height} · {thisPc.refresh} Hz</span></div>
          <div class="tr"><span>{t('appsheet.sound')}</span><span>{thisPc.audio_channels === 8 ? '7.1' : thisPc.audio_channels === 6 ? '5.1' : t('appsheet.stereo')}</span></div>
        </div>
        <p class="help">{t('appsheet.probe_help')}</p>
        <div class="line">
          <span class="battery"><Icon name="battery" size={16} /> {t('appsheet.battery')}</span>
          <Segmented label={t('appsheet.battery')} value={battery} options={[{ value: 'alleger', label: t('appsheet.lighten') }, { value: 'garder', label: t('appsheet.keep') }]} onchange={onbattery} />
        </div>
        <p class="help">{t('appsheet.battery_help')}{thisPc.on_battery ? t('appsheet.on_battery_now') : ''}</p>
        {#if mic && (mic.devices.length > 0 || mic.device)}
          <div class="line">
            <span class="battery"><Icon name="mic" size={16} /> {t('micro.app_setting')}</span>
            <select class="field mic" aria-label={t('micro.app_setting')} value={mic.device ?? ''} onchange={(e) => micDevice(e.currentTarget.value)}>
              <option value="">{t('micro.system_default')}</option>
              {#each micOptions as d (d.id)}
                <option value={d.id}>{d.name}</option>
              {/each}
            </select>
          </div>
          <div class="line">
            <span>{t('micro.echo')}</span>
            <Switch label={t('micro.echo')} checked={mic.voice} onchange={micVoice} />
          </div>
          <p class="help">{t('micro.echo_help')}</p>
        {/if}
      {:else}
        <p class="help">{t('appsheet.probing')}</p>
      {/if}
    </div>

    <!-- Raccourcis (docs/link-ui.md, « Raccourcis ») : la liste, et l'avis bref de chaque session. -->
    {#if shortcutTexts}
      <div class="pc">
        <div class="eyebrow">{shortcutTexts.entry}</div>
        <div class="row">
          <button class="ghost" onclick={seeShortcuts}>{shortcutTexts.see}</button>
        </div>
        <div class="line">
          <span>{shortcutTexts.reminder}</span>
          <Switch label={shortcutTexts.reminder} checked={info?.shortcuts_reminder ?? true} disabled={!info} onchange={shortcutsReminder} />
        </div>
        <p class="help">{shortcutTexts.reminder_help}</p>
      </div>
    {/if}

    <!-- À propos, en dernier (docs/link-ui.md, « Réglages de l'app ») : la version, et « Envoyer le journal » par la
         fenêtre « Partager » de Windows. -->
    <div class="pc">
      <div class="eyebrow">{t('appsheet.about')}</div>
      <div class="line">
        <span>{t('appsheet.version_label')}</span>
        <span class="mono ver">{t('appsheet.version', { version: info?.version ?? '…' })}</span>
      </div>
      <div class="line">
        {#if preparingLog}
          <span class="help" role="status">{t('appsheet.log_preparing')}</span>
        {:else}
          <button class="ghost" onclick={sendLog}>{t('appsheet.send_log')}</button>
        {/if}
      </div>
      {#if logError}<div class="error">{logError}</div>{/if}
      <p class="help">{t('appsheet.log_help')}</p>
    </div>
  </div>
</Sheet>

{#if shortcutSheet}
  <!-- La liste, au-dessus des réglages, centrée sur la fenêtre : Échap, la croix ou un clic à côté la ferment. -->
  <Sheet onclose={() => (shortcutSheet = null)} z={40} shade="rgb(5 7 10 / 0.55)">
    <ShortcutsPanel sheet={shortcutSheet} shortcut={shortcutTexts?.shortcut} onclose={() => (shortcutSheet = null)} />
  </Sheet>
{/if}

<style>

  .sheet {
    position: relative;
    width: min(620px, 100%);
    max-height: 100%;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 32px 36px;
    border: 1px solid var(--line-2);
    border-radius: 22px;
    background: var(--ink-1);
    box-shadow: 0 40px 120px rgb(0 0 0 / 0.6);
  }

  /* La feuille défile : ses blocs gardent leur hauteur (les notes ne s'écrasent pas). */
  .sheet > * {
    flex: none;
  }

  .close {
    position: absolute;
    right: 14px;
    top: 14px;
    width: 40px;
    height: 40px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  h2 {
    margin: 0;
    display: flex;
  }

  .ver {
    font-size: 12px;
    color: var(--muted);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    font-size: 14px;
  }

  .update {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    padding: 16px 18px;
    border: 1px solid var(--signal);
    border-radius: 14px;
    background: var(--signal-soft);
  }

  .uv {
    margin-top: 4px;
    font-size: 18px;
    font-weight: 600;
  }

  .bar {
    width: 220px;
    height: 6px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--signal);
    transition: width 0.2s;
  }

  .notes {
    margin: 0;
    max-height: 200px;
    overflow-y: auto;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--ink-0);
    font-family: var(--sans);
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
    white-space: pre-wrap;
    user-select: text;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }

  .ok {
    font-size: 13px;
    color: var(--ok);
  }

  .help {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--faint);
  }

  .pc {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 18px;
    border-top: 1px solid var(--line);
  }

  .pcname {
    font-size: 18px;
    font-weight: 600;
  }

  .gpu {
    margin-top: -4px;
    font-size: 11px;
    line-height: 1.6;
    color: var(--muted);
  }

  .table {
    font-size: 12px;
  }

  .tr {
    display: flex;
    justify-content: space-between;
    padding: 6px 0;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
  }

  .tr span:last-child {
    color: var(--text);
  }

  .tr span.ok {
    color: var(--ok);
  }

  .tr span.no {
    color: var(--faint);
  }

  .field.mic {
    max-width: 280px;
  }

  .battery {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  /* Comptes KyberNow : un compte par ligne, ses boutons à droite. */
  .account {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .aname {
    font-size: 15px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .email {
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .relay {
    font-size: 11px;
    color: var(--faint);
  }

  .buttons {
    display: flex;
    gap: 8px;
  }

  .danger {
    color: var(--bad, #ff6b6b);
  }

  .confirm {
    color: var(--muted);
  }

  .other {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
  }

  .otitle {
    font-size: 15px;
    font-weight: 600;
  }

  .probe {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
  }

  .probe.ok {
    color: var(--ok);
  }

  .probe.bad {
    color: var(--bad, #ff6b6b);
  }

  .devicecode {
    margin: 12px 0 0;
    font-size: 13px;
    color: var(--muted);
  }

  .devicecode .code {
    color: var(--text);
    letter-spacing: 0.04em;
    user-select: all;
    cursor: text;
  }

  .relayfield {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
    color: var(--muted);
  }
</style>
