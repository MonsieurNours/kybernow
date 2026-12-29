<!-- L'invitation à ajouter un ordinateur (docs/invitations.md) : son mot de passe, donné par la personne qui le gère. -->
<script lang="ts">
  import { Button, Surface } from '$cristal'
  import { invoke, type InviteAdded, type InviteRefusal } from '../lib/api'
  import { tx } from '$cristal/texts'
  import { t } from '../lib/i18n/index.svelte'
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
  async function add() {
    if (working || !password.trim()) return
    working = true
    error = null
    try {
      onadded(await invoke<InviteAdded>('invite_redeem', { ticket, password }))
    } catch (e) {
      const r = e as InviteRefusal | string
      error = typeof r === 'object' && r && 'message' in r ? r.message : String(r)
    } finally {
      working = false
    }
  }
</script>

<Surface {open} onclose={leave} place="dialog" class="invite" labelledby="invite-t">
  <h2 id="invite-t">{computer ? t('invite.title', { name: computer }) : t('invite.title_unnamed')}</h2>
  <p>{t('invite.help')}</p>
  <form onsubmit={(e) => (e.preventDefault(), add())}>
    <Entry tight label={t('invite.password')} secret mono placeholder="xxxx-xxxx-xxxx" maxlength={40} disabled={working} bind:value={password} {error} oninput={() => (error = null)} />
    {#if working}<Wait text={computer ? t('invite.adding', { name: computer }) : t('invite.adding_unnamed')} />{/if}
    <div class="acts"><Button kind="primary" size="large" type="submit" disabled={working || !password.trim()}>{t('invite.add')}</Button><Button kind="bare" size="large" disabled={working} onclick={leave}>{tx('link', 'start.common.cancel')}</Button></div>
  </form>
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
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 4px;
  }
</style>
