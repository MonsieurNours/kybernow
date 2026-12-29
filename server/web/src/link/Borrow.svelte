<!--
  « Ordinateur de {hôte} » (prêt de l'ordinateur, docs/pret.md) : le lien
  d'invitation d'un ami (`/link/?borrow=lea`). Son identifiant (prérempli),
  son mot de passe (retenu dans ce navigateur seulement s'il le demande), puis
  l'état de l'ordinateur (« Disponible », « Occupé »…), son créneau, et
  « Emprunter » ou « Demander à {hôte} ». Sans mot de passe d'Admin. Textes de
  docs/link-ui.md (« Prêt de l'ordinateur », « L'ami »).
-->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Dot, Field } from '$cristal'
  import { lend, LendRefusal, type LendStatus } from './backend'
  import { isIsolated } from './device'
  import { hostFromUrl, isActive, lendRefusalText, loadAccount, saveAccount, type BorrowStart } from './lend'
  import { loadName } from './share'
  import { tName } from './names'
  import { dayName, hourText } from '../lib/lend'
  import { t } from '../lib/i18n/index.svelte'

  let {
    login: initialLogin,
    password: initialPassword = '',
    hostname = null,
    error: initialError = '',
    onBorrow,
  }: {
    /** Identifiant du lien d'invitation (ou celui du dernier essai). */
    login: string
    /** Mot de passe du dernier essai, gardé en mémoire le temps de la page (jamais écrit sans « Retenir »). */
    password?: string
    /** Nom de l'ordinateur, s'il est connu (jamais par le relais). */
    hostname?: string | null
    /** Refus laissé par une session d'emprunt qui n'a pas pu commencer. */
    error?: string
    onBorrow: (start: BorrowStart) => void
  } = $props()

  const saved = untrack(() => loadAccount(initialLogin))
  let login = $state(untrack(() => initialLogin))
  let password = $state(untrack(() => initialPassword) || saved.password || '')
  let remember = $state(!!saved.password)
  let error = $state(untrack(() => initialError))
  let busy = $state(false)
  /** Identifiant et mot de passe acceptés : l'état de l'ordinateur, relu de temps en temps. */
  let status = $state<LendStatus | null>(null)
  /** Admin injoignable (ou le relais) une fois le compte accepté : « Hors ligne ». */
  let offline = $state(false)
  /** Trop d'essais : le bouton attend la fin du délai donné par la Station. */
  let waiting = $state(false)
  let waitTimer: ReturnType<typeof setTimeout> | null = null

  /** Le prénom du lien d'invitation, jusqu'à ce que la Station donne le sien. */
  const invitedBy = hostFromUrl()
  const host = $derived(status?.host ?? saved.host ?? invitedBy)
  const computer = $derived(status?.computer ?? saved.computer ?? hostname)
  /** Ce navigateur a le prêt en cours (fenêtre fermée, réseau perdu) : « Revenir ». */
  const mine = $derived(!!status && status.state === 'lent' && (status.mine === true || isActive({ login: login.trim() })))
  const cardState = $derived(offline ? 'offline' : (status?.state ?? null))
  const stateText = $derived(cardState ? t(`lend.friend.state.${cardState}`) : '')
  const slotLine = $derived.by(() => {
    const slot = status?.slot
    if (!slot?.next) return ''
    if (slot.now) return t('lend.friend.slotNow', { end: hourText(slot.next.end) })
    const start = new Date(slot.next.start * 1000)
    const day = dayName(start.getDay() === 0 ? 7 : start.getDay())
    return t('lend.friend.slotNext', { day, start: hourText(slot.next.start), end: hourText(slot.next.end) })
  })
  /** Ordinateur utilisé, hors de son créneau : il faut demander à l'hôte. */
  const asks = $derived(status?.state === 'busy' && !status.slot?.now)
  const canBorrow = $derived(!!status && !offline && (status.state === 'free' || status.state === 'busy' || mine))

  /** `keep` : le refus laissé par l'essai d'avant reste affiché (retour d'une session d'emprunt). */
  async function check(keep = false) {
    if (busy || !login.trim() || !password) return
    busy = true
    if (!keep) error = ''
    try {
      status = await lend.status(login.trim(), password)
      offline = false
      saveAccount(login.trim(), { host: status.host, computer: status.computer, password: remember ? password : null })
    } catch (e) {
      if (e instanceof LendRefusal && (e.kind === 'network' || e.kind === 'relay') && status) {
        offline = true
      } else {
        status = null
        error = lendRefusalText(e, host)
        if (e instanceof LendRefusal && e.kind === 'too_many') {
          waiting = true
          if (waitTimer) clearTimeout(waitTimer)
          waitTimer = setTimeout(() => (waiting = false), Math.min(e.retryAfter ?? 60, 90) * 1000)
        }
      }
    } finally {
      busy = false
    }
  }

  onMount(() => {
    // Mot de passe retenu : l'état tout de suite.
    if (password) check(true)
    // L'état relu toutes les 30 s (les essais sont comptés : 10 par minute et par adresse).
    const timer = setInterval(() => status && !waiting && check(true), 30_000)
    return () => {
      clearInterval(timer)
      if (waitTimer) clearTimeout(waitTimer)
    }
  })

  function submit(e: SubmitEvent) {
    e.preventDefault()
    check()
  }

  function rememberChanged() {
    // Décoché : le mot de passe est oublié tout de suite ; coché, il est retenu au prochain essai accepté.
    if (!remember) saveAccount(login.trim(), { password: null })
    else if (status) saveAccount(login.trim(), { password })
  }

  function borrow() {
    if (!status || !canBorrow) return
    if (!isIsolated) {
      error = t('web.home.blockedIsolation')
      return
    }
    error = ''
    onBorrow({ request: { login: login.trim(), password }, name: loadName(), host: status.host })
  }
</script>

<main class="col">
  <p class="state">
    {#if computer || status}<Dot state={cardState === 'free' || mine ? 'on' : cardState === 'busy' ? 'waiting' : 'off'} />{/if}
    {#if computer}<b>{computer}</b>{/if}
    {#if status}<span class={computer ? 'kn-second' : ''} role="status">{stateText}</span>{/if}
  </p>
  <h1 class="ask">{host ? tName('lend.friend.card', 'host', host) : t('lend.friend.titleUnknown')}</h1>
  {#if status}
    {#if slotLine}<p class="kn-second">{slotLine}</p>{/if}
    {#if mine}<p class="kn-second">{t('lend.friend.comeBackHint')}</p>{/if}
    {#if error}<p class="kn-error" role="alert">{error}</p>{/if}
    <div class="acts">
      {#if offline}<Button kind="primary" size="large" disabled={busy || waiting} onclick={() => check()}>{t('web.home.retry')}</Button>
      {:else}<Button kind="primary" size="large" disabled={!canBorrow || busy} onclick={borrow}>{mine ? t('lend.friend.comeBack') : asks && host ? t('lend.friend.ask', { host }) : t('lend.friend.borrow')}</Button>{/if}
    </div>
    <p class="more"><span class="kn-code-text">{login}</span> <button type="button" class="link" onclick={() => (status = null)}>{t('lend.friends.edit')}</button></p>
  {:else}
    {#if host}<p class="kn-second">{t('lend.friend.invited', { host })}</p>{/if}
    <form class="ask-form" onsubmit={submit} novalidate>
      <Field label={t('lend.friend.login')} bind:value={login} autocomplete="username" autocapitalize="none" spellcheck="false" />
      <Field label={t('lend.friend.password')} type="password" bind:value={password} autocomplete="current-password" />
      <div>
        <label class="check"><input type="checkbox" bind:checked={remember} onchange={rememberChanged} /><span>{t('lend.friend.remember')}</span></label>
        {#if remember}<p class="kn-second">{t('lend.friend.rememberHelp')}</p>{/if}
      </div>
      {#if error}<p class="kn-error" role="alert">{error}</p>{/if}
      <div class="acts"><Button type="submit" kind="primary" size="large" disabled={busy || waiting || !login.trim() || !password}>{t(busy ? 'web.gate.wait' : 'web.gate.continue')}</Button></div>
    </form>
  {/if}
</main>
