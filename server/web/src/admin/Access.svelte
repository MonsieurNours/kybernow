<!-- Les appareils et les personnes qui peuvent ouvrir l'ordinateur ; à droite, ce que l'appareil choisi a le droit de faire. -->
<script lang="ts">
  import { flushSync, tick } from 'svelte'
  import { Button, Icon, Toggle } from '$cristal'
  import { swap } from '../../../../brand/v3/produits/web/mouvement.js'
  import { api, canCloseLaunch, joinedGuests, type Device, type Invite, type InviteShown, type Launch, type NearConsent, type NearWho } from '../lib/api'
  import { ago, dateAt, mode, ms, when } from '../lib/format'
  import { list, t, tn } from '../lib/i18n/index.svelte'
  import { app, errorText, loadKyber, field, markRestartPending, notify, setValues, value } from '../lib/store.svelte'
  import AppPicker from './AppPicker.svelte'
  import Confirm from './Confirm.svelte'
  import { data, put, read, watch } from './data.svelte'
  import { deviceLine, kindIcon, people } from './look'
  import { href } from './nav.svelte'
  import Review from './Review.svelte'
  import { subjectOf, trusted, what } from './rights'
  import { a } from './text'

  watch(['devices', 'rights', 'account', 'access', 'friends', 'invites', 'near'])
  loadKyber()

  const live = $derived(app.status?.activity?.live ?? null)
  const devices = $derived(data.devices ?? [])
  let chosen = $state<string | null>(null)
  const device = $derived(devices.find((d) => d.id === chosen) ?? devices.find((d) => d.id === live?.device_id) ?? devices[0] ?? null)
  const subject = $derived(device ? subjectOf(device, data.rights) : undefined)
  const who = $derived(people(data.account, data.access, data.friends))
  const guests = $derived(joinedGuests(app.status?.share))
  const multi = $derived(field('network.multi_client'))

  let ask = $state<'' | 'trust' | 'remove'>('')
  let busy = $state(false)
  let detail: HTMLElement | null = $state(null)
  let trustZone: HTMLElement | null = $state(null)
  let removeButton: HTMLButtonElement | null = $state(null)
  let picking = $state<Device | null>(null)

  function choose(d: Device) {
    if (d.id === device?.id) return
    const direction = devices.indexOf(d) > devices.findIndex((x) => x.id === device?.id) ? 1 : -1
    const show = () => flushSync(() => ((chosen = d.id), (ask = '')))
    if (detail) swap(detail, show, { direction })
    else show()
  }

  async function run(call: () => Promise<void>) {
    busy = true
    try {
      await call()
    } catch (e) {
      notify('error', errorText(e))
      read('rights')
      read('devices')
    } finally {
      busy = false
    }
  }

  /** Donner la confiance se confirme ; la retirer, non. */
  function trust(on: boolean) {
    if (on) ask = 'trust'
    else setTrust(false)
  }
  const setTrust = (on: boolean) =>
    run(async () => {
      if (!subject || !device) return
      // La clé montrée à l'instant : si elle a changé depuis, Admin refuse.
      put('rights', await api.setRight(subject.id, on ? 'trusted' : 'added', on ? subject.key : undefined))
      ask = ''
      notify('ok', t(on ? 'devices.rights.given' : 'devices.rights.removed', { name: device.name }))
      await tick()
      trustZone?.querySelector<HTMLElement>('[role=switch]')?.focus({ preventScroll: true })
    })

  const remove = () =>
    run(async () => {
      const d = device
      if (!d) return
      const res = await api.forgetDevice(d.id)
      if (res.restart_pending) markRestartPending()
      if (app.status) app.status.pending_access = res.pending_access
      const later = res.pending_access.some((p) => !p.grant && p.account === d.user)
      notify('ok', t(!res.revoked ? 'devices.forgotten' : later ? 'devices.revokedLater' : 'devices.revoked', { name: d.name }))
      const show = () =>
        flushSync(() => {
          ask = ''
          chosen = null
          put('devices', res.devices)
        })
      if (detail) swap(detail, show, { direction: -1 })
      else show()
      read('rights')
      document.querySelector<HTMLElement>('.a-app')?.focus({ preventScroll: true })
    })

  const setLaunch = (d: Device, patch: Partial<Launch>) =>
    run(async () => {
      if (!d.launch) return
      put('devices', (await api.setLaunch(d.id, { ...d.launch, ...patch })).devices)
      notify('ok', t('devices.card.optionSaved', { name: d.name }))
    })

  /** « Dernière session il y a 2 h : écran de 3840 × 2160 à 120 Hz, latence de 8,3 ms. » */
  function sessions(d: Device): string {
    const isLive = live?.device_id === d.id
    const m = isLive ? live?.mode : d.last_mode
    const latency = isLive ? live?.latency_ms : d.latency_ms
    const details = [m && t('devices.card.screen', { mode: mode(m) }), isLive && live?.profile && t('devices.card.profile', { profile: live.profile }), latency && t('devices.card.latency', { latency: ms(latency) })].filter(Boolean).join(', ')
    const text = isLive ? t('devices.card.live', { details }) : !d.sessions ? t('devices.card.never') : details ? t('devices.card.last', { ago: ago(d.last_seen), details }) : t('devices.card.lastPlain', { ago: ago(d.last_seen) })
    return d.sessions ? `${text} ${tn('devices.card.history', d.sessions, { since: when(d.first_seen) })}.` : text
  }

  const whoIs = (w: NearWho | null) => (!w ? t('cristal.near.here') : w.code ? `${w.name} (${w.code})` : w.name)
  /** Une phrase qui commence par lui. */
  const starts = (w: NearWho | null) => ((s) => s.charAt(0).toUpperCase() + s.slice(1))(whoIs(w))
  const dropNear = (c: NearConsent) =>
    run(async () => {
      await api.revokeNear(c.id)
      if (data.near) put('near', { ...data.near, consents: data.near.consents.filter((x) => x.id !== c.id) })
      notify('ok', t('cristal.near.removed'))
    })
  const setNear = (changes: { displays?: boolean; sessions?: boolean }) => run(async () => put('near', await api.setNear(changes)))

  let deleting = $state<string | null>(null)
  const removeInvite = (i: Invite) =>
    run(async () => {
      put('invites', await api.deleteInvite(i.id))
      deleting = null
      notify('ok', t('devices.invites.deleted', { name: i.name }))
      read('devices')
    })
  /** Le mot de passe n'est montré qu'une fois : ici, sous son invitation. */
  let renewed = $state<InviteShown | null>(null)
  const renew = (i: Invite) =>
    run(async () => {
      renewed = await api.invitePassword(i.id)
      put('invites', renewed)
    })
</script>

<div class="a-int">
  <header class="a-tit">
    <div>
      <h1>{a('access.title')}</h1>
      <p class="kn-second">{a('access.text')}</p>
    </div>
    <div><Button icon="guests" href={href('acces/ajouter/invite')}>{a('access.invite')}</Button><Button kind="primary" icon="plus" href={href('acces/ajouter')}>{a('access.add')}</Button></div>
  </header>

  {#if data.rights && (data.rights.review || data.rights.notice)}<Review rights={data.rights} />{/if}

  <div class="a-cols">
    <div class="a-col1">
      <h2>{a('access.devices.title')}</h2>
      <div class="kn-group-card">
        {#each devices as d (d.id)}
          <button type="button" class="a-app" class:la={d.id === device?.id} aria-pressed={d.id === device?.id} onclick={() => choose(d)}>
            <Icon name={kindIcon(d.kind)} /><span><b>{d.name}</b><small class="kn-second">{deviceLine(d, live?.device_id === d.id)}</small></span>
            <em>{#if trusted(d, data.rights)}<Icon name="lend" /><span class="kn-sr">{a('access.trust.label')}</span>{/if}</em>
          </button>
        {:else}
          {#if data.devices}<div class="a-app"><span class="kn-second">{t('devices.list.empty')}</span></div>{/if}
        {/each}
      </div>
      {#if who.length}
        <h2>{a('access.accounts.title')}</h2>
        <div class="kn-group-card">
          {#each who as p (p.id)}<a class="a-app" href={href(p.path)}><Icon name="accounts" /><span><b>{p.name}</b><small class="kn-second">{p.detail}</small></span></a>{/each}
        </div>
      {/if}
    </div>

    <div class="a-col2">
      {#if device}
        <div class="kn-slab a-fiche">
          <div class="a-fi" bind:this={detail}>
            <h2>{device.name}</h2>
            <p class="kn-second">{deviceLine(device, live?.device_id === device.id)}</p>
            <div class="a-conf" bind:this={trustZone}>
              <div>
                <b>{a('access.trust.label')}</b><small class="kn-second">{a('access.trust.help')}</small>
                {#if subject && what(subject)}<small class="kn-second">{what(subject)}</small>{/if}
              </div>
              <Toggle label="{a('access.trust.label')} : {device.name}" on={subject?.role === 'trusted'} disabled={busy || !subject || (!subject.can_trust && subject.role !== 'trusted')} onchange={trust} />
            </div>
            <Confirm
              class="a-ask"
              size="normal"
              open={ask !== ''}
              {busy}
              text={ask === 'remove'
                ? device.own_account
                  ? a('access.removeConfirm', { appareil: device.name })
                  : t('devices.confirmForget', { name: device.name })
                : a('access.trust.confirm', { appareil: device.name })}
              yes={ask === 'remove' ? a('access.remove') : a('access.trust.give')}
              onyes={() => (ask === 'remove' ? remove() : setTrust(true))}
              oncancel={() => (ask = '')}
              back={() => removeButton}
            />
            <div class="a-ret" hidden={ask !== ''}><Button bind:el={removeButton} kind="bare" size="small" icon="non" onclick={() => (ask = 'remove')}>{device.own_account ? a('access.remove') : t('devices.list.forget')}</Button></div>
          </div>
        </div>
      {/if}
      <div class="a-inv">
        <h2>{a('access.guests.title')}</h2>
        {#if guests.length}
          <p>{list(guests.map((g) => g.name))}</p>
        {:else}
          <p>{a('access.guests.empty')}</p>
        {/if}
        <p class="kn-second">{a('access.guests.help')}</p>
      </div>
    </div>
  </div>

  <!-- Ce que les maquettes ne montrent pas : plus bas dans la page. -->
  <div class="a-suite">
    {#if device}
      <section>
        <h2>{t('cristal.access.startOf', { name: device.name })}</h2>
        <ul class="w-liste reg">
          <li>
            <div><b>{device.launch ? device.launch.name : t('devices.card.noApp')}</b><small>{t('devices.card.launchText')}</small></div>
            <Button size="small" onclick={() => (picking = device)}>{t(device.launch ? 'devices.card.change' : 'devices.card.choose')}</Button>
          </li>
          {#if device.launch}
            {@const closable = canCloseLaunch(device.launch)}
            <li>
              <div><b>{t('devices.card.closeAtEnd')}</b><small>{t(closable ? 'devices.card.closeAtEndHint' : 'devices.card.cannotClose')}</small></div>
              <Toggle label={t('devices.card.closeAtEnd')} on={device.launch.close_at_end && closable} disabled={!closable || busy} onchange={(v) => setLaunch(device, { close_at_end: v })} />
            </li>
            <li>
              <div><b>{t('devices.card.skipDesktop')}</b><small>{t('devices.card.skipDesktopHint')}</small></div>
              <Toggle label={t('devices.card.skipDesktop')} on={device.launch.skip_desktop} disabled={busy} onchange={(v) => setLaunch(device, { skip_desktop: v })} />
            </li>
          {/if}
          <li><div><b>{t('devices.card.sessionsTitle')}</b><small>{sessions(device)}</small></div></li>
        </ul>
      </section>
    {/if}

    {#if data.near}
      <section>
        <h2>{t('cristal.near.title')}</h2>
        <ul class="w-liste reg">
          {#if data.near.displays !== null}
            <li><div><b>{t('cristal.near.displays')}</b><small>{t('cristal.near.displaysHelp')}</small></div><Toggle label={t('cristal.near.displays')} on={data.near.displays} disabled={busy} onchange={(on) => setNear({ displays: on })} /></li>
          {/if}
          <li><div><b>{t('cristal.near.sessions')}</b><small>{t('cristal.near.sessionsHelp')}</small></div><Toggle label={t('cristal.near.sessions')} on={data.near.sessions} disabled={busy} onchange={(on) => setNear({ sessions: on })} /></li>
          {#each data.near.consents as c (c.id)}
            {@const line = t(`cristal.near.${c.never ? 'never' : c.use}`, { name: whoIs(c.other) })}
            <li>
              <div><b>{starts(c.giver)}</b><small>{line}</small></div>
              <Button size="small" disabled={busy} aria-label="{t('cristal.near.remove')} : {starts(c.giver)}. {line}" onclick={() => dropNear(c)}>{t('cristal.near.remove')}</Button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if data.invites?.invites.length}
      <section>
        <h2>{t('devices.invites.title')}</h2>
        <ul class="w-liste">
          {#each data.invites.invites as i (i.id)}
            <li>
              <Icon name="route" />
              <div>
                <b>{i.name}</b>
                <small>{t('devices.invites.line', { code: `${i.code.slice(0, 3)} ${i.code.slice(3)}`, date: dateAt(i.expires), n: i.devices.length, max: i.max_devices })}</small>
                {#if i.devices.some((d) => d.name)}<small>{list(i.devices.flatMap((d) => (d.name ? [d.name] : [])))}</small>{/if}
                {#if renewed?.invite.id === i.id}<small>{a('addDevice.password')} : <span class="kn-code-text">{renewed.password}</span>. {a('addDevice.writeItDownNowIt')}</small>{/if}
                <Confirm open={deleting === i.id} {busy} text={t('devices.invites.confirmDelete', { name: i.name })} yes={t('devices.invites.delete')} onyes={() => removeInvite(i)} oncancel={() => (deleting = null)} />
              </div>
              <Button size="small" disabled={busy} onclick={() => renew(i)}>{t('devices.invites.newPassword')}</Button>
              <Button size="small" kind="bare" disabled={busy} onclick={() => (deleting = i.id)}>{t('devices.invites.delete')}</Button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <section>
      <h2>{t('cristal.access.more')}</h2>
      <ul class="w-liste nav">
        {#each [{ path: 'acces/compte', icon: 'teams', text: a('account.kybernowAccount') }, { path: 'acces/utilisateurs', icon: 'accounts', text: a('users.users') }, { path: 'acces/pret', icon: 'lend', text: a('friends.lending') }] as const as l (l.path)}
          <li><a href={href(l.path)}><Icon name={l.icon} /><b>{l.text}</b><Icon name="suite" /></a></li>
        {/each}
      </ul>
      {#if multi}
        <ul class="w-liste reg">
          <li><div><b>{multi.label}</b><small>{multi.details}</small></div><Toggle label={multi.label} on={!!value('network.multi_client')} onchange={(v) => setValues({ 'network.multi_client': v })} /></li>
        </ul>
      {/if}
    </section>
  </div>
</div>

{#if picking}<AppPicker device={picking} onclose={() => (picking = null)} onsaved={(l) => put('devices', l)} />{/if}
