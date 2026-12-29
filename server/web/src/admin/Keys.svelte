<!--
  Admin à distance et ses clés (docs/relais.md, « Clé d'Admin à distance ») : le relais fait passer la connexion, la
  clé prouve qui l'ouvre. Une clé s'ajoute seulement sur place : le mot de passe d'Admin, puis un QR code qui sert une
  fois. Elle attend ensuite « Confirmer », avec le code que l'autre appareil affiche (docs/ouvrir-dans-le-navigateur.md).
-->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button, Dot, Icon, Toggle } from '$cristal'
  import { api, ApiError, type RelayStatus } from '../lib/api'
  import { ago, dayOf, hhmm } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, watch } from './data.svelte'
  import FormField from './FormField.svelte'
  import { places } from './places'
  import Qr from './Qr.svelte'
  import { remoteAdminNotes } from './remote'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['relay'], 3000)
  type Key = NonNullable<RelayStatus['remote_keys']>[number]
  type Held = NonNullable<RelayStatus['screen']>['keys'][number]

  const relay = $derived(data.relay)
  const keys = $derived(relay?.remote_keys ?? [])
  /** Ajoutées, pas encore confirmées. La liste est relue toutes les 3 s : chacune garde sa place sous le doigt. */
  const queue = places<Held>((k) => k.added)
  const waiting = $derived(queue.of((relay?.screen?.keys ?? []).filter((k) => k.usage === 'admin' && !k.confirmed)))
  // L'avis de suspension, au-dessus, déplace tout quand il paraît ou s'en va.
  const above = $derived(relay?.screen?.suspended ? 1 + (relay.screen.certificates?.length ?? 0) : 0)
  let was = 0
  $effect.pre(() => {
    if (above !== was) queue.shift()
    was = above
  })
  const canAdd = $derived(!!relay && !relay.via_relay && relay.remote_tls?.state === 'ready')
  const canTurn = $derived(!!relay && (relay.remote_admin || (!!relay.remote_admin_ready && relay.remote_access && !relay.via_relay)))
  let busy = $state(false)
  let adding = $state<{ url: string; expires: number; known: string[] } | null>(null)
  let added = $state<string | null>(null)
  let asking = $state<string | null>(null)
  /** Le mot de passe d'Admin, demandé avant d'ajouter ou de reprendre ; jamais gardé. */
  let step = $state<'add' | 'resume' | null>(null)
  let password = $state('')
  let wrong = $state<string | null>(null)
  let field = $state<HTMLInputElement | null>(null)
  /** Les certificats montrés au moment de reprendre : la réponse ne vaut que pour eux. */
  let shown = $state<string[]>([])
  const numbers = $derived(step === 'resume' ? shown : (relay?.screen?.certificates ?? []))
  let now = $state(Date.now() / 1000)
  onMount(() => {
    const timer = setInterval(() => (now = Date.now() / 1000), 1000)
    return () => clearInterval(timer)
  })
  const left = $derived(adding ? Math.max(0, Math.round(adding.expires - now)) : 0)

  // La clé arrive par l'autre appareil : la liste la montre, le QR code n'a plus à rester.
  $effect(() => {
    if (!adding) return
    if ([...keys, ...waiting].some((k) => !adding!.known.includes(k.id)) || left <= 0) adding = null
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
  function ask(what: 'add' | 'resume') {
    ;[step, password, wrong, added, adding] = [what, '', null, null, null]
    shown = [...(relay?.screen?.certificates ?? [])]
    tick().then(() => field?.focus())
  }
  const leave = () => ([step, password, wrong] = [null, '', null])
  async function submit(e: SubmitEvent) {
    e.preventDefault()
    busy = true
    wrong = null
    try {
      if (step === 'resume') put('relay', await api.resumeScreen(password, shown))
      else {
        const r = await api.addRemoteKey(password)
        now = Date.now() / 1000
        adding = { ...r, known: [...keys, ...waiting].map((k) => k.id) }
      }
      leave()
    } catch (e) {
      password = ''
      // Mot de passe refusé : sous le champ. Le reste en avis, et la question se referme.
      if (e instanceof ApiError && (e.code === 'wrong_password' || e.code === 'too_many')) wrong = e.message
      else {
        notify('error', errorText(e))
        leave()
      }
    } finally {
      busy = false
      if (wrong) tick().then(() => field?.focus())
    }
  }
  /** Répondre pour une clé qui attend : jamais pour celle qui vient de prendre sa place. */
  const answer = (call: () => void) => queue.steady() && call()
  const confirm = (k: Held) =>
    run(async () => {
      put('relay', await api.confirmRemoteKey(k.id))
      added = k.name
    })
  const remove = (k: { id: string }) =>
    run(async () => {
      put('relay', await api.removeRemoteKey(k.id))
      asking = null
      added = null
    })
  const look = (name: string) => (/iphone|android|pixel|galaxy/i.test(name) ? 'phone' : 'laptop')
  /** « Ajoutée le 3 décembre · utilisée hier ». */
  const line = (k: Key) => [t('cristal.keys.added', { date: dayOf(k.added) }), k.used ? t('cristal.keys.used', { when: ago(k.used) }) : t('cristal.keys.never'), k.detached ? t('cristal.keys.detached') : !k.current && t('devices.away.keys.otherRelay')].filter(Boolean).join(' · ')
</script>

<div class="w-corps">
  <Title title={a('remoteKeys.remoteAdmin')} text={a('remoteKeys.toOpenTheseSettingsWhen')} />
  {#if relay}
    <section class="w-col">
      {#if relay.screen?.suspended}
        <div class="w-alerte" role="status">
          <Icon name="alerte" />
          <div>
            <b>{t('cristal.keys.suspended')}</b>
            <p>{t(relay.screen.suspended === 'lost' ? 'cristal.keys.suspendedLost' : 'cristal.keys.suspendedForeign')}</p>
            {#each numbers as n (n)}<p class="w-num">{n}</p>{/each}
            {#if step !== 'resume'}<div class="act"><Button size="small" disabled={busy || relay.via_relay} onclick={() => ask('resume')}>{t('cristal.keys.resume')}</Button></div>{/if}
            {#if relay.via_relay}<p class="w-aide">{t('cristal.keys.onSite')}</p>{/if}
          </div>
        </div>
      {/if}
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
      {#if waiting.length}
        <h2>{t('cristal.keys.confirmTitle')}</h2>
        <p class="w-aide">{t('cristal.keys.confirmHelp')}</p>
        <ul class="w-liste">
          {#each waiting as k (k.id)}
            <li class="w-att">
              <Icon name={look(k.name)} />
              <div><b>{[k.name, k.code && t('cristal.keys.code', { code: k.code })].filter(Boolean).join(' · ')}</b><small>{t('cristal.keys.waiting', { person: k.person || t('cristal.keys.anyone'), time: hhmm(k.added) })}</small></div>
              <div class="act">
                <Button size="small" disabled={busy || relay.via_relay} onclick={() => answer(() => confirm(k))}>{t('cristal.keys.confirm')}<span class="kn-sr"> {k.name}</span></Button>
                <Button size="small" kind="bare" disabled={busy} onclick={() => answer(() => remove(k))}>{a('common.remove')}<span class="kn-sr"> {k.name}</span></Button>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
      <h2>{a('remoteKeys.yourKeys')}</h2>
      <p class="w-aide">{a('remoteKeys.theRelayCarriesTheConnection')}</p>
      {#if added}<p class="w-info" role="status"><Dot />{a('remoteKeys.theKeyOnHasBeen', { appareil: added })}</p>{/if}
      {#if keys.length}
        <ul class="w-liste">
          {#each keys as k (k.id)}
            <li><Icon name={look(k.name)} /><div><b>{k.name}</b><small>{line(k)}</small></div><Button size="small" kind="bare" disabled={busy} onclick={() => (asking = k.id)}>{a('common.remove')}<span class="kn-sr"> {k.name}</span></Button></li>
            {#if asking === k.id}<li class="w-dl"><Confirm open {busy} text={a('remoteKeys.removeThisKeyWillNo', { appareil: k.name })} yes={a('common.remove')} onyes={() => remove(k)} oncancel={() => (asking = null)} /></li>{/if}
          {/each}
        </ul>
      {:else}<p class="w-note">{a('remoteKeys.noKeyYetWithoutOne')}</p>{/if}
      {#if !adding && !step}<Button kind="primary" icon="plus" disabled={busy || !canAdd} onclick={() => ask('add')}>{a('remoteKeys.addAKey')}</Button>{/if}
      {#if !canAdd && !adding}<p class="w-aide">{a('remoteKeys.aKeyCanOnlyBe')}</p>{/if}
      {#if relay.remote_admin && !adding}{#each remoteAdminNotes(relay, true) as n (n)}<p class="w-aide">{n}</p>{/each}{/if}
    </section>
    {#if step}
      <section class="w-cote kn-slab" aria-labelledby="t-mdp">
        <h2 id="t-mdp">{step === 'add' ? a('remoteKeys.addAKey') : t('cristal.keys.resume')}</h2>
        {#if step === 'add'}<p>{t('cristal.keys.password')}</p>{/if}
        <form onsubmit={submit}>
          <FormField bind:el={field} type="password" autocomplete="current-password" required label={a('signIn.adminPassword')} bind:value={password} error={wrong} />
          <div class="act"><Button type="submit" kind="primary" disabled={busy || !password}>{step === 'add' ? a('common.continue') : t('cristal.keys.resume')}</Button><Button kind="bare" onclick={leave}>{a('common.cancel')}</Button></div>
        </form>
      </section>
    {:else if adding}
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
