<!-- Comment les appareils joignent l'ordinateur : le chemin, le relais, et quels ordinateurs il peut réveiller. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Dot, Expand, Icon, Toggle } from '$cristal'
  import { api, type RelayStatus, type WakingComputer } from '../lib/api'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { app, errorText, notify } from '../lib/store.svelte'
  import { change, computer, readComputer } from './computer.svelte'
  import { data, put, watch } from './data.svelte'
  import { momentText, short } from './look'
  import { href } from './nav.svelte'
  import Path from './Path.svelte'
  import Pick from './Pick.svelte'
  import Row from './Row.svelte'
  import { a } from './text'

  // L'état du relais change vite après un enregistrement.
  watch(['relay'], 3000)
  watch(['devices'], 15_000)
  onMount(() => poll(readComputer, 10_000))

  const status = $derived(app.status)
  const name = $derived(status?.hostname ?? t('app.host.thisComputer'))
  const relay = $derived(data.relay)
  const away = $derived(!!relay?.server && relay.remote_access)
  const joined = $derived(away && relay?.state === 'joined')
  const phone = $derived((data.devices ?? []).find((d) => d.kind === 'phone') ?? data.devices?.[0])
  const card = $derived(status?.wake?.find((c) => c.ipv4) ?? status?.wake?.[0])
  const waking = $derived(computer.now?.waking ?? null)

  // Le relais.
  let server = $state<string | null>(null)
  let saving = $state(false)
  const shown = $derived(server ?? relay?.server ?? '')
  const edited = $derived(server !== null && server.trim() !== (relay?.server ?? ''))
  async function save(changes: { server?: string; remote_access?: boolean; direct?: boolean }) {
    saving = true
    try {
      put('relay', await api.setRelay(changes))
      if (changes.server !== undefined) server = null
      notify('ok', t('devices.away.saved'))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      saving = false
    }
  }
  function relayText(r: RelayStatus): string {
    if (r.state === 'joined') return a('network.relay.ok')
    if (r.state === 'connecting') return t('cristal.network.joining')
    if (r.state === 'unreachable') return a('network.relay.down')
    return a('network.relay.help')
  }

  // Le réveil : envoyé n'est pas réveillé. On relit jusqu'au retour de l'ordinateur, trois minutes au plus.
  const WAIT = 185_000
  let asked = $state<{ id: string; at: number } | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  onMount(() => () => clearTimeout(timer))
  async function wake(id: string) {
    clearTimeout(timer)
    asked = { id, at: Date.now() }
    try {
      await api.wakeComputer(id)
      follow(Date.now())
    } catch (e) {
      asked = null
      notify('error', errorText(e))
    }
  }
  async function follow(since: number) {
    await readComputer()
    const l = computer.now?.waking?.last
    if ((l && l.id === asked?.id && l.at * 1000 > since - 10_000 && l.back_after != null) || Date.now() - since > WAIT) asked = null
    else timer = setTimeout(() => follow(since), 3000)
  }
  const last = $derived(waking?.last ?? null)
  const lastText = $derived.by(() => {
    void i18n.lang
    if (!last) return ''
    const sent = Date.now() / 1000 - last.at < 120 && last.by === 'Admin' ? a('features.reveil.now') : ''
    if (last.back_after == null) {
      const waits = asked?.id === last.id || Date.now() - last.at * 1000 < WAIT
      return `${sent || t('cristal.network.asked', { when: momentText(last.at), by: last.by })} ${waits ? t('system.waking.waiting') : `${a('features.reveil.rien')}.`}`
    }
    if (sent) return `${sent} ${a('features.reveil.ligne', { n: last.name })}.`
    return a('features.reveil.hier', { quand: momentText(last.at), appareil: last.by, n: last.name, duree: short(last.back_after) })
  })
  const CODES = ['off', 'not_allowed', 'other_network', 'other_chosen', 'too_old', 'card']
  const wakesThis = (c: WakingComputer) => t(c.wakes_this ? 'system.waking.canWakeThis' : `system.waking.code.${c.code && CODES.includes(c.code) ? c.code : 'not_seen'}`, { name: c.name })

  const WAKE_KINDS: Record<string, string> = { ethernet: 'Ethernet', wifi: 'Wi-Fi' }
  const wakeCard = $derived.by(() => {
    const cards = status?.wake
    if (!cards) return null
    const c = cards[0]
    if (!c) return { dot: 'alert' as const, state: t('system.wake.none'), notes: [t('system.wake.noneHelp')] }
    const kind = WAKE_KINDS[c.kind] ?? c.kind
    const which = c.name ? t('system.wake.card', { kind, name: c.name }) : t('system.wake.cardKind', { kind })
    const k = c.armed === true ? 'allowed' : c.armed === false ? 'notAllowed' : 'unknown'
    return { dot: c.armed ? ('on' as const) : ('alert' as const), state: t(`system.wake.${k}`), notes: [t(`system.wake.${k}Help`) + (c.kind === 'wifi' ? ` ${t('system.wake.wifiHelp')}` : ''), which] }
  })
</script>

{#snippet line(c: WakingComputer)}
  <li>
    <div>
      <b>{c.name}</b>
      {#if asked?.id === c.id}<small><Dot state="waiting" />{a('features.reveil.envoye', { n: name })}</small>
      {:else if c.online !== undefined}<small><Dot state={c.online ? 'on' : 'off'} />{a(c.online ? 'features.reveil.enligne' : 'features.reveil.horsligne')}</small>
      {:else if !c.from_here}<small>{t('system.waking.notYet', { name: c.name })}</small>
      {:else}<small>{t('cristal.network.ready')}</small>{/if}
    </div>
    {#if c.from_here && !c.online && asked?.id !== c.id && waking?.others && c.allowed}<Button size="small" disabled={asked !== null} onclick={() => wake(c.id)}>{a('features.reveil.reveiller')}<span class="kn-sr"> {c.name}</span></Button>{/if}
    <Toggle label={a('features.reveil.autorise', { n: c.name })} on={c.allowed && !!waking?.others} disabled={computer.busy || !waking?.others} onchange={(v) => change(() => api.setWakes(c.id, v))} />
  </li>
{/snippet}

<div class="a-int p-network">
  <header class="a-tit"><div><h1>{a('network.title')}</h1><p class="kn-second">{a('network.text')}</p></div></header>
  <Path size="grand" computer={name} relay={(away && shown) || a('network.relay.label')} device={phone?.name ?? t('cristal.network.device')} {away} {joined} direct={relay?.direct === undefined ? undefined : away && relay.direct} />

  <div class="a-reseau">
    <ul class="a-rang serre">
      <li>
        <Icon name="devices" />
        <div><b>{a('network.local.label')}</b><small class="kn-second"><Dot />{!card || card.kind === 'ethernet' ? a('network.local.value') : t('cristal.network.wifi')}</small></div>
      </li>
      {#if relay}
        <li id="relais">
          <Icon name="route" />
          <div><b>{a('network.away.label')}</b><small class="kn-second">{relay.locked_until && relay.locked_until * 1000 > Date.now() ? t('devices.away.locked') : a('network.away.help')}</small></div>
          <Toggle label={a('network.away.label')} on={relay.remote_access} disabled={saving || !relay.server} onchange={(v) => save({ remote_access: v })} />
        </li>
        <li>
          <Icon name="teams" />
          <div>
            <b>{a('network.relay.label')}</b>
            <small class="kn-second" role="status">{#if relay.server && relay.state !== 'off'}<Dot state={relay.state === 'joined' ? 'on' : relay.state === 'connecting' ? 'waiting' : 'alert'} />{/if}{relay.server && relay.state === 'off' ? t('cristal.network.relayIdle') : relayText(relay)}</small>
            {#if relay.state === 'unreachable' && relay.reason}<small class="kn-second">{relay.reason}</small>{/if}
          </div>
          <form class="a-relais" onsubmit={(e) => (e.preventDefault(), edited && save({ server: shown.trim() }))}>
            <label class="field"><span class="kn-sr">{a('network.relay.label')}</span><input class="kn-code-text" value={shown} placeholder={t('devices.away.relayExample')} oninput={(e) => (server = e.currentTarget.value)} spellcheck="false" autocomplete="off" autocapitalize="none" /></label>
            {#if edited}<Button type="submit" size="small" disabled={saving}>{a('common.save')}</Button>{/if}
          </form>
        </li>
        {#if relay.direct !== undefined}
          <li>
            <Icon name="fleche" />
            <div><b>{a('features.direct.titre')}</b><small class="kn-second">{a(!away ? 'features.direct.avant' : relay.direct ? 'features.direct.aide' : 'features.direct.coupe')}</small></div>
            <Toggle label={a('features.direct.titre')} on={away && relay.direct} disabled={saving || !relay.remote_access} onchange={(v) => save({ direct: v })} />
          </li>
          {#if away && relay.direct}<li class="sous"><div><b>{a('features.direct.invites')}</b><small class="kn-second">{a('features.direct.invitesA')}</small></div></li>{/if}
        {/if}
      {/if}
      <li>
        <Icon name="network" />
        <div><b>{a('network.ports.label')}</b><small class="kn-second">{a('network.ports.help')}</small></div>
        <Button size="small" href={href('depannage/avance')}>{t('cristal.network.change')}</Button>
      </li>
    </ul>

    {#if waking}
      <section class="kn-slab a-cote a-rev">
        <h2>{a('features.reveil.titre')}</h2>
        <div class="a-conf">
          <div><b>{a('features.reveil.droit')}</b><small class="kn-second">{a(waking.others ? 'features.reveil.aide' : 'features.reveil.coupe')}</small></div>
          <Toggle label={a('features.reveil.droit')} on={waking.others} disabled={computer.busy} onchange={(v) => change(() => api.setWakesOthers(v))} />
        </div>
        <Expand open={waking.others}>
          <div class="a-lq">
            {#if waking.computers.length}
              <h3>{a('features.reveil.qui')}</h3>
              <ul>{#each waking.computers as c (c.id)}{@render line(c)}{/each}</ul>
            {:else}<p class="kn-second">{t('system.waking.none')}</p>{/if}
            {#if last}<p class="a-der"><b>{a('features.reveil.derniere')}</b><span role="status">{lastText}</span></p>{/if}
          </div>
        </Expand>
      </section>
    {/if}
  </div>

  <div class="a-suite">
    {#if waking || wakeCard}
      <section>
        <h2>{t('cristal.network.thisOne')}</h2>
        <ul class="w-liste reg">
          {#if waking?.computers.length}
            <Row title={t('system.waking.by')} text={t('system.waking.byHelp')} notes={waking.computers.map(wakesThis)}>
              <Pick label={t('system.waking.by')} options={[{ value: '', label: t('system.waking.auto') }, ...waking.computers.map((c) => ({ value: c.id, label: c.name }))]} value={waking.by ?? ''} disabled={computer.busy} onpick={(v) => change(() => api.setWokenBy(v || null))} />
            </Row>
          {/if}
          {#if wakeCard}<Row title={t('system.wake.title')} notes={wakeCard.notes}><span class="o-etat"><Dot state={wakeCard.dot} />{wakeCard.state}</span></Row>{/if}
        </ul>
      </section>
    {/if}
    {#if waking && (waking.computers.length || waking.forgotten.length)}
      <section>
        <h2>{t('cristal.network.known')}</h2>
        <ul class="w-liste">
          {#each waking.computers as c (c.id)}
            <li><Icon name="ecran" /><div><b>{c.name}</b></div><Button size="small" kind="bare" disabled={computer.busy} onclick={() => change(() => api.forgetWakeComputer(c.id))}>{t('system.waking.forget')}<span class="kn-sr"> {c.name}</span></Button></li>
          {/each}
          {#each waking.forgotten as c (c.id)}
            <li><Icon name="ecran" /><div><b>{c.name}</b><small>{t('system.waking.forgotten', { name: c.name })}</small></div><Button size="small" disabled={computer.busy} onclick={() => change(() => api.setWakes(c.id, true))}>{t('system.waking.restore')}</Button></li>
          {/each}
        </ul>
      </section>
    {/if}
    <section>
      <h2>{t('cristal.network.addresses')}</h2>
      <dl class="w-fiche">
        <div><dt>{t('system.server.address')}</dt><dd class="kn-code-text">{status?.lan_ip ?? '…'}</dd></div>
        <div><dt>{t('system.server.ports')}</dt><dd class="kn-code-text">{t('system.server.portsValue', { stream: status?.controller.port ?? '…', console: location.port || '443' })}</dd></div>
      </dl>
    </section>
  </div>
</div>
