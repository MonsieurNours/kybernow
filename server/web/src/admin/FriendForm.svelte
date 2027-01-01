<!-- La fiche d'un ami : son identifiant, le compte Steam proposé, ses créneaux. Admin vérifie aussi tout. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Choice, Icon } from '$cristal'
  import { api, type LendFriend, type LendSlot, type LendSteam } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import FormField from './FormField.svelte'
  import Prints from './Prints.svelte'
  import { typedHour } from './look'
  import { href } from './nav.svelte'
  import { a } from './text'

  let { friend, onsaved }: { friend: LendFriend | null; onsaved: (f: LendFriend | null) => void } = $props()
  const start = untrack(() => friend)
  let name = $state(start?.name ?? '')
  let login = $state(start?.login ?? '')
  let password = $state('')
  let steam = $state<LendSteam>(start?.steam ?? 'friend')
  let slots = $state<LendSlot[]>(start?.slots.map((s) => ({ ...s, days: [...s.days] })) ?? [])
  let tried = $state(false)
  let busy = $state(false)
  let deleting = $state(false)
  let deleteButton: HTMLButtonElement | null = $state(null)

  const hour = (x: string) => /^([01]\d|2[0-3]):[0-5]\d$/.test(x)
  const late = (s: LendSlot) => hour(s.start) && hour(s.end) && s.end <= s.start
  const wrong = (s: LendSlot) => late(s) || !hour(s.start) || !hour(s.end)
  const bad = $derived(slots.some((s) => late(s) || (tried && (wrong(s) || !s.days.length))))
  const nameError = $derived(tried && !name.trim() ? t('cristal.lend.name') : '')
  const loginError = $derived(tried && !/^[a-z0-9._-]{3,32}$/.test(login) ? t('lend.friends.loginHint') : '')
  const passwordError = $derived(tried && (friend ? password && password.length < 6 : password.length < 6) ? t('lend.friends.passwordHint') : '')

  function toggle(s: LendSlot, d: number) {
    s.days = s.days.includes(d) ? s.days.filter((x) => x !== d) : [...s.days, d].sort()
  }
  async function save(e: SubmitEvent) {
    e.preventDefault()
    tried = true
    if (nameError || loginError || passwordError || slots.some((s) => wrong(s) || !s.days.length)) return
    busy = true
    const input = { name: name.trim(), login, steam, slots: $state.snapshot(slots), enabled: friend?.enabled ?? true, ...(password ? { password } : {}) }
    try {
      const saved = friend ? await api.updateLendFriend(friend.id, input) : await api.addLendFriend(input)
      notify('ok', t('lend.friends.saved', { name: input.name }))
      onsaved(saved)
    } catch (err) {
      notify('error', errorText(err))
    } finally {
      busy = false
    }
  }
  async function remove() {
    if (!friend) return
    busy = true
    try {
      await api.deleteLendFriend(friend.id)
      notify('ok', t('lend.friends.deleted', { name: friend.name }))
      onsaved(null)
    } catch (err) {
      notify('error', errorText(err))
    } finally {
      busy = false
    }
  }
</script>

<section class="w-cote kn-slab" aria-labelledby="t-ami">
  <h2 id="t-ami">{friend?.name ?? t('lend.admin.friends.newTitle')}</h2>
  <form onsubmit={save} novalidate>
    <div class="w-cote2">
      <FormField label={a('friends.firstName')} bind:value={name} maxlength={40} error={nameError} />
      <FormField look="fixe" label={a('friends.userName')} bind:value={login} maxlength={32} autocapitalize="none" spellcheck="false" error={loginError} />
    </div>
    <FormField type="password" autocomplete="new-password" label={a('friends.password')} bind:value={password} error={passwordError} help={a(friend ? 'friends.leaveEmptyToKeepThe' : 'friends.atLeast6CharactersYour')} />
    <fieldset>
      <legend id="l-steam">{a('friends.steamAccountOffered')}</legend>
      <Choice labelledby="l-steam" options={[{ value: 'friend', label: a('friends.steamChoices.0') }, { value: 'host', label: a('friends.steamChoices.1') }]} value={steam} onpick={(v) => (steam = v as LendSteam)} />
    </fieldset>
    <fieldset>
      <legend>{a('friends.timeSlots')}</legend>
      <p class="w-aide">{a('friends.duringTheirTimeSlotThey')}</p>
      {#each slots as s, i (i)}
        <div class="w-cren">
          <div class="w-jours">
            {#each [1, 2, 3, 4, 5, 6, 7] as d (d)}<button type="button" aria-pressed={s.days.includes(d)} aria-label={a(`friends.days.${d - 1}`)} onclick={() => toggle(s, d)}>{a(`friends.dayInitials.${d - 1}`)}</button>{/each}
          </div>
          <div class="field w-champ fixe"><label for="de-{i}">{a('friends.from')}</label><input id="de-{i}" inputmode="numeric" autocomplete="off" maxlength="6" placeholder="14:00" bind:value={s.start} onchange={() => (s.start = typedHour(s.start))} /></div>
          <div class="field w-champ fixe" class:faux={late(s)}><label for="a-{i}">{a('friends.to')}</label><input id="a-{i}" inputmode="numeric" autocomplete="off" maxlength="6" placeholder="18:00" bind:value={s.end} onchange={() => (s.end = typedHour(s.end))} aria-invalid={late(s) || undefined} aria-describedby={late(s) ? 'e-cren' : undefined} /></div>
          {#if slots.length > 1 || !friend}<Button class="w-ote" size="small" kind="bare" icon="corbeille" onclick={() => (slots = slots.filter((x) => x !== s))}>{t('lend.friends.removeSlot')}</Button>{/if}
        </div>
      {/each}
      {#if bad}<p class="kn-error w-seul" id="e-cren" role="alert"><Icon name="alerte" />{slots.some(late) ? a('friends.theEndMustComeAfter') : t('lend.friends.slotInvalid')}</p>{/if}
      <Button size="small" kind="bare" icon="plus" onclick={() => (slots = [...slots, { days: [], start: '14:00', end: '18:00' }])}>{a('friends.addATimeSlot')}</Button>
    </fieldset>
    <div class="act">
      <Button type="submit" kind="primary" disabled={busy}>{a('common.save')}</Button>
      {#if friend}<Button href={href(`acces/pret/${friend.id}/lien`)}>{a('friends.showTheLink')}</Button>{/if}
      <Button kind="bare" href={href('acces/pret')}>{a('common.cancel')}</Button>
    </div>
  </form>
  {#if friend}
    <Prints who={friend.name} />
    <div class="w-fin">
      <Button size="small" kind="bare" bind:el={deleteButton} onclick={() => (deleting = true)}>{a('friends.deleteSAccount', { personne: friend.name })}</Button>
      <Confirm open={deleting} {busy} text={a('friends.deleteSAccountWillNo', { personne: friend.name })} yes={a('common.delete')} onyes={remove} oncancel={() => (deleting = false)} back={() => deleteButton} />
    </div>
  {/if}
</section>
