<!--
  Admin à distance et ses clés (docs/relais.md, « Clé d'Admin à distance ») : le relais fait passer la connexion, la
  clé prouve qui l'ouvre. Une clé s'ajoute seulement sur place, par un QR code qui sert une fois.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Dot, Icon, Toggle } from '$cristal'
  import { api, type RelayStatus } from '../lib/api'
  import { ago, dayOf } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, watch } from './data.svelte'
  import Qr from './Qr.svelte'
  import { remoteAdminNotes } from './remote'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['relay'], 3000)
  type Key = NonNullable<RelayStatus['remote_keys']>[number]

  const relay = $derived(data.relay)
  const keys = $derived(relay?.remote_keys ?? [])
  const canAdd = $derived(!!relay && !relay.via_relay && relay.remote_tls?.state === 'ready')
  const canTurn = $derived(!!relay && (relay.remote_admin || (!!relay.remote_admin_ready && relay.remote_access && !relay.via_relay)))
  let busy = $state(false)
  let adding = $state<{ url: string; expires: number; known: string[] } | null>(null)
  let added = $state<string | null>(null)
  let asking = $state<string | null>(null)
  let now = $state(Date.now() / 1000)
  onMount(() => {
    const timer = setInterval(() => (now = Date.now() / 1000), 1000)
    return () => clearInterval(timer)
  })
  const left = $derived(adding ? Math.max(0, Math.round(adding.expires - now)) : 0)

  // La clé arrive par l'autre appareil : la liste la montre, le QR code n'a plus à rester.
  $effect(() => {
    if (!adding) return
    const fresh = keys.find((k) => !adding!.known.includes(k.id))
    if (fresh) added = fresh.name
    if (fresh || left <= 0) adding = null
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
  const add = () =>
    run(async () => {
      const r = await api.addRemoteKey()
      now = Date.now() / 1000
      added = null
      adding = { ...r, known: keys.map((k) => k.id) }
    })
  const remove = (k: Key) =>
    run(async () => {
      put('relay', await api.removeRemoteKey(k.id))
      asking = null
      added = null
    })
  /** « Ajoutée le 3 décembre · utilisée hier ». */
  const line = (k: Key) => [t('cristal.keys.added', { date: dayOf(k.added) }), k.used ? t('cristal.keys.used', { when: ago(k.used) }) : t('cristal.keys.never'), !k.current && t('devices.away.keys.otherRelay')].filter(Boolean).join(' · ')
</script>

<div class="w-corps">
  <Title title={a('remoteKeys.remoteAdmin')} text={a('remoteKeys.toOpenTheseSettingsWhen')} />
  {#if relay}
    <section class="w-col">
      <ul class="w-liste">
        <li>
          <Icon name="route" />
          <div>
            <b>{a('remoteKeys.openAdminAwayFromHome')}</b><small>{a('remoteKeys.withYourKybernowAccountAnd')}</small>
            {#if !relay.remote_admin}{#each remoteAdminNotes(relay) as n (n)}<small>{n}</small>{/each}{/if}
          </div>
          <Toggle label={a('remoteKeys.openAdminAwayFromHome')} on={!!relay.remote_admin} disabled={busy || !canTurn} onchange={(v) => run(async () => put('relay', await api.setRelay({ remote_admin: v })))} />
        </li>
      </ul>
      <h2>{a('remoteKeys.yourKeys')}</h2>
      <p class="w-aide">{a('remoteKeys.theRelayCarriesTheConnection')}</p>
      {#if added}<p class="w-info" role="status"><Dot />{a('remoteKeys.theKeyOnHasBeen', { appareil: added })}</p>{/if}
      {#if keys.length}
        <ul class="w-liste">
          {#each keys as k (k.id)}
            <li><Icon name={/iphone|android|pixel|galaxy/i.test(k.name) ? 'phone' : 'laptop'} /><div><b>{k.name}</b><small>{line(k)}</small></div><Button size="small" kind="bare" disabled={busy} onclick={() => (asking = k.id)}>{a('common.remove')}<span class="kn-sr"> {k.name}</span></Button></li>
            {#if asking === k.id}<li class="w-dl"><Confirm open {busy} text={a('remoteKeys.removeThisKeyWillNo', { appareil: k.name })} yes={a('common.remove')} onyes={() => remove(k)} oncancel={() => (asking = null)} /></li>{/if}
          {/each}
        </ul>
      {:else}<p class="w-note">{a('remoteKeys.noKeyYetWithoutOne')}</p>{/if}
      {#if !adding}<Button kind="primary" icon="plus" disabled={busy || !canAdd} onclick={add}>{a('remoteKeys.addAKey')}</Button>{/if}
      {#if !canAdd && !adding}<p class="w-aide">{a('remoteKeys.aKeyCanOnlyBe')}</p>{/if}
      {#if relay.remote_admin && !adding}{#each remoteAdminNotes(relay, true) as n (n)}<p class="w-aide">{n}</p>{/each}{/if}
    </section>
    {#if adding}
      <section class="w-cote kn-slab" aria-labelledby="t-cle">
        <h2 id="t-cle">{a('remoteKeys.addAKey')}</h2>
        <p>{a('remoteKeys.scanThisQrCodeWith')}</p>
        <Qr text={adding.url} label={a('remoteKeys.addAKey')} />
        <p class="w-aide">{a('remoteKeys.itWorksOnlyOnceFor', { t: `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}` })} {a('remoteKeys.aKeyCanOnlyBe')}</p>
        <div class="act"><Button href={adding.url} target="_blank" rel="noopener">{a('remoteKeys.openOnThisDevice')}</Button><Button kind="bare" onclick={() => (adding = null)}>{a('common.cancel')}</Button></div>
      </section>
    {/if}
  {/if}
</div>
