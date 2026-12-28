<!--
  KyberNow Admin (0.90, « Cristal »). La session d'abord : l'entrée tant qu'on n'est pas connecté ; puis la barre,
  les avis qui valent partout, et la page de l'adresse. Les pages : nav.svelte.ts.
-->
<script lang="ts">
  import { onMount, untrack, type Component } from 'svelte'
  import { Notice, theme } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { api, setUnauthorizedHandler } from '../lib/api'
  import { i18n, list, setPlatform, t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { accessReason, app, errorText, kyber, loadKyber, notify, refreshStatus } from '../lib/store.svelte'
  import Access from './Access.svelte'
  import Account from './Account.svelte'
  import AddDevice from './AddDevice.svelte'
  import Band from './Band.svelte'
  import Bar from './Bar.svelte'
  import Entry from './Entry.svelte'
  import Home from './Home.svelte'
  import { session as now } from './live.svelte'
  import { follow, go, href, nav, spaceOf } from './nav.svelte'
  import { a, loadTexts } from './text'
  import Users from './Users.svelte'

  type Session = Awaited<ReturnType<typeof api.session>>
  let session = $state<Session | null>(null)
  let main: HTMLElement | null = $state(null)

  const status = $derived(app.status)
  const computer = $derived(status?.hostname ?? session?.hostname ?? t('app.host.thisComputer'))
  const requests = $derived(status?.pair_requests ?? [])
  const lendRequests = $derived(status?.lend?.requests ?? [])
  const parts = $derived(nav.path.split('/'))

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
  let missed = $state(0)
  async function heartbeat() {
    const before = app.status
    await refreshStatus()
    missed = app.status === before ? missed + 1 : 0
  }
  $effect(() => {
    if (session?.authenticated) return untrack(() => poll(heartbeat, 3000))
  })

  $effect(() => {
    document.title = t('app.title')
  })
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
  async function leave() {
    await api.logout().catch(() => {})
    await loadSession()
  }

  // Les pages d'avant la 0.90, le temps qu'elles passent au nouveau dessin : lues seulement si on les ouvre.
  const OLD: Record<string, () => Promise<{ default: Component }>> = {
    'image-son': () => import('../pages/ImageSound.svelte'),
    enregistrements: () => import('../pages/Recordings.svelte'),
    pret: () => import('../pages/Lend.svelte'),
    systeme: () => import('../pages/System.svelte'),
    appareils: () => import('../pages/Devices.svelte'),
    ensemble: () => import('../pages/Overview.svelte'),
  }
  const old = $derived.by(() => {
    const p = nav.path
    if (p.startsWith('ancien/')) return OLD[p.split('/')[1]]
    if (p === 'reseau') return OLD.appareils
    if (p === 'securite' || p.startsWith('depannage')) return OLD.systeme
    if (p === 'acces/pret') return OLD.pret
    return undefined
  })
  $effect(() => {
    if (old) import('./old.css')
  })
</script>

<div class="kn adm" data-theme={theme.now} data-tint="spectre">
  {#if !session}
    <div class="a-attente"><BlockThumb off={unreachable} />{#if unreachable}<p role="status">{t('common.unreachable')}</p>{/if}</div>
  {:else if !session.authenticated}
    <Entry view={session.configured ? 'connexion' : 'premiere'} {computer} codeFile={session.setup_code_file} account={session.kybernow_login ?? false} ondone={loadSession} />
  {:else if nav.path === 'securite/mot-de-passe'}
    <Entry view="changer" {computer} ondone={() => go('securite')} />
  {:else}
    <Bar current={spaceOf(nav.path)} {computer} onleave={leave} />
    <main class="a-main" bind:this={main}>
      <div class="a-avis">
        {#if missed >= 3}<Band tone="muet" dot="alert" text={t('cristal.band.silent')} action={a('banner.tryAgain')} onpick={heartbeat} />{/if}
        {#if session.remote_admin}<Band icon="route" text={a('banner.youAreUsingAdminRemotely')} action={a('banner.signOut')} onpick={leave} />{/if}
        {#if status?.pending_access?.length}
          <Band text={status.pending_access.every((p) => p.grant) ? a('banner.theStationWillRestartAt', { appareil: list(status.pending_access.map((p) => p.device)) }) : t('cristal.band.pending', { reason: accessReason(status.pending_access) })} action={t(restarting ? 'app.restarting' : 'cristal.band.restartNow')} busy={restarting} onpick={() => restart(t('app.accessRestartDone'))} />
        {:else if status?.restart_pending}
          <Band text={a('advanced.oneSettingHasChangedIt')} action={restarting ? t('app.restarting') : a('advanced.restartTheStation')} busy={restarting} onpick={() => restart(t('app.restartDone'))} />
        {/if}
        {#if requests.length && nav.path !== '' && !nav.path.startsWith('acces/ajouter')}
          <Band text={a('banner.isAskingForAccessWith', { appareil: requests[0].name, code: `${requests[0].code.slice(0, 3)} ${requests[0].code.slice(3)}` })} action={a('banner.viewTheRequest')} href={href('acces/ajouter/code')} />
        {/if}
        {#if lendRequests.length && nav.path !== 'acces/pret'}
          <Band text={t(lendRequests[0].slot ? 'lend.requests.slot' : 'lend.requests.asks', { name: lendRequests[0].name })} action={a('banner.viewTheRequest')} href={href('acces/pret')} />
        {/if}
        {#if (status?.rights_review || status?.rights_notice) && nav.path !== 'acces'}
          <Band dot={status.rights_notice ? 'alert' : 'waiting'} text={t(status.rights_notice ? `app.rightsNotice.${status.rights_notice}` : 'app.rightsReview')} action={t(status.rights_notice ? 'app.rightsNotice.link' : 'app.rightsReviewLink')} href={href('acces')} />
        {/if}
        {#if status?.update_available}<Band text={a('banner.kybernowStationIsAvailableInstalling', { version: status.update_available })} action={a('banner.update')} href={href('depannage')} />{/if}
      </div>
      {#if old}
        <div class="legacy">{#await old() then m}<m.default />{/await}</div>
      {:else if nav.path.startsWith('acces/ajouter')}
        <AddDevice step={parts[2] ?? ''} />
      {:else if nav.path === 'acces/compte'}
        <Account />
      {:else if nav.path.startsWith('acces/utilisateurs')}
        <Users step={parts[2] ?? ''} />
      {:else if parts[0] === 'acces'}
        <Access />
      {:else}
        <Home />
      {/if}
    </main>
  {/if}
  <Notice notice={app.toast && { text: app.toast.text, icon: app.toast.kind === 'ok' ? 'ok' : 'alerte' }} ms={600_000} onend={() => (app.toast = null)} />
</div>
