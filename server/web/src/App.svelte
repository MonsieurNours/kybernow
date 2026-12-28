<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { api, joinedGuests, setUnauthorizedHandler } from './lib/api'
  import { app, refreshStatus, notify, errorText, accessReason, kyber, loadKyber } from './lib/store.svelte'
  import { i18n, setPlatform, t, tn } from './lib/i18n/index.svelte'
  import LangChoice from './lib/LangChoice.svelte'
  import Login from './pages/Login.svelte'
  import Overview from './pages/Overview.svelte'
  import ImageSound from './pages/ImageSound.svelte'
  import Devices from './pages/Devices.svelte'
  import Lend from './pages/Lend.svelte'
  import Recordings from './pages/Recordings.svelte'
  import Account from './pages/Account.svelte'
  import Users from './pages/Users.svelte'
  import System from './pages/System.svelte'
  import Mark from './lib/Mark.svelte'
  import Icon from './lib/Icon.svelte'
  import { poll } from './lib/poll'
  import { isLent, lentLine } from './lib/lend'

  // Huit espaces, par intention.
  const spaces = $derived([
    { id: 'ensemble', label: t('app.spaces.overview'), short: t('app.spaces.overviewShort'), icon: 'overview', component: Overview },
    { id: 'image-son', label: t('app.spaces.imageSound'), short: t('app.spaces.imageSoundShort'), icon: 'image', component: ImageSound },
    { id: 'enregistrements', label: t('app.spaces.recordings'), short: t('app.spaces.recordingsShort'), icon: 'record', component: Recordings },
    { id: 'appareils', label: t('app.spaces.devices'), short: t('app.spaces.devicesShort'), icon: 'link', component: Devices },
    { id: 'compte', label: t('app.spaces.account'), short: t('app.spaces.accountShort'), icon: 'account', component: Account },
    { id: 'pret', label: t('app.spaces.lend'), short: t('app.spaces.lendShort'), icon: 'lend', component: Lend },
    { id: 'utilisateurs', label: t('app.spaces.users'), short: t('app.spaces.usersShort'), icon: 'user', component: Users },
    { id: 'systeme', label: t('app.spaces.system'), short: t('app.spaces.systemShort'), icon: 'gear', component: System },
  ])
  // Adresses des versions précédentes, qui peuvent rester en favori : vers
  // l'espace qui les reprend.
  const legacy: Record<string, string> = {
    dashboard: 'ensemble',
    display: 'image-son',
    audio: 'image-son',
    settings: 'systeme/avance',
    devices: 'appareils',
    users: 'utilisateurs',
    acces: 'appareils',
    'acces/appareils': 'appareils',
    'acces/comptes': 'utilisateurs',
    updates: 'systeme',
    logs: 'systeme/journaux',
    advanced: 'systeme/avance',
  }

  let session = $state<{ configured: boolean; authenticated: boolean; setup_code_file: string; hostname?: string | null; kybernow_login?: boolean; remote_admin?: boolean } | null>(null)
  let hash = $state(location.hash.slice(2))
  let restarting = $state(false)

  const parts = $derived((legacy[hash] ?? hash).split('/'))
  const current = $derived(spaces.find((s) => s.id === parts[0]) ?? spaces[0])
  const section = $derived(parts[1] ?? '')

  const status = $derived(app.status)
  const live = $derived(status?.activity?.live ?? null)
  // Partage ouvert (KyberNow Share) et ses invités : l'ordinateur est occupé dès qu'un invité est là
  // (une demande venue par le relais n'en est pas un tant qu'elle n'est pas acceptée).
  const share = $derived(status?.share ?? null)
  const guests = $derived(joinedGuests(share).length)
  // Prêt de l'ordinateur (docs/pret.md) : l'ordinateur est occupé tant qu'il est prêté.
  const lend = $derived(status?.lend ?? null)
  const lent = $derived(isLent(lend))
  /** Demandes des amis : signalées partout, comme celles des appareils. */
  const lendRequests = $derived(lend?.requests ?? [])
  const busy = $derived(!!live || guests > 0 || lent)
  const serviceState = $derived(status?.service.state)
  const hostLine = $derived(
    !status
      ? ''
      : serviceState === 'running'
        ? lent
          ? lentLine(lend)
          : guests
          ? t('app.host.sharing', { guests: tn('share.guests', guests) })
          : live
            ? t('app.host.inSessionWith', { name: live.name })
            : share
              ? t('app.host.sharingAlone')
              : t('app.host.ready')
        : serviceState === 'starting'
          ? t('app.host.starting')
          : serviceState === 'stopped'
            ? t('app.host.stopped')
            : t('app.host.missing'),
  )
  const hostDot = $derived(serviceState === 'running' ? (busy ? 'live' : 'ok') : serviceState === 'starting' ? 'warn' : 'bad')
  const updateBadge = $derived(status?.update_available?.split('.').slice(0, 2).join('.') ?? null)
  // Un appareil demande l'accès par code (Apple TV) : signalé partout.
  const pairRequests = $derived(status?.pair_requests ?? [])

  /** Admin injoignable au chargement (Station qui redémarre, réseau coupé) : dit à l'écran, nouvel essai espacé
   * (WEB-06) au lieu d'une roue sans fin. */
  let unreachable = $state(false)
  let retryTimer: ReturnType<typeof setTimeout> | undefined
  let retryDelay = 2000

  async function loadSession() {
    clearTimeout(retryTimer)
    try {
      session = await api.session()
      unreachable = false
      retryDelay = 2000
      setPlatform((session as { platform?: string }).platform)
    } catch {
      unreachable = !session
      retryTimer = setTimeout(loadSession, retryDelay)
      retryDelay = Math.min(retryDelay * 2, 15000)
    }
  }

  onMount(() => {
    setUnauthorizedHandler(() => {
      if (session) session.authenticated = false
    })
    loadSession()
    const onHash = () => (hash = location.hash.slice(2))
    window.addEventListener('hashchange', onHash)
    return () => {
      window.removeEventListener('hashchange', onHash)
      clearTimeout(retryTimer)
    }
  })

  // Une section demandée (#/systeme/journaux) : on la montre.
  $effect(() => {
    const id = section
    app.section = id
    const space = current.id
    tick().then(() => {
      if (id) document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
      else window.scrollTo({ top: 0 })
    })
    void space
  })

  // Titre de l'onglet (« KyberNow Admin »), dans la langue d'Admin.
  $effect(() => {
    document.title = t('app.title')
  })

  // Langue changée : les textes venus du serveur (réglages de Kyber, état) sont relus.
  let langSeen = i18n.lang
  $effect(() => {
    const lang = i18n.lang
    if (lang === langSeen) return
    langSeen = lang
    untrack(() => {
      if (kyber.loaded) {
        kyber.loaded = false
        loadKyber()
      }
      if (session?.authenticated) refreshStatus()
    })
  })

  // État du serveur tant que l'on est connecté.
  // Un tour à la fois, en pause onglet masqué (WEB-19).
  $effect(() => {
    if (!session?.authenticated) return
    return untrack(() => poll(refreshStatus, 3000))
  })

  async function restartKyber(done = t('app.restartDone')) {
    restarting = true
    try {
      await api.service('restart')
      notify('ok', done)
      await refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      restarting = false
    }
  }

  async function logout() {
    await api.logout().catch(() => {})
    await loadSession()
  }
</script>

{#if !session}
  <div class="loading">
    <Mark size={34} lit={!unreachable} breathe={!unreachable} />
    {#if unreachable}<p class="unreachable" role="status">{t('common.unreachable')}</p>{/if}
  </div>
{:else if !session.authenticated}
  <Login
    configured={session.configured}
    setupCodeFile={session.setup_code_file}
    hostname={session.hostname ?? null}
    kybernow={session.kybernow_login ?? false}
    onDone={loadSession}
  />
{:else}
  <div class="shell">
    <aside>
      <div class="brand">
        <Mark product="admin" size={26} lit={busy} breathe={busy} />
      </div>

      <div class="host">
        <span class="name">{status?.hostname ?? t('app.host.thisComputer')}</span>
        <span class="state"><span class="dot {hostDot}"></span>{hostLine}</span>
      </div>

      <nav class="spaces" aria-label={t('app.spaces.label')}>
        {#each spaces as s (s.id)}
          <a href="#/{s.id}" class:current={s.id === current.id} aria-current={s.id === current.id ? 'page' : undefined}>
            {#if s.icon === 'link'}<Mark size={18} state="now" neutral="currentColor" />{:else}<Icon name={s.icon} />{/if}
            {s.label}
            {#if s.id === 'systeme' && updateBadge}<span class="badge">{updateBadge}</span>{/if}
            {#if s.id === 'appareils' && pairRequests.length}<span class="badge" aria-label={tn('app.pairBadge', pairRequests.length)}>{pairRequests.length}</span>{/if}
            {#if s.id === 'pret' && lendRequests.length}<span class="badge" aria-label={tn('app.lendBadge', lendRequests.length)}>{lendRequests.length}</span>{/if}
          </a>
        {/each}
      </nav>

      <div class="foot">
        <div class="who">
          <span class="avatar" aria-hidden="true">A</span>
          {t('app.admin')}
          <button type="button" class="link" onclick={logout}>{t('app.signOut')}</button>
        </div>
        <LangChoice compact />
      </div>
    </aside>

    <header class="mobile-top">
      <Mark size={22} lit={busy} />
      <span class="name">{status?.hostname ?? ''}</span>
      <span class="state"><span class="dot {hostDot}"></span>{serviceState === 'running' ? (lent ? lentLine(lend) : guests || (share && !live) ? t('app.host.sharingAlone') : live ? t('app.host.inSession') : t('app.host.running')) : hostLine}</span>
    </header>

    <main>
      {#if session.remote_admin}
        <!-- Admin ouvert à distance, par KyberNow Share (docs/comptes.md) : on le voit sur chaque page. -->
        <div class="restart notice" role="status">
          <Icon name="browser" size={18} />
          <span>{t('app.remoteAdmin')}</span>
          <button type="button" class="ghost small" onclick={logout}>{t('app.remoteAdminSignOut')}</button>
        </div>
      {/if}
      {#if status?.pending_access?.length}
        <div class="restart notice warn" role="status">
          <Icon name="restart" size={18} />
          <span>{t('app.pendingAccess', { reason: accessReason(status.pending_access) })}</span>
          <button
            type="button"
            class="ghost small"
            disabled={restarting}
            onclick={() => restartKyber(t('app.accessRestartDone'))}
          >
            {restarting ? t('app.restarting') : t('app.restartNow')}
          </button>
        </div>
      {/if}
      {#if status?.restart_pending}
        <div class="restart notice warn" role="status">
          <Icon name="restart" size={18} />
          <span>{t('app.settingsChanged')}</span>
          <button type="button" class="ghost small" disabled={restarting} onclick={() => restartKyber()}>
            {restarting ? t('app.restarting') : t('app.restartServer')}
          </button>
        </div>
      {/if}
      {#if (status?.rights_review || status?.rights_notice) && current.id !== 'appareils'}
        <!-- Après la mise à jour qui apporte les rôles (docs/droits.md). -->
        <div class="restart notice pair" role="status">
          <Icon name="key" size={18} />
          <span>{t(status.rights_notice ? `app.rightsNotice.${status.rights_notice}` : 'app.rightsReview')}</span>
          <a class="ghost small" href="#/appareils">{t(status.rights_notice ? 'app.rightsNotice.link' : 'app.rightsReviewLink')}</a>
        </div>
      {/if}
      {#if pairRequests.length && current.id !== 'appareils'}
        <div class="restart notice pair" role="status">
          <Icon name={pairRequests[0].kind === 'tv' ? 'tv' : 'key'} size={18} />
          <span>
            {t('app.pairAsks', { name: pairRequests[0].name })}
            <b class="mono">{pairRequests[0].code.slice(0, 3)} {pairRequests[0].code.slice(3)}</b>.{pairRequests.length > 1 ? ` ${tn('app.pairOthers', pairRequests.length - 1)}` : ''}
          </span>
          <a class="ghost small" href="#/appareils">{t('app.seeRequest')}</a>
        </div>
      {/if}
      {#if lendRequests.length && current.id !== 'pret'}
        <div class="restart notice pair" role="status">
          <Icon name="lend" size={18} />
          <span>{t(lendRequests[0].slot ? 'lend.requests.slot' : 'lend.requests.asks', { name: lendRequests[0].name })}{lendRequests.length > 1 ? ` ${tn('app.pairOthers', lendRequests.length - 1)}` : ''}</span>
          <a class="ghost small" href="#/pret">{t('app.seeRequest')}</a>
        </div>
      {/if}
      {#key current.id}
        <current.component />
      {/key}
    </main>

    <nav class="tabbar" aria-label={t('app.spaces.label')}>
      {#each spaces as s (s.id)}
        <a href="#/{s.id}" class:current={s.id === current.id} aria-current={s.id === current.id ? 'page' : undefined}>
          {#if s.icon === 'link'}<Mark size={21} state="now" neutral="currentColor" />{:else}<Icon name={s.icon} size={22} />{/if}
          <span class="label">{s.short}</span>
          {#if s.id === 'systeme' && updateBadge}<span class="pip" aria-label={t('app.updatePip')}></span>{/if}
          {#if s.id === 'appareils' && pairRequests.length}<span class="pip" aria-label={t('app.pairPip')}></span>{/if}
          {#if s.id === 'pret' && lendRequests.length}<span class="pip" aria-label={t('app.lendPip')}></span>{/if}
        </a>
      {/each}
    </nav>
  </div>
{/if}

{#if app.toast}
  <div class="toast {app.toast.kind}" role="status">{app.toast.text}</div>
{/if}

<style>
  .loading {
    min-height: 100vh;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 18px;
  }

  .unreachable {
    margin: 0;
    color: var(--muted);
    text-align: center;
    padding: 0 16px;
  }

  .shell {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    min-height: 100vh;
  }

  aside {
    position: sticky;
    top: 0;
    height: 100vh;
    padding: 22px 16px;
    border-right: 1px solid var(--line);
    background: var(--ink-1);
    display: flex;
    flex-direction: column;
    gap: 26px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 0 8px;
  }

  .host {
    padding: 14px;
    border-radius: 12px;
    background: var(--ink-2);
    box-shadow: inset 0 0 0 1px var(--line);
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .host .name {
    font-size: 15px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text-2);
    min-width: 0;
  }

  nav.spaces {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  aside nav a {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 9px;
    font-size: 14px;
    color: var(--muted);
    text-decoration: none;
    transition: background-color 0.2s, color 0.2s;
  }

  aside nav a:hover {
    background: rgb(255 255 255 / 0.04);
    color: var(--text);
  }

  aside nav a.current {
    background: var(--signal-soft);
    box-shadow: inset 0 0 0 1px rgb(154 140 255 / 0.4);
    color: #fff;
  }

  aside nav a.current :global(svg) {
    color: var(--signal-light);
  }

  .badge {
    margin-left: auto;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgb(154 140 255 / 0.16);
    color: var(--signal-light);
    font-size: 11px;
    font-weight: 600;
  }

  .foot {
    margin-top: auto;
    padding: 0 8px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
  }

  .who {
    align-self: stretch;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
  }

  .avatar {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--ink-3);
    box-shadow: inset 0 0 0 1px var(--line-2);
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }

  .link {
    margin-left: auto;
    white-space: nowrap;
    padding: 0;
    border: 0;
    background: none;
    color: var(--muted);
    font-size: 12.5px;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover {
    color: var(--text);
  }

  main {
    min-width: 0;
    position: relative;
  }

  .restart {
    margin: 16px 40px 0;
    max-width: 1040px;
  }

  .notice.pair {
    background: var(--signal-soft);
    box-shadow: inset 0 0 0 1px var(--signal-line);
    color: var(--signal-light);
  }

  .notice.pair b {
    color: var(--neon-core);
    letter-spacing: 0.06em;
  }

  .notice.pair a {
    display: inline-flex;
    align-items: center;
    text-decoration: none;
  }

  .mobile-top,
  .tabbar {
    display: none;
  }

  .toast {
    position: fixed;
    bottom: 24px;
    right: 24px;
    max-width: 420px;
    padding: 12px 16px;
    border-radius: 12px;
    background: rgb(14 20 26 / 0.92);
    backdrop-filter: blur(20px);
    box-shadow: inset 0 0 0 1px var(--line-2), 0 18px 40px rgb(0 0 0 / 0.5);
    font-size: 13.5px;
    color: var(--text);
    z-index: 20;
    animation: rise 0.35s var(--ease-out) both;
  }

  .toast.error {
    box-shadow: inset 0 0 0 1px var(--bad-line), 0 18px 40px rgb(0 0 0 / 0.5);
    color: var(--bad-text);
  }

  /* Téléphone étroit : les icônes seules, le libellé reste lu par les lecteurs d'écran (WEB-16). */
  @media (max-width: 480px) {
    .tabbar .label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }

  @media (max-width: 760px) {
    .shell {
      grid-template-columns: 1fr;
    }

    aside {
      display: none;
    }

    .mobile-top {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 16px 20px 6px;
    }

    .mobile-top .name {
      font-size: 15px;
      font-weight: 600;
    }

    .mobile-top .state {
      margin-left: auto;
      font-size: 12px;
    }

    .restart {
      margin: 12px 16px 0;
    }

    .tabbar {
      display: flex;
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 10;
      padding: 6px 8px calc(10px + env(safe-area-inset-bottom));
      border-top: 1px solid rgb(255 255 255 / 0.08);
      background: rgb(9 13 18 / 0.92);
      backdrop-filter: blur(20px);
    }

    .tabbar a {
      position: relative;
      flex: 1;
      /* Huit onglets (WEB-16) : chacun peut rétrécir sous la largeur de son libellé. */
      min-width: 0;
      min-height: 56px;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 4px;
      font-size: 10.5px;
      color: var(--faint);
      text-decoration: none;
    }

    .tabbar .label {
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .tabbar a.current {
      color: #fff;
    }

    .tabbar a.current :global(svg) {
      color: var(--signal-light);
      filter: drop-shadow(0 0 4px var(--signal));
    }

    .pip {
      position: absolute;
      top: 8px;
      left: 56%;
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: var(--signal);
      box-shadow: 0 0 6px var(--signal);
    }

    .toast {
      left: 16px;
      right: 16px;
      bottom: 96px;
    }
  }
</style>
