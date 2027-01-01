<!-- L'invitation à ajouter un ordinateur (docs/invitations.md) : son mot de passe, donné par la personne qui le gère. -->
<script lang="ts">
  import { Button, Surface } from '$cristal'
  import { invoke, type InviteAdded, type InviteRefusal } from '../lib/api'
  import { tx } from '$cristal/texts'
  import { t } from '../lib/i18n/index.svelte'
  import Compare from './Compare.svelte'
  import Entry from './Entry.svelte'
  import Wait from './Wait.svelte'

  let { ticket, computer, onclose, onadded }: { ticket: number; computer: string; onclose: () => void; onadded: (added: InviteAdded) => void } = $props()
  let password = $state('')
  let working = $state(false)
  let error = $state<string | null>(null)
  let open = $state(true)
  function leave() {
    if (!open || working) return
    open = false
    setTimeout(onclose, 380)
  }
  /** L'empreinte d'Admin, comparée avant que le mot de passe soit demandé. */
  let seen = $state<string | null>(null)
  let compared = $state<string | null>(null)
  let wrong = $state(false)
  let silent = $state<string | null>(null)
  async function look() {
    silent = null
    try {
      const r = await invoke<{ kind: 'known' | 'compare' | 'wrong'; fingerprint: string | null }>('invite_look', { ticket })
      if (r.kind === 'wrong') wrong = true
      else if (r.kind === 'known') compared = r.fingerprint
      else seen = r.fingerprint
    } catch (e) {
      silent = String(e)
    }
  }
  void look()
  async function add() {
    if (working || !compared || !password.trim()) return
    working = true
    error = null
    try {
      onadded(await invoke<InviteAdded>('invite_redeem', { ticket, compared, password }))
    } catch (e) {
      const r = e as InviteRefusal | string
      error = typeof r === 'object' && r && 'message' in r ? r.message : String(r)
    } finally {
      working = false
    }
  }
</script>

<Surface {open} onclose={leave} place="dialog" class="invite" labelledby="invite-t">
  {#if wrong}
    <h2 id="invite-t">{tx('link', 'start.wrongComputer.dontGoAnyFurther')}</h2>
    <p>{tx('link', 'start.wrongComputer.thisIsntTheComputerYou')}</p>
    <div class="acts end"><Button kind="primary" size="large" onclick={leave}>{tx('link', 'start.common.backToHome')}</Button></div>
  {:else if seen && !compared}
    <Compare id="invite-t" name={computer} fingerprint={seen} onsame={() => (compared = seen)} onwrong={() => (wrong = true)} />
  {:else}
  <h2 id="invite-t">{computer ? t('invite.title', { name: computer }) : t('invite.title_unnamed')}</h2>
  <p>{t('invite.help')}</p>
  <form onsubmit={(e) => (e.preventDefault(), add())}>
    <Entry tight label={t('invite.password')} secret placeholder="xxxx-xxxx-xxxx" maxlength={40} disabled={working || !compared} bind:value={password} {error} oninput={() => (error = null)} />
    {#if !compared && !silent}<Wait text={tx('link', 'start.address.lookingForTheComputer')} />{/if}
    {#if silent}<p class="no" role="alert">{silent}</p>{/if}
    {#if working}<Wait text={computer ? t('invite.adding', { name: computer }) : t('invite.adding_unnamed')} />{/if}
    <div class="acts">{#if silent}<Button kind="primary" size="large" onclick={look}>{tx('session', 'connectionLost.tryAgain')}</Button>{:else}<Button kind="primary" size="large" type="submit" disabled={working || !compared || !password.trim()}>{t('invite.add')}</Button>{/if}<Button kind="bare" size="large" disabled={working} onclick={leave}>{tx('link', 'start.common.cancel')}</Button></div>
  </form>
  {/if}
</Surface>

<style>
  :global(.at-dialog > .surface.invite) {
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
  .no {
    color: var(--kn-bad);
    font-weight: 550;
  }
  .acts.end {
    margin-top: 20px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 4px;
  }
</style>
