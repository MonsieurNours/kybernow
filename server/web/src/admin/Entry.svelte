<!--
  L'entrée d'Admin : le mot de passe, le compte KyberNow, l'oubli, la première visite (le code affiché sur
  l'ordinateur prouve qu'on y a accès) et le changement de mot de passe. Même modèle que les pages du compte.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button, Logo } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { api, ApiError } from '../lib/api'
  import { i18n, setLangChoice, t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import FormField from './FormField.svelte'
  import { href } from './nav.svelte'
  import { a } from './text'

  let {
    view,
    computer,
    codeFile = '',
    account = false,
    ondone,
  }: {
    view: 'connexion' | 'premiere' | 'changer'
    computer: string
    codeFile?: string
    /** « Continuer avec votre compte KyberNow » : rattaché, sur le réseau. */
    account?: boolean
    ondone: () => void
  } = $props()

  let forgotten = $state(false)
  let busy = $state(false)
  let code = $state('')
  let current = $state('')
  let password = $state('')
  let again = $state('')
  let errors = $state<{ code?: string; current?: string; password?: string; again?: string }>({})
  /** Adresse bloquée jusqu'à cet instant (ms). */
  let until = $state(0)
  let now = $state(Date.now())
  const blocked = $derived(until > now)
  const wait = $derived(until - now < 60_000 ? t('cristal.entry.blockedSoon', { n: Math.ceil((until - now) / 1000) }) : t('cristal.entry.blocked', { n: Math.ceil((until - now) / 60_000) }))
  let field: HTMLInputElement | null = $state(null)
  let title: HTMLElement | null = $state(null)

  // La page d'avant s'en va avec son focus (session finie, « Se déconnecter ») : le premier champ le prend.
  onMount(() => {
    if (!document.activeElement || document.activeElement === document.body) field?.focus({ preventScroll: true })
  })

  $effect(() => {
    if (!until) return
    const timer = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(timer)
  })

  let refusedCode = ''
  function refused(e: unknown, where: 'code' | 'current') {
    if (where === 'code') refusedCode = code
    if (e instanceof ApiError && (e.status === 429 || e.data?.seconds)) {
      now = Date.now()
      until = now + Number(e.data?.seconds ?? 600) * 1000
      errors = {}
    } else if (e instanceof ApiError && (e.status === 401 || e.data?.left !== undefined)) {
      const left = Number(e.data?.left ?? 0)
      errors = { [where]: where === 'code' ? a('signIn.thisIsntTheRightCode') : left ? t(left === 1 ? 'cristal.entry.wrongOne' : 'cristal.entry.wrong', { n: left }) : errorText(e) }
    } else if (view === 'premiere') errors = { code: errorText(e) }
    else errors = { [where]: errorText(e) }
    tick().then(() => field?.focus())
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault()
    // Le refus du code reste écrit tant qu'on ne l'a pas changé.
    errors = view === 'premiere' && code === refusedCode ? { code: errors.code } : {}
    if (view !== 'connexion') {
      if (password.length < 10) errors.password = a('signIn.atLeast10Characters')
      if (password !== again) errors.again = a('signIn.theTwoPasswordsAreDifferent')
      if (errors.password || errors.again) return
      errors = {}
    }
    busy = true
    try {
      if (view === 'connexion') await api.login(current)
      else if (view === 'premiere') await api.setup(code.replace(/\s/g, ''), password)
      else {
        await api.changePassword(current, password)
        notify('ok', t('cristal.entry.changed'))
      }
      ondone()
    } catch (err) {
      refused(err, view === 'premiere' ? 'code' : 'current')
    } finally {
      busy = false
    }
  }

  async function withAccount() {
    busy = true
    try {
      window.location.assign((await api.kybernowLogin(window.location.origin, i18n.lang)).url)
    } catch (e) {
      errors = { current: errorText(e) }
      busy = false
    }
  }
  async function turn(on: boolean) {
    forgotten = on
    await tick()
    title?.focus({ preventScroll: true })
  }
</script>

<main class="w-page w-porte">
  <div class="w-corps">
    <header class="w-ptete"><Logo product="admin" />{#if view !== 'changer'}<Button kind="bare" size="small" class="w-langue" lang={i18n.lang === 'fr' ? 'en' : 'fr'} onclick={() => setLangChoice(i18n.lang === 'fr' ? 'en' : 'fr')}>{i18n.lang === 'fr' ? 'English' : 'Français'}</Button>{/if}</header>
    <div class="w-form">
      {#if forgotten}
        <h1 tabindex="-1" bind:this={title}>{a('signIn.chooseAnotherPassword')}</h1>
        <p class="i-lead">{a('signIn.youDoThisOnThe')}</p>
        <ol class="w-pas">
          <li><i>1</i><span>{a('signIn.onClickTheKybernowStation', { ordinateur: computer })}</span></li>
          <li><i>2</i><span>{a('signIn.chooseResetTheAdminPassword')}</span></li>
          <li><i>3</i><span>{a('signIn.comeBackHereThisPage')}</span></li>
        </ol>
        <p class="w-aide">{a('signIn.yourDevicesAndTheirAccess')}</p>
        <Button icon="retour" onclick={() => turn(false)}>{a('common.back')}</Button>
      {:else if view === 'premiere'}
        <h1 tabindex="-1" bind:this={title}>{a('signIn.chooseTheAdminPassword')}</h1>
        <p class="i-lead">{a('signIn.thisIsTheFirstTime')}</p>
        <form onsubmit={submit} novalidate>
          <div>
            <FormField bind:el={field} look="court" autocapitalize="characters" spellcheck="false" autocomplete="one-time-code" label={a('signIn.codeShownOnTheComputer')} bind:value={code} error={blocked ? wait : errors.code} help={a('signIn.clickTheKybernowStationIcon')} />
            <FormField type="password" autocomplete="new-password" label={a('signIn.newPassword')} bind:value={password} error={errors.password} help={errors.password ? undefined : a('signIn.atLeast10Characters')} />
            <FormField type="password" autocomplete="new-password" label={a('signIn.theSameOneAgain')} bind:value={again} error={errors.again} />
          </div>
          <Button type="submit" kind="primary" size="large" disabled={busy || blocked}>{a('signIn.saveAndOpenAdmin')}</Button>
        </form>
        {#if codeFile}<p class="w-aide">{t('login.codeHint', { file: codeFile })}</p>{/if}
      {:else if view === 'changer'}
        <h1 tabindex="-1" bind:this={title}>{a('signIn.changeTheAdminPassword')}</h1>
        <p class="i-lead">{a('signIn.theOtherAdminSessionsWill')}</p>
        <form onsubmit={submit} novalidate>
          <div>
            <FormField bind:el={field} type="password" autocomplete="current-password" label={a('signIn.currentPassword')} bind:value={current} error={blocked ? wait : errors.current} />
            <FormField type="password" autocomplete="new-password" label={a('signIn.newPassword')} bind:value={password} error={errors.password} help={errors.password ? undefined : a('signIn.atLeast10Characters')} />
            <FormField type="password" autocomplete="new-password" label={a('signIn.theSameOneAgain')} bind:value={again} error={errors.again} />
          </div>
          <div class="act"><Button type="submit" kind="primary" size="large" disabled={busy || blocked}>{a('users.changeThePassword')}</Button><Button kind="bare" size="large" href={href('securite')}>{a('common.cancel')}</Button></div>
        </form>
      {:else}
        <h1 tabindex="-1" bind:this={title}>{a('signIn.openAdmin')}</h1>
        <p class="i-lead">{a('signIn.theSettingsOfThisComputer')}</p>
        <form onsubmit={submit} novalidate>
          <div><FormField bind:el={field} type="password" autocomplete="current-password" label={a('signIn.adminPassword')} bind:value={current} error={blocked ? wait : errors.current} /></div>
          {#if blocked}<p class="w-aide">{t('cristal.entry.blockedWhy')}</p>{/if}
          <Button type="submit" kind="primary" size="large" disabled={busy || blocked}>{a('signIn.openAdmin')}</Button>
        </form>
        {#if account}
          <p class="w-ou"><span>{a('common.or')}</span></p>
          <Button size="large" icon="teams" disabled={busy} onclick={withAccount}>{a('signIn.continueWithYourKybernowAccount')}</Button>
          <p class="w-aide">{a('signIn.ifYourAccountHasThe')}</p>
        {/if}
        <p class="w-liens"><Button kind="bare" onclick={() => turn(true)}>{a('signIn.forgottenYourPassword')}</Button></p>
      {/if}
    </div>
    {#if view !== 'changer' && !forgotten}<p class="w-pied">{a('signIn.connectionEncryptedWithThisComputers')}</p>{/if}
  </div>
  <div class="w-vis" aria-hidden="true"><BlockThumb off={forgotten || view === 'premiere' || blocked} /></div>
</main>
