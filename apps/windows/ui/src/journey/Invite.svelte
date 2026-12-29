<!-- L'invitation à ajouter un ordinateur (docs/invitations.md) : son mot de passe, donné par la personne qui le gère. -->
<script lang="ts">
  import { invoke, type InviteAdded, type InviteRefusal } from '../lib/api'
  import { tx } from '$cristal/texts'
  import { t } from '../lib/i18n/index.svelte'
  import Entry from './Entry.svelte'
  import Stage from './Stage.svelte'
  import Wait from './Wait.svelte'

  let { ticket, computer, onclose, onadded }: { ticket: number; computer: string; onclose: () => void; onadded: (added: InviteAdded) => void } = $props()
  let password = $state('')
  let working = $state(false)
  let error = $state<string | null>(null)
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

<Stage look={{ at: 'journey', life: 0, picture: null, beam: 0.7 }} title={computer ? t('invite.title', { name: computer }) : t('invite.title_unnamed')} lead={t('invite.help')} onback={() => !working && onclose()} onsubmit={add} actions={[{ label: t('invite.add'), main: true, submit: true, disabled: working || !password.trim() }, { label: tx('link', 'start.common.cancel'), disabled: working, run: onclose }]}>
  {#snippet body()}
    <Entry tight label={t('invite.password')} secret mono placeholder="xxxx-xxxx-xxxx" maxlength={40} disabled={working} bind:value={password} {error} oninput={() => (error = null)} />
    {#if working}<Wait text={computer ? t('invite.adding', { name: computer }) : t('invite.adding_unnamed')} />{/if}
  {/snippet}
</Stage>
