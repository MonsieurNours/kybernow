<!--
  KyberNow Admin (0.90, « Cristal »). La session d'abord : l'entrée tant qu'on n'est pas connecté ; puis la barre,
  les avis qui valent partout, et la page de l'adresse. Les pages : nav.svelte.ts.
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { Notice, theme } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { api, setUnauthorizedHandler, shareRequests } from '../lib/api'
  import { i18n, list, setPlatform, t, tn } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { accessReason, app, errorText, kyber, loadKyber, notify, refreshStatus } from '../lib/store.svelte'
  import Access from './Access.svelte'
  import Account from './Account.svelte'
  import AddDevice from './AddDevice.svelte'
  import Band from './Band.svelte'
  import Advanced from './Advanced.svelte'
  import Bar from './Bar.svelte'
  import Events from './Events.svelte'
  import Friends from './Friends.svelte'
  import Help from './Help.svelte'
  import ImageSound from './ImageSound.svelte'
  import Keys from './Keys.svelte'
  import LendNow from './LendNow.svelte'
  import Log from './Log.svelte'
  import Network from './Network.svelte'
  import Security from './Security.svelte'
  import SharePage from './SharePage.svelte'
  import StationPage from './StationPage.svelte'
  import Videos from './Videos.svelte'
  import { forget } from './drafts.svelte'
  import Entry from './Entry.svelte'
  import Home from './Home.svelte'
  import { session as now } from './live.svelte'
  import { follow, go, href, nav, spaceOf } from './nav.svelte'
  import { pageOf, type Page } from './routes'
  import { askingRequests } from '../lib/lend'
  import { knocker, useSounds } from '../lib/sounds.svelte'
  import { waiting } from './pairing.svelte'
  import { a, loadTexts } from './text'
  import Users from './Users.svelte'

  type Session = Awaited<ReturnType<typeof api.session>>
  let session = $state<Session | null>(null)
  let main: HTMLElement | null = $state(null)

  const status = $derived(app.status)
  const computer = $derived(status?.hostname ?? session?.hostname ?? t('app.host.thisComputer'))
  const requests = $derived(waiting(status?.pair_requests))
  const lendRequests = $derived(status?.lend?.requests ?? [])
  const parts = $derived(nav.path.split('/'))
  const page = $derived<Page>(pageOf(nav.path) ?? 'home')

  /** Admin injoignable à l'ouverture (Station qui redémarre, réseau coupé) : dit, puis nouvel essai de plus en plus espacé (WEB-06). */
  let unreachable = $state(false)
  let retry: ReturnType<typeof setTimeout> | undefined
  let wait = 2000
  async function loadSession() {
    clearTimeout(retry)
    try {
      session = await api.session()
      unreachable = false
      wait = 2000
      setPlatform(session.platform)
    } catch {
      unreachable = !session
      retry = setTimeout(loadSession, wait)
      wait = Math.min(wait * 2, 15_000)
    }
  }

  onMount(() => {
    setUnauthorizedHandler(() => {
      if (session) session.authenticated = false
    })
    now.now = Date.now() / 1000
    loadSession()
    const unfollow = follow(() => main)
    const clock = setInterval(() => (now.now = Date.now() / 1000), 5000)
    return () => {
      unfollow()
      clearInterval(clock)
      clearTimeout(retry)
    }
  })

  // La Station muette pendant qu'on regarde : l'état ne se relit plus. Un seul relevé raté ne se dit pas.
  const silent = $derived(now.missed >= 2)
  async function heartbeat() {
    const before = app.status
    await refreshStatus()
    now.missed = app.status === before ? now.missed + 1 : 0
  }
  $effect(() => {
    const wait = silent ? 5000 : 3000
    if (session?.authenticated) return untrack(() => poll(heartbeat, wait, { immediate: !silent }))
  })

  $effect(() => {
    document.title = t('app.title')
  })
  // « Toc toc » (docs/sons.md) : une demande arrive et personne n'est en session (l'appareil de l'hôte le dit alors, et la
  // Station enverrait le son dans la session). Ouvert sur l'ordinateur même, l'icône de la Station s'en charge.
  onMount(() => useSounds(['knock']))
  const knock = knocker()
  const here = ['localhost', '127.0.0.1', '[::1]'].includes(location.hostname)
  const asking = $derived([
    ...(status?.pair_requests ?? []).map((r) => `pair:${r.id}`),
    ...(status?.share?.origin === 'local' ? shareRequests(status.share) : []).map((g) => `join:${g.id}`),
    ...askingRequests(status?.lend).map((r) => `lend:${r.id}`),
  ])
  $effect(() => knock(asking, here || !!status?.activity.live || !!status?.lend?.borrower))
  // La langue change : textes des écrans, réglages de Kyber et état, écrits par la Station.
  let seen = i18n.lang
  $effect(() => {
    const lang = i18n.lang
    if (lang === seen) return
    seen = lang
    untrack(() => {
      loadTexts(lang)
      if (kyber.loaded) {
        kyber.loaded = false
        loadKyber()
      }
      if (session?.authenticated) refreshStatus()
    })
  })

  let restarting = $state(false)
  async function restart(done: string) {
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
  // Entré : la page prend le focus. La session finie, c'est le champ de l'entrée (Entry.svelte).
  let inside: boolean | undefined
  $effect(() => {
    const now = session?.authenticated
    if (now && inside === false)
      tick().then(() => {
        const title = main?.querySelector<HTMLElement>('h1')
        if (title) title.tabIndex = -1
        title?.focus({ preventScroll: true })
      })
    if (session) inside = now
  })
  async function leave() {
    await api.logout().catch(() => {})
    forget()
    await loadSession()
  }
</script>

<svelte:window ononline={heartbeat} />

<div class="kn adm" data-theme={theme.now} data-tint="spectre">
  {#if !session}
    <div class="a-attente"><BlockThumb off={unreachable} />{#if unreachable}<p role="status">{t('common.unreachable')}</p>{/if}</div>
  {:else if !session.authenticated}
    <Entry view={session.configured ? 'connexion' : 'premiere'} {computer} codeFile={session.setup_code_file} account={session.kybernow_login ?? false} ondone={loadSession} />
  {:else if page === 'password'}
    <Entry view="changer" {computer} ondone={() => go('securite')} />
  {:else}
    <Bar current={spaceOf(nav.path)} {computer} onleave={leave} />
    <main class="a-main" bind:this={main}>
      <div class="a-avis">
        {#if silent}<Band tone="muet" dot="alert" text={a('banner.theStationIsntAnsweringTrying')} action={a('banner.tryAgain')} onpick={heartbeat} />{/if}
        {#if session.remote_admin}<Band icon="route" text={a('banner.youAreUsingAdminRemotely')} action={a('banner.signOut')} onpick={leave} />{/if}
        {#if status?.pending_access?.length}
          <Band text={status.pending_access.every((p) => p.grant) ? a('banner.theStationWillRestartAt', { appareil: list(status.pending_access.map((p) => p.device)) }) : t('cristal.band.pending', { reason: accessReason(status.pending_access) })} action={t(restarting ? 'app.restarting' : 'cristal.band.restartNow')} busy={restarting} onpick={() => restart(t('app.accessRestartDone'))} />
        {:else if status?.restart_pending && page !== 'advanced'}
          <Band text={a('advanced.oneSettingHasChangedIt')} action={restarting ? t('app.restarting') : a('advanced.restartTheStation')} busy={restarting} onpick={() => restart(t('app.restartDone'))} />
        {/if}
        {#if requests.length && page !== 'home' && page !== 'add'}
          <Band text={requests.length > 1 ? tn('cristal.requests', requests.length) : a('banner.isAskingForAccessWith', { appareil: requests[0].name, code: `${requests[0].code.slice(0, 3)} ${requests[0].code.slice(3)}` })} action={a('banner.viewTheRequest')} href={href('acces/ajouter/code')} />
        {/if}
        {#if lendRequests.length && page !== 'lend' && page !== 'lendNow'}
          <Band text={t(lendRequests[0].slot ? 'lend.requests.slot' : 'lend.requests.asks', { name: lendRequests[0].name })} action={a('banner.viewTheRequest')} href={href('acces/pret/maintenant')} />
        {/if}
        {#if (status?.rights_review || status?.rights_notice) && nav.path !== 'acces'}
          <Band dot={status.rights_notice ? 'alert' : 'waiting'} text={t(status.rights_notice ? `app.rightsNotice.${status.rights_notice}` : 'app.rightsReview')} action={t(status.rights_notice ? 'app.rightsNotice.link' : 'app.rightsReviewLink')} href={href('acces')} />
        {/if}
        {#if status?.update_available}<Band text={a('banner.kybernowStationIsAvailableInstalling', { version: status.update_available })} action={a('banner.update')} href={href('depannage/ordinateur')} />{/if}
      </div>
      {#if page === 'add'}
        <AddDevice step={parts[2] ?? ''} />
      {:else if page === 'account'}
        <Account />
      {:else if page === 'users'}
        <Users step={parts[2] ?? ''} />
      {:else if page === 'access'}
        <Access />
      {:else if page === 'lendNow'}
        <LendNow />
      {:else if page === 'lend'}
        <Friends step={parts.slice(2).join('/')} />
      {:else if page === 'share'}
        <SharePage />
      {:else if page === 'network'}
        <Network />
      {:else if page === 'security'}
        <Security />
      {:else if page === 'keys'}
        <Keys />
      {:else if page === 'events'}
        <Events />
      {:else if page === 'help'}
        <Help />
      {:else if page === 'image'}
        <ImageSound />
      {:else if page === 'videos'}
        <Videos />
      {:else if page === 'station'}
        <StationPage />
      {:else if page === 'advanced'}
        <Advanced />
      {:else if page === 'log'}
        <Log />
      {:else}
        <Home />
      {/if}
    </main>
  {/if}
  <Notice notice={app.toast && { text: app.toast.text, icon: app.toast.kind === 'ok' ? 'ok' : 'alerte' }} ms={600_000} onend={() => (app.toast = null)} />
</div>
