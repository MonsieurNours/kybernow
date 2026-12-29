<!--
  « Comptes » : les comptes KyberNow de ce PC, en ajouter un (le relais public, ou un autre vérifié pendant la frappe),
  demander l'accès à un relais à appareils approuvés (docs/relais-prive-et-sso.md), la synchronisation des réglages.
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { Button, Toggle } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { invoke, values, type AccountView, type AppInfo, type DeviceCode } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { RelayCheck } from '../lib/relayprobe.svelte'
  import Fold from './Fold.svelte'
  import { page } from './page.svelte'

  let { accounts, info, signingIn, signInError, lastRelay, onsignin, oncancelsignin, onsync }: {
    accounts: AccountView[]
    info: AppInfo | null
    signingIn: boolean
    signInError: string | null
    lastRelay: { relay: string; label: string } | null
    onsignin: (relay: string | null) => Promise<string | null>
    oncancelsignin: () => void
    onsync: (on: boolean) => void
  } = $props()
  const T = page.text
  let error = $state('')
  let leaving = $state<string | null>(null)
  let busy = $state<string | null>(null)
  let other = $state(false)

  const manage = (key: string) => invoke('account_manage', { key }).then(() => (error = ''), (e) => (error = String(e)))
  async function signOut(key: string) {
    leaving = null
    busy = key
    await invoke('account_sign_out', { key }).catch((e) => (error = String(e)))
    busy = null
  }
  async function signIn(relay: string | null) {
    error = (await onsignin(relay)) ?? ''
    if (!error) other = false
  }

  // ── Un autre relais ───────────────────────────────────────────────────────
  const relay = new RelayCheck()
  let checking = $state('')
  $effect(() => relay.watch(other && !signingIn))

  function go(e: SubmitEvent) {
    e.preventDefault()
    if (relay.state.ok?.accounts) void signIn(relay.state.ok.relay)
    else if (!relay.state.ok && !relay.state.checking) relay.state = { checking: false, ok: null, no: relay.state.no || T('app.relaisF') }
  }

  // Un relais à appareils approuvés : le code de cet appareil, et le bouton pour demander.
  let code = $state.raw<DeviceCode | null>(null)
  let askLabel = $state('')
  onMount(() => {
    void invoke<DeviceCode | null>('account_device_code').then((d) => (code = d), () => {})
    void invoke<string>('account_access_label').then((l) => (askLabel = l), () => {})
    void invoke<string>('account_probe_checking').then((l) => (checking = l), () => {})
  })
  onDestroy(() => relay.drop())
  const probe = $derived(relay.state)
  const access = $derived(relay.access)
  const said = $derived(probe.checking ? checking : probe.ok ? probe.ok.status : probe.no || T('app.relaisT', { relais: values.default_relay }))
</script>

{#if accounts.length}
  <ul class="rg-cpts">
    {#each accounts as a, i (a.key)}
      <li>
        <BlockThumb tint={i % 2 ? 'glacier' : 'spectre'} />
        <span><b>{a.name}</b>{#if a.email && a.email !== a.name}<small>{a.email}</small>{/if}<small class="mono">{a.relay}</small></span>
        {#if leaving === a.key}<em>{T('app.sortirQ')}</em><Button size="small" onclick={() => signOut(a.key)}>{T('app.sortir')}</Button><Button size="small" kind="bare" onclick={() => (leaving = null)}>{T('app.annuler')}</Button>
        {:else}<Button size="small" onclick={() => manage(a.key)}>{T('app.gerer')}</Button><Button size="small" kind="bare" disabled={busy === a.key} onclick={() => (leaving = a.key)}>{T('app.sortir')}</Button>{/if}
      </li>
    {/each}
  </ul>
{:else}
  <p class="d2 rg-pied">{t('account.none')}</p>
{/if}
<div class="rg-bts">
  {#if signingIn}<Button disabled>{t('account.signing_in')}</Button><Button kind="bare" onclick={oncancelsignin}>{T('app.annuler')}</Button>
  {:else}
    <Button icon="plus" onclick={() => signIn(accounts.length ? null : (lastRelay?.relay ?? null))}>{lastRelay && !accounts.length ? t('account.sign_in_to', { relay: lastRelay.label }) : T('app.ajouter')}</Button>
    <Button kind="bare" aria-expanded={other} onclick={() => ((other = !other), (error = ''))}>{T('app.relais')}…</Button>
  {/if}
</div>
{#if error || signInError}<p class="p-err" role="alert">{error || signInError}</p>{/if}
<Fold open={other && !signingIn}>
  <form class="rg-relais" onsubmit={go}>
    <!-- svelte-ignore a11y_autofocus -->
    <label class="champ" class:faux={!!probe.no}><span>{T('app.relais')}</span><input class="mono" bind:value={relay.typed} placeholder={T('app.relaisE')} autocomplete="off" spellcheck="false" autofocus /></label>
    <Button kind="primary" type="submit">{T('app.continuer')}</Button>
    {#if probe.ok && !probe.ok.accounts && probe.ok.approval && (!access || (access.status === 'pending' && !relay.asking))}<Button disabled={relay.asking || !askLabel} onclick={() => relay.request(probe.ok!.relay)}>{askLabel}</Button>{/if}
    <p class={probe.no ? 'p-err' : 'd2'} role="status">{said}</p>
    {#if probe.ok?.help}<p class="d2">{probe.ok.help}</p>{/if}
    {#if access}<p class={access.status === 'denied' ? 'p-err' : 'd2'} role="status">{access.text}</p>{/if}
    {#if relay.accessError}<p class="p-err" role="status">{relay.accessError}</p>{/if}
  </form>
</Fold>
<ul class="rg-ls">
  {#if accounts.length && info}
    <li class="rg-l"><div class="rg-txt"><h4>{info.sync_settings_title}</h4><p>{info.sync_settings_help}</p></div><div class="rg-ctl"><span class="o-etat">{T(info.sync_settings ? 'yes' : 'no')}</span><Toggle label={info.sync_settings_title} on={info.sync_settings} onchange={onsync} /></div></li>
  {/if}
  {#if code}<li class="rg-l large"><div class="rg-txt"><h4 class="rg-choisir">{code.text}</h4><p>{code.help}</p></div></li>{/if}
</ul>
