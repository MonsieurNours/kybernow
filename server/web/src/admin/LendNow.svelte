<!--
  Prêter tout de suite (docs/pret.md) : l'état du prêt et ce qu'on peut y faire, un code pour une séance, les apps
  permises et les réglages. Les amis et leurs créneaux ont leur page (Friends.svelte).
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, CodeTiles, Dot, Icon, Toggle, type DotState } from '$cristal'
  import { adminLend, api, type Launch, type LendDuration, type LendRequest, type LendSettings, type LendSteam, type LendView } from '../lib/api'
  import { ago, copyText, sinceText } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import { askingRequests, countdown, dayName, durationName, hourText, LEND_DURATIONS, lendAppName, lentLine, nextSlot, proposedDuration, slotStarting, steamName, takingBack, weekday } from '../lib/lend'
  import { app, errorText, notify, refreshStatus, setLend } from '../lib/store.svelte'
  import AppPicker from './AppPicker.svelte'
  import Confirm from './Confirm.svelte'
  import { data, watch } from './data.svelte'
  import FormField from './FormField.svelte'
  import { href } from './nav.svelte'
  import { places } from './places'
  import Qr from './Qr.svelte'
  import { relayed } from './relayed.svelte'
  import Row from './Row.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['friends'], 15_000)
  let settings = $state<LendSettings | null>(null)
  let own = $state<LendView | null>(null)
  let hostName = $state('')
  const view = $derived(app.status?.lend ?? own)
  const b = $derived(view?.borrower ?? null)
  let busy = $state(false)
  let now = $state(Date.now() / 1000)
  onMount(() => {
    api.lendSettings().then((s) => ((settings = s), (hostName = s.host_name ?? '')), (e) => notify('error', errorText(e)))
    adminLend.view().then((v) => (own = v), () => {})
    const timer = setInterval(() => (now = Date.now() / 1000), 1000)
    return () => clearInterval(timer)
  })

  const notice = $derived(takingBack(view))
  const queue = places<LendRequest>((r) => r.since)
  const requests = $derived(queue.of(askingRequests(view)))
  const slotName = $derived(slotStarting(view))
  const relay = relayed(() => view?.code)
  const slot = $derived(nextSlot(data.friends ?? [], new Date(now * 1000)))
  const slotLine = $derived(!slot ? '' : slot.now ? t('lend.admin.state.free.slotNow', { name: slot.name, time: hourText(slot.end) }) : t('lend.admin.state.free.nextSlot', { name: slot.name, day: dayName(weekday(new Date(slot.start * 1000))), time: hourText(slot.start) }))

  let steam = $state<LendSteam>('friend')
  let picked = $state<LendDuration | undefined>(undefined)
  const duration = $derived(picked === undefined ? proposedDuration(view) : picked)
  let answers = $state<Record<string, LendSteam>>({})
  const STEAM = $derived((['friend', 'host'] as LendSteam[]).map((s) => ({ value: s, label: steamName(s) })))
  const choice = (id: string, offered?: LendSteam) => answers[id] ?? offered ?? 'friend'

  async function act(call: () => Promise<LendView>) {
    busy = true
    try {
      const v = await call()
      own = v
      setLend(v)
    } catch (e) {
      notify('error', errorText(e))
      refreshStatus()
    } finally {
      busy = false
    }
  }
  async function save(changes: Parameters<typeof api.setLendSettings>[0], done?: string) {
    busy = true
    try {
      settings = await api.setLendSettings(changes)
      if (done) notify('ok', done)
      refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }
  let copied = $state(false)
  async function copy() {
    if (!view?.code || !(await copyText(view.code.web))) return notify('error', t('share.copyFailed'))
    copied = true
    setTimeout(() => (copied = false), 2400)
  }
  let picking = $state(false)
  let stopping = $state(false)
  const same = (x: Launch, y: Launch) => x.kind === y.kind && x.target === y.target
  const addApp = (l: Launch) => settings && !settings.apps.some((x) => same(x, l)) && save({ apps: [...settings.apps, l] }, t('lend.apps.added', { app: l.name }))
</script>

{#snippet head(dot: DotState, status: string, title: string)}<p class="o-etat"><Dot state={dot} />{status}</p><h2>{title}</h2>{/snippet}

<div class="w-corps">
  <Title title={t('lend.admin.lendNow')} text={t('lend.admin.intro')} />
  <div class="w-col">
    {#if settings && !settings.enabled}
      <p class="w-note">{t('lend.admin.off.warning')}</p>
      <Button kind="primary" disabled={busy} onclick={() => save({ enabled: true })}>{t('lend.admin.off.enable')}</Button>
    {:else if settings && view}
      <section class="kn-slab w-secu libre" aria-live="polite">
        {#if b && view.state === 'ending'}
          {@render head('waiting', t('lend.admin.state.ending.status'), t('lend.admin.state.ending.title'))}
        {:else if b && notice !== null}
          {@const taken = view.notice?.reason === 'taken_back'}
          {@render head('alert', t(taken ? 'lend.admin.state.notice.status' : 'lend.admin.state.notice.endStatus'), taken ? t('lend.host.takingBack', { time: countdown(notice - now) }) : t('lend.admin.state.notice.endTitle', { time: countdown(notice - now) }))}
          <p>{t('lend.admin.state.notice.warned', { name: b.name })}</p>
          <div class="act"><Button disabled={busy} onclick={() => act(() => adminLend.takeBack(true))}>{t('lend.host.takeBackNow')}</Button></div>
        {:else if b}
          {@render head(b.connected ? 'on' : 'waiting', t(view.state === 'preparing' ? 'lend.admin.state.preparing.status' : 'lend.admin.state.lent.status'), view.state === 'preparing' ? t('lend.admin.state.preparing.title', { name: b.name }) : lentLine(view))}
          <p class="kn-second">{[t('lend.admin.state.lent.since', { time: hourText(b.since) }), t(`lend.admin.kind.${b.kind}`), b.via === 'relay' ? t('lend.requests.away', { app: lendAppName(b.app) }) : lendAppName(b.app), steamName(b.steam), b.until && t('lend.bar.left', { time: sinceText(b.until - now) }), !b.connected && t('lend.host.disconnected')].filter(Boolean).join(' · ')}</p>
          {#if b.image_error}<p>{t('lend.admin.state.imageError', { reason: b.image_error })}</p>{/if}
          {#if view.state !== 'preparing'}<div class="act"><Button disabled={busy} onclick={() => act(() => adminLend.takeBack(false))}>{t('lend.host.takeBack')}</Button></div>{/if}
        {:else if requests.length}
          {#each requests as r (r.id)}
            <div class="w-demande">
              {@render head('waiting', t('lend.admin.state.request.status'), t('lend.requests.asks', { name: r.name }))}
              <p class="kn-second">{r.via === 'relay' ? t('lend.requests.away', { app: lendAppName(r.app) }) : lendAppName(r.app)} · {ago(r.since)}</p>
              {#if app.status?.activity.live}<p>{t('lend.admin.state.request.inUse')}</p>{/if}
              <Choice label={t('lend.steam.label')} options={STEAM} value={choice(r.id, r.steam)} onpick={(v) => (answers[r.id] = v as LendSteam)} />
              <div class="act"><Button kind="primary" disabled={busy} onclick={() => queue.steady() && act(() => adminLend.answer(r.id, true, choice(r.id, r.steam)))}>{t('lend.requests.accept')}</Button><Button disabled={busy} onclick={() => queue.steady() && act(() => adminLend.answer(r.id, false, choice(r.id, r.steam)))}>{t('lend.requests.refuse')}</Button></div>
            </div>
          {/each}
        {:else if slotName !== null}
          {@render head('waiting', t('lend.admin.state.slot.status'), t('lend.requests.slot', { name: slotName }))}
        {:else if view.code}
          {@render head('waiting', t('lend.admin.state.code.status'), t('lend.admin.state.code.title'))}
          <CodeTiles code="{view.code.code.slice(0, 3)} {view.code.code.slice(3)}" />
          {#if relay.now !== 'waiting'}<Qr text={view.code.link} label={t('lend.qrLabel')} />{/if}
          <p class="kn-second">{[durationName(view.code.duration), steamName(view.code.steam), t('lend.admin.state.code.valid', { time: sinceText(view.code.expires - now) })].join(' · ')}</p>
          <p class="kn-second">{relay.now === 'waiting' ? t('share.relayPreparing') : relay.now === 'unreachable' ? t('share.relayUnreachable') : t('lend.help')}</p>
          <div class="act"><Button kind="primary" icon="lien" disabled={relay.now === 'waiting'} onclick={copy}>{a(copied ? 'common.linkCopied' : 'common.copyTheLink')}</Button><Button disabled={busy} onclick={() => act(() => adminLend.cancelCode())}>{t('lend.cancelCode')}</Button></div>
        {:else}
          {@render head('off', t('lend.admin.state.free.status'), t('lend.admin.dialog.codeTitle'))}
          <p class="kn-second">{t('lend.startHelp')}{slotLine ? ` ${slotLine}.` : ''}</p>
          <fieldset><legend id="l-duree">{t('lend.duration.label')}</legend><Choice labelledby="l-duree" options={LEND_DURATIONS.map((d) => ({ value: String(d), label: durationName(d) }))} value={String(duration)} onpick={(v) => (picked = v === 'null' ? null : (Number(v) as LendDuration))} /></fieldset>
          <fieldset><legend id="l-st">{t('lend.steam.label')}</legend><Choice labelledby="l-st" options={STEAM} value={steam} onpick={(v) => (steam = v as LendSteam)} /><p class="w-aide">{t(steam === 'friend' ? 'lend.admin.dialog.steamFriendHelp' : 'lend.admin.dialog.steamHostHelp')}</p></fieldset>
          <p class="kn-second">{t('lend.once')}</p>
          <div class="act"><Button kind="primary" icon="lend" disabled={busy} onclick={() => act(() => adminLend.code(duration, steam))}>{t('lend.create')}</Button></div>
        {/if}
      </section>

      <h2>{t('lend.apps.title')}</h2>
      <p class="w-aide">{t('lend.apps.sub')}</p>
      <ul class="w-liste">
        <li>
          <Icon name="apps" /><div><b>{t('lend.admin.settings.steam')}</b><small>{t(settings.steam_found === false ? 'lend.apps.steamMissing' : 'lend.admin.settings.steamHelp')}</small></div>
          <Toggle label={t('lend.admin.settings.steam')} on={settings.steam} disabled={busy} onchange={(v) => save({ steam: v })} />
        </li>
        {#each settings.apps as x (`${x.kind} ${x.target}`)}
          <li>
            {#if x.icon}<img class="w-app" src={api.appIconUrl(x.icon)} alt="" width="32" height="32" />{:else}<i class="w-ini" aria-hidden="true">{x.name[0]?.toUpperCase()}</i>{/if}
            <div><b>{x.name}</b></div>
            <Button size="small" kind="bare" disabled={busy} onclick={() => save({ apps: settings!.apps.filter((y) => !same(x, y)) }, t('lend.apps.removed', { app: x.name }))}>{a('common.remove')}<span class="kn-sr"> {x.name}</span></Button>
          </li>
        {/each}
      </ul>
      <Button icon="plus" disabled={busy} onclick={() => (picking = true)}>{t('lend.apps.add')}</Button>

      <h2>{t('lend.admin.settings.title')}</h2>
      <form onsubmit={(e) => (e.preventDefault(), save({ host_name: hostName.trim() }, t('lend.admin.settings.hostNameSaved')))}>
        <FormField label={t('lend.admin.settings.hostName')} bind:value={hostName} maxlength={40} placeholder={settings.host_default ?? ''} help={t('lend.admin.settings.hostNameHelp', { name: hostName.trim() || settings.host_default || '' })} />
        {#if hostName.trim() !== (settings.host_name ?? '')}<div class="act"><Button type="submit" size="small" disabled={busy}>{a('common.save')}</Button></div>{/if}
      </form>
      <ul class="w-liste reg">
        <Row title={t('lend.admin.settings.duration')} text={t('lend.admin.settings.durationHelp')}>
          <Choice label={t('lend.admin.settings.duration')} options={LEND_DURATIONS.map((d) => ({ value: String(d), label: durationName(d) }))} value={String(settings.duration === undefined ? 7200 : settings.duration)} disabled={busy} onpick={(v) => save({ duration: v === 'null' ? null : (Number(v) as LendDuration) })} />
        </Row>
        <Row title={t('lend.admin.settings.session')} text={t('lend.admin.settings.sessionHelp')} />
        <Row title={t('lend.admin.settings.off')} text={t('lend.admin.settings.offHelp')}>
          {#snippet below()}<Confirm open={stopping} {busy} text={t('lend.admin.settings.offHelp')} yes={t('lend.admin.settings.off')} onyes={() => ((stopping = false), save({ enabled: false }))} oncancel={() => (stopping = false)} />{/snippet}
          {#if !stopping}<Button size="small" disabled={busy} onclick={() => (stopping = true)}>{t('cristal.station.turnOff')}</Button>{/if}
        </Row>
      </ul>
      <p class="w-note">{t('lend.warning')}</p>
      <Button href={href('acces/pret')}>{a('friends.friends')}</Button>
    {/if}
  </div>
</div>

{#if picking}<AppPicker onpick={addApp} onclose={() => (picking = false)} />{/if}
