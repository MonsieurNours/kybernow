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
  import { t } from '../lib/i18n/index.svelte'
  import Entry from './Entry.svelte'
  import Share from './Share.svelte'
  import Stage from './Stage.svelte'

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
  let error = $state<string | null>(null)
  async function submit(e: SubmitEvent) {
    e.preventDefault()
    if (!password || working) return
    if (s.kind === 'password') return onpassword(s.friend, password, remember)
    if (s.kind !== 'invite' || !login.trim()) return
    working = true
    error = null
    try {
      onadded(await invoke<string>('lend_add', { link: s.link, candidate: null, login, password, remember }))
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
        if (r.kind === 'ready') onready(r)
        else onclose()
        return
      }
    } catch (x) {
      if (wait === id) {
        wait = null
        error = String(x)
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
</script>

{#snippet account(title: string, text: string, action: string)}
  <Surface {open} onclose={leave} place="dialog" class="borrow" labelledby="borrow-t">
    {#if s.kind === 'invite'}<div class="duo"><BlockThumb /></div>{/if}
    <h2 id="borrow-t">{title}</h2>
    <p>{text}</p>
    <form onsubmit={submit}>
      <Entry label={L('username')} autocomplete="username" readonly={s.kind === 'password'} disabled={working} bind:value={login} />
      <Entry label={L('password')} secret autocomplete="current-password" disabled={working} bind:value={password} {error} oninput={() => (error = null)} />
      <label class="keep"><input type="checkbox" bind:checked={remember} disabled={working} />{L('rememberThePassword')}</label>
      <div class="acts"><Button kind="primary" size="large" type="submit" disabled={working || !login.trim() || !password}>{action}</Button><Button kind="bare" size="large" disabled={working} onclick={leave}>{f('cancel')}</Button></div>
    </form>
  </Surface>
{/snippet}

{#if s.kind === 'invite'}
  {@render account(host ? L('isLendingYouTheirComputer', { h: host }) : L('withAFriendAccount'), L('itsAddedToYourHome', { identifiant: s.invite.login }), L('add'))}
{:else if s.kind === 'password'}
  {@render account(L('borrowFrom', { h: host }), L('withTheAccountGaveYou', { h: host }), L('borrow'))}
{:else if s.kind === 'preparing'}
  <Stage look={{ at: 'journey', life: 0.5, picture: null, beam: 0.3 }} name={theirs} dot="waiting" title={L('gettingTheComputerReady')} />
{:else if s.kind === 'waiting'}
  {#if error}
    <Stage look={{ at: 'journey', life: 0.42, picture: null }} name={theirs} title={error} lead={L(left > 0 ? 'youCanAskAnotherTime' : 'theRequestLasted2Minutes')} actions={[left > 0 ? null : { label: L('askAgain'), main: true, run: onagain }, { label: f('close'), run: onclose }]} />
  {:else}
    <Stage look={{ at: 'journey', life: 1, picture: null, beam: 0.5 }} name={theirs} dot="waiting" title={L('waitingFor', { h: host })} lead={L('withoutAnAnswerTheRequest', { t: clock })} onback={() => (withdraw(), onclose())} actions={[{ label: f('cancel'), run: () => (withdraw(), onclose()) }]}>
      {#snippet body()}<Share left={left / 120} />{/snippet}
    </Stage>
  {/if}
{:else}
  <Stage
    look={{ at: 'journey', life: 0.75, picture: null }}
    name={theirs}
    title={s.end.come_back ? L('theConnectionDropped') : (s.end.text ?? theirs)}
    lead={s.end.come_back ? t('lend.come_back_hint') : ''}
    actions={s.end.come_back ? [{ label: L('comeBack'), main: true, run: oncomeback }, { label: f('close'), run: onclose }] : [{ label: f('close'), run: onclose }]}
  />
{/if}

<style>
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
    font-size: 104px;
    margin: -8px 0 8px -8px;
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
