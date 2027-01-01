<!-- L'état de l'ordinateur d'abord : tout va bien ou non, qui demande, qui est là ; puis les accès, le chemin, ce qui s'est passé. -->
<script lang="ts">
  import { tick } from 'svelte'
  import Confirm from './Confirm.svelte'
  import { Button, CodeTiles, Dot, Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { isLent, lentLine } from '../lib/lend'
  import { sinceText } from '../lib/format'
  import { t, tn } from '../lib/i18n/index.svelte'
  import { joinedGuests, type PairRequest } from '../lib/api'
  import { app } from '../lib/store.svelte'
  import { endSession, session, stopShare, takeBack } from './live.svelte'
  import { data, watch } from './data.svelte'
  import { deviceLine, eventTime, kindIcon, people } from './look'
  import { href } from './nav.svelte'
  import OpenWeb from './OpenWeb.svelte'
  import Path from './Path.svelte'
  import Screen from './Screen.svelte'
  import { a } from './text'
  import OldApps from './OldApps.svelte'
  import { accept, refuse, requestLine, steady, waiting } from './pairing.svelte'
  import { trusted } from './rights'

  watch(['devices', 'rights', 'account', 'access', 'friends', 'events', 'relay', 'update'])

  const status = $derived(app.status)
  const computer = $derived(status?.hostname ?? t('app.host.thisComputer'))
  const live = $derived(status?.activity?.live ?? null)
  const web = $derived(live?.kind === 'browser')
  const requests = $derived(waiting(status?.pair_requests))

  // Ce qui demande une réponse passe avant le reste : la Station, son horloge, le relais, une mise à jour.
  const relay = $derived(data.relay)
  const away = $derived(!!relay?.server && relay.remote_access)
  const joined = $derived(away && relay?.state === 'joined')
  const service = $derived(status?.service.state)
  /** L'horloge retarde : la Station l'a écrit dans le fil il y a moins d'une heure. */
  const behind = $derived((data.events ?? []).find((e) => e.key === 'events.accountClockBehind' && session.now - e.at < 3600)?.params?.minutes)
  type Health = { title: string; text: string; ok?: string; action?: string; path?: string }
  const health = $derived.by<Health>(() => {
    if (service && service !== 'running')
      return { title: a('home.status.problem.label'), text: service === 'not_installed' ? `${t('overview.server.reinstall')}.` : t(service === 'starting' ? 'cristal.home.starting' : 'cristal.home.stopped'), action: a('nav.help'), path: 'depannage' }
    if (behind) return { title: a('home.status.problem.label'), text: a('home.status.problem.text', { duree: tn('format.minutes', Number(behind)) }), action: a('home.status.problem.action'), path: 'evenements' }
    if (away && relay?.state === 'unreachable') return { title: a('home.status.watch.label'), text: a('home.status.watch.text'), action: a('home.status.watch.action'), path: 'reseau/relais' }
    const checked = data.update?.checked_seconds_ago
    return { title: a('home.status.good.label'), text: status?.update_available ? t('cristal.home.goodUpdate') : a('home.status.good.text'), ok: checked == null ? undefined : checked < 60 ? t('cristal.home.checkedNow') : a('home.status.good.checked', { duree: sinceText(checked) }) }
  })

  let zone: HTMLElement
  let answered = $state('')
  /** Accepter ou refuser celle-là : sa carte s'en va, ce qui suit prend sa place, le focus y reste. */
  async function answer(r: PairRequest, run: (r: PairRequest) => Promise<boolean>) {
    if (!steady()) return
    answered = r.id
    const height = zone.offsetHeight
    const done = await run(r)
    answered = ''
    if (!done) return
    zone.style.minHeight = `${height}px`
    await tick()
    zone.focus({ preventScroll: true })
    zone.style.minHeight = ''
  }

  /** La session dont on demande la fin : une autre venue entre-temps ne prend pas la réponse. */
  let ending = $state<string | null>(null)
  let endButton: HTMLButtonElement | null = $state(null)
  const who = $derived(people(data.account, data.access, data.friends))
  const devices = $derived(data.devices ?? [])
  const passwordOk = $derived(!relay?.locked_until || relay.locked_until * 1000 < Date.now())
  const guests = $derived(joinedGuests(status?.share).length)
  const lent = $derived(!live && isLent(status?.lend) ? status!.lend! : null)
  const share = $derived(!live && status?.share?.origin === 'local' ? status.share : null)
</script>

<div class="a-int p-home">
  <section class="a-etat">
    <BlockThumb off={service === 'stopped' || service === 'not_installed'} />
    <div>
      <h1>{health.title}</h1>
      <p>{health.text}</p>
      {#if health.ok}<p class="kn-second"><Dot />{health.ok}</p>{:else if health.action}<Button size="small" icon={health.path === 'reseau/relais' ? 'network' : undefined} href={href(health.path!)}>{health.action}</Button>{/if}
      <div class="a-web">
        <OpenWeb {computer} primary={!requests.length && !live && !lent && !!health.ok} />
        <small>{web ? a('features.web.ouvert') : live ? a('features.web.pris', { n: live.name }) : a('features.web.libre')}</small>
      </div>
    </div>
  </section>

  <div class="a-zone" tabindex="-1" bind:this={zone}>
    {#if requests.length > 1}<p class="a-nb"><Dot state="waiting" />{tn('cristal.requests', requests.length)}</p>{/if}
    {#each requests as r (r.id)}
      <section class="a-dem kn-slab" aria-labelledby="t-{r.id}">
        <h2 id="t-{r.id}">{a('request.title', { appareil: r.name })}</h2>
        <div><small>{a('request.code')}<span class="a-de">{requestLine(r, session.now)}</span></small><CodeTiles code="{r.code.slice(0, 3)} {r.code.slice(3)}" /></div>
        <p class="kn-second">{a('request.help')}</p>
        <div class="act">
          <Button kind="primary" disabled={answered === r.id} onclick={() => answer(r, (x) => accept(x))}>{a('request.accept')}</Button>
          <Button disabled={answered === r.id} onclick={() => answer(r, refuse)}>{a('request.refuse')}</Button>
        </div>
      </section>
    {:else}
      <section class="a-sess">
        <h2>{a('home.session.title')}</h2>
        {#if live}
          <p><Dot /><b>{web ? a('features.web.ici') : a('home.session.active', { appareil: live.name, duree: sinceText(session.now - live.started_at) })}</b>{#if guests}<span class="kn-second">{tn('share.guests', guests)}</span>{/if}</p>
          <Button size="small" bind:el={endButton} disabled={session.ending || live.end_requested} aria-expanded={ending === live.device_id} onclick={() => (ending = live.device_id)}>{live.end_requested ? t('overview.endRequested') : a('home.session.end')}</Button>
          <Confirm open={ending === live.device_id} text={t('overview.confirmEnd', { who: live.name })} yes={a('home.session.end')} onyes={() => ((ending = null), endSession())} oncancel={() => (ending = null)} back={() => endButton} />
        {:else if lent}
          <p><Dot /><b>{lentLine(lent)}</b></p>
          <Button size="small" disabled={session.ending || lent.state === 'ending'} onclick={() => takeBack(!!lent.notice)}>{t(lent.notice ? 'lend.host.takeBackNow' : 'lend.host.takeBack')}</Button>
        {:else if share}
          <p><Dot /><b>{t('share.titleLocal', { n: share.display.index })}{guests ? ` · ${tn('share.guests', guests)}` : ''}</b></p>
          <Button size="small" disabled={session.ending} onclick={stopShare}>{t('share.stop')}</Button>
        {:else}
          <p class="kn-second">{a('home.session.none')}</p>
        {/if}
      </section>
    {/each}
    <OldApps />
  </div>

  <div class="a-trois">
    <section class="a-qui">
      <header><h2>{a('home.access.title')}</h2><Button kind="bare" size="small" href={href('acces')}>{a('home.access.action')}</Button></header>
      <ul>
        {#each devices.slice(0, 6) as d (d.id)}
          <li>
            <Icon name={kindIcon(d.kind)} /><span><b>{d.name}</b><small>{deviceLine(d, live?.device_id === d.id)}</small></span>
            {#if trusted(d, data.rights)}<em title={a('access.trust.label')}><Icon name="lend" /><span class="kn-sr">{a('access.trust.label')}</span></em>{/if}
          </li>
        {/each}
        {#each who.slice(0, 3) as p (p.id)}<li><Icon name="accounts" /><span><b>{p.name}</b><small>{p.detail}</small></span></li>{/each}
        {#if data.devices && !devices.length && !who.length}<li><span><small>{t('devices.list.empty')}</small></span></li>{/if}
      </ul>
    </section>

    <section>
      <header><h2>{a('home.away.title')}</h2><Button kind="bare" size="small" href={href('reseau/relais')}>{a('home.away.action')}</Button></header>
      <Path size="mini" {computer} relay={relay?.server || a('network.relay.label')} device={devices.find((d) => d.kind === 'phone')?.name ?? ''} {away} {joined} />
      <p class="a-ln"><Dot state={joined ? 'on' : 'off'} /><b>{a(away ? 'home.away.on' : 'home.away.off')}</b></p>
      <header class="suite"><h2>{a('home.security.title')}</h2><Button kind="bare" size="small" href={href('securite')}>{a('home.security.action')}</Button></header>
      <ul class="a-oks">
        <li><Icon name="ok" />{a('home.security.password')}</li>
        <li class:no={!passwordOk}><Icon name={passwordOk ? 'ok' : 'alerte'} />{passwordOk ? a('home.security.attempts') : t('cristal.home.locked')}</li>
        <li><Icon name="ok" />{relay?.remote_admin ? a('security.remote.label') : a('home.security.remote')}</li>
      </ul>
    </section>

    <section class="a-ev">
      <header><h2>{a('home.events.title')}</h2></header>
      <ol>
        {#each (data.events ?? []).slice(0, 5) as e, i (`${e.at}-${i}`)}<li><time datetime={new Date(e.at * 1000).toISOString()}>{eventTime(e.at)}</time><span>{e.text}</span></li>{/each}
      </ol>
      {#if data.events && !data.events.length}<p class="kn-second">{a('home.events.empty')}</p>{/if}
    </section>
  </div>
  <p class="a-jour">{a('home.daily.text')} <Button kind="bare" size="small" href="kybernow://open">{a('features.web.link')}</Button></p>
</div>
<div class="a-int a-sous"><Screen /></div>
