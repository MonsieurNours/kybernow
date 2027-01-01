<!--
  Emprunter l'ordinateur d'un ami (docs/pret.md) : le mot de passe de son compte, l'attente de sa réponse, l'invitation
  reçue par un lien, et la fin du prêt avec un quart d'heure pour revenir après une coupure.
-->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { Button, Surface } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import { invoke, type Friend, type LendSheetKind, type LendWaitOutcome, type LoanReady } from '../lib/api'
  import { sounds } from '../lib/sounds'
  import { t } from '../lib/i18n/index.svelte'
  import Entry from './Entry.svelte'
  import Groups from './Groups.svelte'
  import Loan, { type LoanFacts } from '../cristal/Loan.svelte'
  import LoanEnd from './LoanEnd.svelte'
  import { show } from './look.svelte'

  let { sheet, onclose, onadded, onpassword, onready, onagain, oncomeback }: {
    sheet: LendSheetKind
    onclose: () => void
    onadded: (id: string) => void
    onpassword: (friend: Friend, password: string, remember: boolean) => void
    onready: (loan: LoanReady) => void
    /** « Demander à nouveau », après deux minutes sans réponse. */
    onagain: () => void
    oncomeback: () => void
  } = $props()
  const s = untrack(() => sheet)
  const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
  const f = (k: string) => tx('link', `start.common.${k}`)
  const A = (k: string, v = {}) => tx('link', `start.${k}`, v)

  let open = $state(true)
  function leave() {
    if (!open || working) return
    open = false
    setTimeout(onclose, 380)
  }

  // ── Un compte d'ami : invitation reçue, mot de passe demandé ──────────────
  let login = $state(s.kind === 'invite' ? s.invite.login : s.kind === 'password' ? s.friend.login : '')
  let password = $state('')
  let remember = $state(s.kind === 'password' ? s.friend.remember : true)
  let working = $state(false)
  let error = $state<string | null>(s.kind === 'password' ? (s.refused ?? null) : null)
  /** Un lien se vérifie comme les autres : l'empreinte vue d'ici, comparée à l'œil, avant de garder l'ordinateur. */
  let seen = $state<{ fingerprint: string; computer: string | null } | null>(null)
  let wrong = $state(false)
  async function add(compared: string | null) {
    if (s.kind !== 'invite') return
    working = true
    error = null
    try {
      onadded(await invoke<string>('lend_add', { link: s.link, candidate: null, compared, login, password, remember }))
    } catch (x) {
      error = String(x)
    } finally {
      working = false
    }
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault()
    if (working || (!password && s.kind !== 'invite')) return
    if (s.kind === 'password') return onpassword(s.friend, password, remember)
    if (s.kind !== 'invite' || !login.trim()) return
    working = true
    error = null
    try {
      const r = await invoke<{ kind: 'known' | 'compare' | 'wrong'; fingerprint: string | null; computer: string | null }>('lend_look', { link: s.link })
      if (r.kind === 'known') await add(null)
      else if (r.kind === 'wrong') wrong = true
      else seen = { fingerprint: r.fingerprint!, computer: r.computer }
    } catch (x) {
      error = String(x)
    } finally {
      working = false
    }
  }

  // ── La demande : deux minutes, puis elle s'arrête d'elle-même ─────────────
  let wait: number | null = s.kind === 'waiting' ? s.wait : null
  const ends = Date.now() + 120_000
  let left = $state(120)
  const clock = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`)
  if (wait !== null) void follow(wait)
  async function follow(id: number) {
    const timer = setInterval(() => (left = Math.max(0, Math.ceil((ends - Date.now()) / 1000))), 1000)
    try {
      while (wait === id) {
        const r = await invoke<LendWaitOutcome>('lend_wait', { wait: id })
        if (wait !== id) return
        if (r.kind === 'waiting') continue
        wait = null
        if (r.kind === 'ready') {
          void sounds.play('key')
          onready(r)
        } else onclose()
        return
      }
    } catch (x) {
      if (wait === id) {
        wait = null
        error = String(x)
        void sounds.play('snag')
      }
    } finally {
      clearInterval(timer)
    }
  }
  function withdraw() {
    if (wait !== null) invoke('lend_cancel', { wait }).catch(() => {})
    wait = null
  }
  onDestroy(withdraw)
  const host = $derived(s.kind === 'waiting' || s.kind === 'preparing' ? s.host : s.kind === 'end' ? s.end.host : s.kind === 'password' ? s.friend.owner : (s.invite.host ?? ''))
  const theirs = $derived(host ? L('sComputer', { h: host }) : t('lend.brand'))
  const loan = $derived.by((): LoanFacts | null => {
    if (s.kind === 'preparing') return { key: 'preparing', dot: 'waiting', state: theirs, title: L('gettingTheComputerReady'), busy: true, actions: [] }
    if (s.kind !== 'waiting') return null
    const close = { id: 'close', label: L('close'), run: onclose }
    // La réponse, telle que le cœur la dit ; sans réponse en deux minutes, on peut redemander.
    if (error) return { key: 'no', dot: 'off', state: theirs, title: error, text: L(left > 0 ? 'youCanAskAnotherTime' : 'theRequestLasted2Minutes'), actions: left > 0 ? [close] : [{ id: 'again', label: L('askAgain'), main: true, run: onagain }, close] }
    return { key: 'waiting', dot: 'waiting', state: theirs, title: L('waitingFor', { h: host }), text: L('withoutAnAnswerTheRequest', { t: clock }), left: left / 120, actions: [{ id: 'cancel', label: L('cancel'), run: () => (withdraw(), onclose()) }] }
  })
  $effect(() => (loan ? show({ at: 'loan', life: 1, picture: null }) : undefined))
</script>

{#snippet account(title: string, text: string, action: string)}
  <Surface focus="input:not([readonly])" {open} onclose={leave} place="dialog" class="borrow" labelledby="borrow-t">
    {#if s.kind === 'invite'}<div class="duo"><BlockThumb /></div>{/if}
    <h2 id="borrow-t">{title}</h2>
    <p>{text}</p>
    <form onsubmit={submit}>
      {#if s.kind !== 'invite'}
        <Entry tight label={L('username')} autocomplete="username" readonly={s.kind === 'password'} disabled={working} bad={!!error} bind:value={login} />
        <Entry tight label={L('password')} secret autocomplete="current-password" disabled={working} bind:value={password} bad={!!error} oninput={() => (error = null)} />
        <label class="keep"><input type="checkbox" bind:checked={remember} disabled={working} />{L('rememberThePassword')}</label>
      {/if}
      {#if error}<p class="no" role="alert">{error}</p>{/if}
      <div class="acts"><Button kind="primary" size="large" type="submit" disabled={working || !login.trim() || (!password && s.kind !== 'invite')}>{action}</Button><Button kind="bare" size="large" disabled={working} onclick={leave}>{f('cancel')}</Button></div>
    </form>
  </Surface>
{/snippet}

{#if wrong}
  <Surface {open} onclose={leave} place="dialog" class="borrow" labelledby="borrow-t">
    <h2 id="borrow-t">{A('wrongComputer.dontGoAnyFurther')}</h2>
    <p>{A('wrongComputer.thisIsntTheComputerYou')}</p>
    <div class="acts"><Button kind="primary" size="large" onclick={leave}>{f('backToHome')}</Button></div>
  </Surface>
{:else if seen}
  <Surface {open} onclose={leave} place="dialog" class="borrow" labelledby="borrow-t">
    <h2 id="borrow-t">{A('checkComputer.isThisReally', { n: seen.computer ?? theirs })}</h2>
    <p>{A('checkComputer.lookAtAdminOnThe')}</p>
    <div class="print"><Groups fingerprint={seen.fingerprint} /><p class="hint">{t('add.compare_admin')}</p></div>
    {#if error}<p class="no" role="alert">{error}</p>{/if}
    <div class="acts"><Button kind="primary" size="large" disabled={working} onclick={() => add(seen!.fingerprint)}>{A('checkComputer.theyMatch')}</Button><Button size="large" disabled={working} onclick={() => (wrong = true)}>{A('checkComputer.theyreDifferent')}</Button></div>
  </Surface>
{:else if s.kind === 'invite'}
  {@render account(host ? L('isLendingYouTheirComputer', { h: host }) : L('withAFriendAccount'), L('itsAddedToYourHome', { identifiant: s.invite.login }), L('add'))}
{:else if s.kind === 'password'}
  {@render account(L('borrowFrom', { h: host }), L('withTheAccountGaveYou', { h: host }), L('borrow'))}
{:else if loan}<Loan facts={loan} />{:else if s.kind === 'end'}<LoanEnd end={s.end} at={ends - 120_000} {onclose} {oncomeback} />{/if}

<style>
  .print {
    margin-top: 18px;
  }
  .hint {
    margin-top: 10px;
    color: var(--kn-muted);
  }
  :global(.at-dialog > .surface.borrow) {
    width: min(480px, 100% - 40px);
    padding: 32px 34px 28px;
  }
  h2 {
    font-size: 29px;
    letter-spacing: -0.024em;
  }
  h2 + p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  form {
    display: grid;
    gap: 14px;
    margin-top: 18px;
  }
  .duo {
    display: flex;
    font-size: 104px;
    margin: -7px 0 13.2px -8px;
  }
  .no {
    font-weight: 550;
    color: var(--kn-bad);
  }
  .keep {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
  }
  .keep input {
    width: 22px;
    height: 22px;
    accent-color: var(--kn-fill);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 4px;
  }
</style>
