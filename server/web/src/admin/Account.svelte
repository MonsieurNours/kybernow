<!--
  Compte KyberNow (docs/comptes.md) : à qui l'ordinateur est rattaché, par quel relais, et qui est entré avec un
  compte. Bloquer ici suffit, même si le relais dit oui. Pas rattaché : le relais ouvre sa page de confirmation.
-->
<script lang="ts">
  import { Button, Dot, Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { api, type AccountAccess } from '../lib/api'
  import { who } from '../lib/account'
  import { t } from '../lib/i18n/index.svelte'
  import { app, errorText, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, watch } from './data.svelte'
  import { accessLine, longDate } from './look'
  import { href } from './nav.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['account', 'access'], 5000)

  const account = $derived(data.account)
  const owner = $derived(account?.owner)
  const ownerName = $derived(owner ? owner.name || owner.email || owner.id : '')
  const computer = $derived(app.status?.hostname ?? t('app.host.thisComputer'))
  let attachUrl = $state<string | null>(null)
  let asking = $state(false)
  let busy = $state(false)
  let detachButton: HTMLButtonElement | null = $state(null)

  // Confirmé sur le relais : il l'a dit par la connexion de contrôle.
  let was: boolean | undefined
  $effect(() => {
    const now = account?.attached
    if (was === false && now) {
      attachUrl = null
      notify('ok', t('account.detached.done', { name: ownerName }))
    }
    was = now
  })

  async function run(call: () => Promise<void>) {
    busy = true
    try {
      await call()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }

  function attach() {
    // L'onglet s'ouvre pendant le clic, sinon le navigateur le bloque ; l'adresse suit.
    const tab = window.open('', '_blank')
    run(async () => {
      try {
        const { url } = await api.attachAccount()
        attachUrl = url
        if (tab) {
          tab.opener = null
          tab.location.href = url
        }
        put('account', await api.account())
      } catch (e) {
        tab?.close()
        throw e
      }
    })
  }
  const cancel = () => run(async () => put('account', await api.setAccount({ cancel_attach: true })))
  const detach = () =>
    run(async () => {
      put('account', await api.setAccount({ detach: true }))
      put('access', [])
      asking = false
      notify('ok', t('account.attached.detached'))
    })
  const block = (e: AccountAccess, blocked: boolean, whole = false) =>
    run(async () => {
      put('access', (await api.blockAccess(e.id, blocked, whole)).entries)
      notify('ok', t(!blocked ? 'account.access.unblocked' : whole ? 'account.access.blockedAll' : 'account.access.blocked', { name: whole ? e.name || who(e) : who(e) }))
    })
</script>

<div class="w-corps">
  <Title title={a('account.kybernowAccount')} text={a('account.toFindThisComputerOn')} />
  <div class="w-col">
    {#if account?.attached}
      <div class="w-etat">
        <BlockThumb />
        <div>
          <h2>{a('account.linkedToSAccount', { personne: ownerName })}</h2>
          <p>{a('account.throughSince', { relais: account.relay ?? '', date: account.pinned_at ? longDate(account.pinned_at) : '…' })}</p>
          {#if account.test}<p><Dot state="alert" /> {t('account.attached.test')}</p>{/if}
          <div class="act">
            {#if account.console}<Button icon="biais" href={account.console} target="_blank" rel="noopener noreferrer">{a('account.manageAccessOnTheRelay')}</Button>{/if}
            <Button kind="bare" bind:el={detachButton} onclick={() => (asking = true)}>{a('account.unlink')}</Button>
          </div>
          <Confirm open={asking} {busy} text={a('account.unlinkPeopleWhoCameIn', { ordinateur: computer })} yes={a('account.unlink')} onyes={detach} oncancel={() => (asking = false)} back={() => detachButton} />
        </div>
      </div>
      <h2>{a('account.cameInWithAnAccount')}</h2>
      <p class="w-aide">{a('account.blockingHereIsEnoughEven')}</p>
      {#if data.access?.length}
        <ul class="w-liste">
          {#each data.access as e (e.id)}
            <li class:off={e.blocked !== null}>
              <i class="w-ini" aria-hidden="true">{(e.name || e.device_name || '?')[0].toUpperCase()}</i>
              <div><b>{who(e) || e.account}</b><small>{accessLine(e)}</small></div>
              {#if e.blocked !== null}
                <Button size="small" disabled={busy} onclick={() => block(e, false, e.account_blocked)}>{a('account.unblock')}<span class="kn-sr"> {who(e)}</span></Button>
              {:else}
                {#if !e.owner && data.access.some((x) => x.account === e.account && x.id !== e.id)}<Button size="small" kind="bare" disabled={busy} onclick={() => block(e, true, true)}>{t('account.access.blockAccount')}</Button>{/if}
                <Button size="small" disabled={busy} onclick={() => block(e, true)}>{a('account.block')}<span class="kn-sr"> {who(e)}</span></Button>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}<p class="w-note">{t('account.access.none')}</p>{/if}
      {#if account.keys.length}
        <details class="w-det">
          <summary><b>{t('account.attached.key')}</b><Icon name="bas" /></summary>
          <div>{#each account.keys as k (k.kid)}<p class="kn-code-text w-adr">{k.fingerprint ?? k.kid}</p>{/each}</div>
        </details>
      {/if}
    {:else if account?.attaching}
      <div class="w-etat">
        <BlockThumb off />
        <div>
          <h2>{a('account.finishInTheOtherTab')}</h2>
          <p role="status"><Dot state="waiting" /> {a('account.signInToYourAccount')}</p>
          <div class="act">
            {#if attachUrl}<Button icon="biais" href={attachUrl} target="_blank" rel="noopener noreferrer">{a('account.openTheTabAgain')}</Button>{/if}
            <Button kind="bare" disabled={busy} onclick={cancel}>{a('common.cancel')}</Button>
          </div>
        </div>
      </div>
    {:else if account && !account.can_attach}
      <div class="w-etat">
        <BlockThumb off />
        <div>
          <h2>{a('account.chooseARelayFirst')}</h2>
          <p>{a('account.itIsTheRelayThat')}</p>
          <div class="act"><Button icon="network" href={href('reseau/relais')}>{a('account.viewTheNetwork')}</Button></div>
        </div>
      </div>
    {:else if account}
      <div class="w-etat">
        <BlockThumb off />
        <div>
          <h2>{a('account.thisComputerIsntLinkedTo')}</h2>
          <p>{a('account.devicesYouAddedWithA')}</p>
          <div class="act">
            <Button kind="primary" disabled={busy} onclick={attach}>{a('account.linkToYourAccount')}</Button>
            <Button kind="bare" disabled={busy} onclick={attach}>{a('account.createAnAccount')}</Button>
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>
