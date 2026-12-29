<!-- Les identifiants tapés dans KyberNow Link. Un appareil ajouté par code a son propre accès : il se gère dans Accès. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { Button, Icon } from '$cristal'
  import { api, type User } from '../lib/api'
  import { list, t } from '../lib/i18n/index.svelte'
  import { errorText, markRestartPending, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, watch } from './data.svelte'
  import FormField from './FormField.svelte'
  import { go, href } from './nav.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  /** `''`, ou `ajout`. */
  let { step }: { step: string } = $props()

  watch(['users', 'devices'], 15_000)
  /** Le compte d'exemple, avec son mot de passe d'origine : à part, avec ce qu'il faut faire. */
  const insecure = $derived((data.users ?? []).find((u) => !u.device && u.insecure_default) ?? null)
  const people = $derived((data.users ?? []).filter((u) => !u.device && u !== insecure))
  const adding = $derived(step === 'ajout')

  let name = $state('')
  let password = $state('')
  let touched = $state(false)
  let busy = $state(false)
  /** Le compte dont on change le mot de passe, ou qu'on supprime. */
  let editing = $state<string | null>(null)
  let next = $state('')
  let deleting = $state<string | null>(null)
  let first: HTMLInputElement | null = $state(null)

  const nameError = $derived(name && (data.users ?? []).some((u) => u.username === name.trim()) ? a('users.thisUserNameAlreadyExists') : touched && !name.trim() ? t('cristal.users.name') : '')
  const passwordError = $derived(touched && password.length < 8 ? a('users.atLeast8Characters') : '')

  $effect(() => {
    if (adding) tick().then(() => first?.focus({ preventScroll: true }))
  })

  function usedBy(u: User): string {
    if (u.insecure_default) return t('users.accounts.originalPassword')
    const names = (data.devices ?? []).filter((d) => d.user === u.username && !d.own_account).map((d) => d.name)
    return names.length ? t('cristal.users.usedBy', { devices: list(names) }) : t('cristal.users.unused')
  }

  async function run(call: () => Promise<{ users: User[] }>, done: string): Promise<boolean> {
    busy = true
    try {
      put('users', (await call()).users)
      markRestartPending()
      notify('ok', done)
      return true
    } catch (e) {
      notify('error', errorText(e))
      return false
    } finally {
      busy = false
    }
  }
  async function add(e: SubmitEvent) {
    e.preventDefault()
    touched = true
    const user = name.trim()
    if (!user || nameError || password.length < 8) return
    if (await run(() => api.upsertUser(user, password), t('users.accountAdded', { user }))) {
      name = password = ''
      touched = false
      go('acces/utilisateurs')
    }
  }
  async function change(e: SubmitEvent, user: string) {
    e.preventDefault()
    if (next.length < 8) return
    if (await run(() => api.upsertUser(user, next), t('users.passwordChanged', { user }))) editing = null
  }
  async function remove(user: string) {
    if (await run(() => api.deleteUser(user), t('users.accountRemoved', { user }))) deleting = null
  }
  function edit(user: string) {
    editing = editing === user ? null : user
    deleting = null
    next = ''
  }
</script>

{#snippet more(u: User)}
  <Confirm open={deleting === u.username} {busy} text={t('users.confirmRemove', { user: u.username, consequence: t('users.removeConsequence') })} yes={a('common.delete')} onyes={() => remove(u.username)} oncancel={() => (deleting = null)} />
  {#if editing === u.username}
    <form class="w-change" onsubmit={(e) => change(e, u.username)} novalidate>
      <FormField type="password" autocomplete="new-password" label={t('users.accounts.newPasswordFor', { user: u.username })} bind:value={next} help={a('users.atLeast8Characters')} />
      <div class="act"><Button type="submit" size="small" disabled={busy || next.length < 8}>{a('common.save')}</Button><Button size="small" kind="bare" onclick={() => (editing = null)}>{a('common.cancel')}</Button></div>
    </form>
  {/if}
{/snippet}

<div class="w-corps">
  <Title title={a('users.users')} text={a('users.forDevicesThatConnectWith')}>
    {#if !adding}<Button kind="primary" icon="plus" href={href('acces/utilisateurs/ajout')}>{a('users.addAPerson')}</Button>{/if}
  </Title>
  <div class="w-col">
    {#if insecure}
      <div class="w-alerte" role="alert">
        <Icon name="alerte" />
        <div>
          <b>{a('users.theUserNameUserStill').replace('user', insecure.username)}</b>
          <p>{a('users.anyoneCanFindItOn')}</p>
          <div class="act">
            <Button size="small" disabled={busy} onclick={() => edit(insecure.username)}>{a('users.changeThePassword')}</Button>
            <Button size="small" kind="bare" disabled={busy || (data.users?.length ?? 0) < 2} onclick={() => ((deleting = insecure.username), (editing = null))}>{a('common.delete')}</Button>
          </div>
          {@render more(insecure)}
        </div>
      </div>
    {/if}
    <h2>{a('users.people')}</h2>
    <ul class="w-liste">
      {#each people as u (u.username)}
        <li>
          <Icon name="accounts" />
          <div>
            <b><span class="kn-code-text">{u.username}</span></b><small>{usedBy(u)}</small>
            {@render more(u)}
          </div>
          <Button size="small" aria-expanded={editing === u.username} onclick={() => edit(u.username)}>{a('users.changeThePassword')}</Button>
          {#if (data.users?.length ?? 0) > 1}<button type="button" class="o-ic" aria-label="{a('common.delete')} {u.username}" onclick={() => ((deleting = u.username), (editing = null))}><Icon name="corbeille" /></button>{/if}
        </li>
      {/each}
    </ul>
    <h2>{a('users.devicesAddedWithACode')}</h2>
    <p class="w-aide">{a('users.theyHaveTheirOwnAccess')}</p>
    <Button href={href('acces')}>{a('users.viewAccess')}</Button>
  </div>
  {#if adding}
    <section class="w-cote kn-slab" aria-labelledby="t-ajout">
      <h2 id="t-ajout">{a('users.addAPerson')}</h2>
      <p>{a('users.theyWillEnterThisUser')}</p>
      <form onsubmit={add} novalidate>
        <FormField bind:el={first} label={a('users.userName')} bind:value={name} error={nameError} help={a('users.lowerCaseLettersDigitsDot')} autocapitalize="none" spellcheck="false" />
        <FormField type="password" autocomplete="new-password" label={a('users.password')} bind:value={password} error={passwordError} help={passwordError ? undefined : a('users.atLeast8Characters')} />
        <div class="act"><Button type="submit" kind="primary" disabled={busy}>{a('common.add')}</Button><Button kind="bare" href={href('acces/utilisateurs')}>{a('common.cancel')}</Button></div>
      </form>
      <p class="w-aide">{a('users.theStationRestartsAtThe')}</p>
    </section>
  {/if}
</div>
