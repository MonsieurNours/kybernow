<!-- « Utiliser un autre relais » : l'adresse est essayée pendant la frappe. -->
<script lang="ts">
  import { Button, Dot, Field, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import { send } from './bridge'
  import { app, DEFAULT_RELAY, replies, type RelayAnswer } from './state.svelte'

  let { open, onclose, from }: { open: boolean; onclose: () => void; from: () => Element | null } = $props()
  const T = (key: string, vars = {}) => tx('installer', `access.relay.${key}`, vars)
  let address = $state('')
  let answer = $state<RelayAnswer | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined

  $effect(() => {
    if (!open) return
    address = app.relay === DEFAULT_RELAY ? '' : app.relay
    answer = null
    replies.relay = (e) => {
      if (e.input === address.trim()) answer = e
    }
  })
  $effect(() => {
    const wanted = address.trim()
    answer = null
    clearTimeout(timer)
    if (open && wanted) timer = setTimeout(() => send({ cmd: 'relayProbe', address: wanted }), 450)
  })
  function use(e: SubmitEvent) {
    e.preventDefault()
    if (!answer?.ok) return
    app.relay = answer.address
    // Sans comptes, il sert au partage et à l'accès hors de chez soi : réglé tout de suite, le mot de passe reste à choisir.
    if (!answer.accounts) {
      send({ cmd: 'accountLater', relay: answer.address })
      app.access = 'local'
    }
    onclose()
  }
  function back() {
    app.relay = DEFAULT_RELAY
    onclose()
  }
  const error = $derived(answer && !answer.ok ? T(answer.error === 'bad_address' ? 'bad' : 'unreachable') : null)
</script>

<Surface {open} {onclose} {from} place="dialog" labelledby="relay-title">
  <form class="i-dialog" onsubmit={use}>
    <h2 id="relay-title">{T('title')}</h2>
    <p class="kn-second">{T('text')}</p>
    <Field label={T('field')} bind:value={address} {error} help={T('help')} />
    <p aria-live="polite">{#if address.trim() && !answer}<Dot state="waiting" /> {T('checking')}{:else if answer?.ok}<Dot /> {answer.accounts ? T('ready', { version: answer.version ?? '' }) : T('noAccounts')}{/if}</p>
    <div class="i-act">
      <Button kind="primary" type="submit" disabled={!answer?.ok}>{T('button')}</Button>
      {#if app.relay !== DEFAULT_RELAY}<Button onclick={back}>{T('default')}</Button>{/if}
      <Button kind="bare" onclick={onclose}>{T('cancel')}</Button>
    </div>
  </form>
</Surface>
