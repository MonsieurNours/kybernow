<!-- Ce qui protège l'ordinateur : le mot de passe, l'accès à distance, les comptes, les adresses bloquées, les sessions oubliées. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Dot, Expand, Icon, Toggle } from '$cristal'
  import { api } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { errorText, field, loadKyber, notify, setValues, value } from '../lib/store.svelte'
  import { change, computer, readComputer } from './computer.svelte'
  import { data, put, watch } from './data.svelte'
  import { href } from './nav.svelte'
  import { remoteAdminNotes } from './remote'
  import Row from './Row.svelte'
  import Scheme from './Scheme.svelte'
  import { a } from './text'

  watch(['relay', 'account'], 5000)
  loadKyber()
  onMount(() => poll(readComputer, 30_000))

  const relay = $derived(data.relay)
  const account = $derived(data.account)
  let busy = $state(false)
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
  const setRemote = (on: boolean) => run(async () => put('relay', await api.setRelay({ remote_admin: on })))
  const setAccept = (on: boolean) => run(async () => put('account', await api.setAccount({ accept: on })))

  const locked = $derived(!!relay?.locked_until && relay.locked_until * 1000 > Date.now())
  /** L'interrupteur ne s'allume que sur place, avec un compte et l'accès hors de chez soi. */
  const canRemote = $derived(!!relay && (relay.remote_admin || (!!relay.remote_admin_ready && relay.remote_access && !relay.via_relay)))

  // Sessions inactives : seulement avec une Station qui sait les finir.
  const DURATIONS = [0, 15, 30, 60]
  const idle = $derived(computer.now?.idle)
  let was = $state(30)
  $effect(() => {
    if (idle?.minutes) was = idle.minutes
  })
  const n = $derived(idle?.minutes || was)
  const auth = ['auth.basic_enabled', 'auth.jwt_enabled']
</script>

<div class="a-int">
  <header class="a-tit"><div><h1>{a('security.title')}</h1><p class="kn-second">{a('security.text')}</p></div></header>
  <div class="a-cols haut">
    <ul class="a-rang haut etroit">
      <li>
        <div class="o-sch"><Scheme name="password" /></div>
        <div><b>{a('security.password.label')}</b><small class="kn-second">{a('security.password.help')}</small></div>
        <Button size="small" href={href('securite/mot-de-passe')}>{a('security.password.action')}</Button>
      </li>
      {#if relay}
        <li>
          <div class="o-sch"><Scheme name="remote" on={!!relay.remote_admin} /></div>
          <div><b>{a('security.remote.label')}</b><small class="kn-second">{a('security.remote.help')}</small></div>
          <Toggle label={a('security.remote.label')} on={!!relay.remote_admin} disabled={busy || !canRemote} onchange={setRemote} />
        </li>
      {/if}
      {#if account}
        <li>
          <div class="o-sch"><Scheme name="accounts" on={account.accept} /></div>
          <div><b>{a('security.accounts.label')}</b><small class="kn-second">{a('security.accounts.help')}</small></div>
          <Toggle label={a('security.accounts.label')} on={account.accept} disabled={busy || !account.attached} onchange={setAccept} />
        </li>
      {/if}
      <li>
        <div class="o-sch"><Scheme name="blocked" on={locked} /></div>
        <div><b>{a('security.blocked.label')}</b><small class="kn-second">{t('cristal.security.blocked')}</small></div>
        <span class="o-etat"><Dot state={locked ? 'alert' : 'off'} />{locked ? t('cristal.home.locked') : a('security.blocked.none')}</span>
      </li>
    </ul>

    {#if idle}
      <section class="kn-slab a-cote a-ina">
        <h2>{a('features.inactif.titre')}</h2>
        <p class="kn-second">{a('features.inactif.aide')}</p>
        <Choice label={a('features.inactif.titre')} options={DURATIONS.map((d, i) => ({ value: d, label: a(`features.inactif.choix.${i}`) }))} value={idle.minutes} disabled={computer.busy} onpick={(d) => change(() => api.setIdle(d))} />
        {#if !idle.minutes}<p class="a-jam">{a('features.inactif.jamais')}</p>{/if}
        <Expand open={idle.minutes > 0}>
          <div class="a-det">
            <div class="a-tps" role="img" aria-label={a('features.inactif.ligne', { a: n - 2, b: n })}>
              <i></i><span><b>{a('features.inactif.geste')}</b></span><span class="av"><b>{a('features.inactif.avis')}</b>{a('features.inactif.min', { n: n - 2 })}</span><span class="fi"><b>{a('features.inactif.fin')}</b>{a('features.inactif.min', { n })}</span>
            </div>
            <p class="kn-second">{a('features.inactif.compte')}</p>
            <ul>{#each ['guests', 'lend', 'recordings'] as const as p, i (p)}<li><Icon name={p} />{a(`features.inactif.cas.${i}`)}</li>{/each}</ul>
          </div>
        </Expand>
      </section>
    {/if}
  </div>

  <div class="a-suite">
    {#if relay}
      <section>
        <h2>{a('remoteKeys.remoteAdmin')}</h2>
        <ul class="w-liste reg">
          <Row title={a('remoteKeys.yourKeys')} text={a('remoteKeys.theRelayCarriesTheConnection')} notes={remoteAdminNotes(relay)}><Button size="small" href={href('securite/cles')}>{a('common.edit')}</Button></Row>
        </ul>
      </section>
    {/if}
    {#if auth.some((id) => field(id))}
      <section>
        <h2>{t('cristal.security.ways')}</h2>
        <ul class="w-liste reg">
          {#each auth as id (id)}
            {@const f = field(id)}
            {#if f}<Row title={f.label} text={f.help} notes={[f.caution]}><Toggle label={f.label} on={!!value(id)} onchange={(v) => setValues({ [id]: v })} /></Row>{/if}
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>
