<!-- « Prêt » : prêter l'ordinateur ou le reprendre, ce que l'ami y trouve, et les créneaux des habitués. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Choice, Dot, Icon } from '$cristal'
  import { clock, invoke, type LendPanel } from '../lib/api'
  import { from } from './guests'
  import { t } from '../lib/i18n/index.svelte'
  import LendCode from './LendCode.svelte'
  import Dropdown from './Dropdown.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import { allowed, type Friend, type Launch, type StationSettings } from './station.svelte'

  let { room, station, readonly = false, onadmin }: { room: Room; station: StationSettings; readonly?: boolean; onadmin: () => void } = $props()
  const T = page.text
  const DURATIONS = [3600, 7200, 14400, null]
  const l = $derived(station.all?.lend ?? null)
  let panel = $state.raw<LendPanel | null>(null)
  /** La fenêtre du code. */
  let coding = $state(false)
  let lender: HTMLButtonElement | null = $state(null)
  let naming = $state(false)
  const lent = $derived(panel && panel.state !== 'free' ? panel : null)
  /** Le compte Steam proposé au prochain prêt, retenu par cette app : la Station n'en garde pas (son « steam » dit si Steam est permis). */
  const KEY = untrack(() => `kn.lend.steam.${room.computer.id}`)
  let steam = $state<'friend' | 'host'>(localStorage.getItem(KEY) === 'host' ? 'host' : 'friend')
  const apps = $derived(allowed(l))
  // Une Station d'avant ne dit pas la durée : 2 heures, comme avant.
  const duration = $derived(l && 'duration' in l ? (l.duration ?? null) : 7200)

  let working = $state(false)
  async function ask(command: string, args: object = {}) {
    working = command !== 'lend_state'
    try {
      panel = await invoke<LendPanel>(command, { id: room.computer.id, ...args })
      station.error = ''
    } catch (e) {
      station.error = String(e)
    } finally {
      working = false
    }
  }
  onMount(() => {
    void ask('lend_state')
    void station.readApps()
    void station.readFriends()
    const timer = setInterval(() => (lent || panel?.code) && document.visibilityState === 'visible' && void ask('lend_state'), 3000)
    return () => clearInterval(timer)
  })
  const send = (apps: { kind: string; target: string; close_at_end?: boolean; skip_desktop?: boolean }[]) =>
    station.put('lend', { apps: apps.map((a) => ({ kind: a.kind, target: a.target, close_at_end: a.close_at_end ?? true, skip_desktop: a.skip_desktop ?? false })) })
  const others = $derived(station.apps.filter((a) => !l?.apps.some((x) => x.kind === a.kind && x.target === a.target)))
  async function copy() {
    return invoke('copy_text', { text: panel?.code?.web || panel?.code?.link || '' }).then(() => true, (e) => ((station.error = String(e)), false))
  }

  // ── La semaine : les créneaux de chaque habitué, jour par jour (lundi d'abord) ──
  const slots = $derived(station.friends.filter((f) => f.enabled).flatMap((f) => f.slots.flatMap((s) => s.days.map((day) => ({ friend: f, slot: s, day })))))
  const minutes = (h: string) => Number(h.split(':')[0]) * 60 + Number(h.split(':')[1] ?? 0)
  const [DAY0, DAY1] = [8 * 60, 24 * 60]
  const top = (h: string) => (Math.max(0, minutes(h) - DAY0) / (DAY1 - DAY0)) * 100
  const tall = (a: string, b: string) => Math.max(4, (((minutes(b) > minutes(a) ? minutes(b) : DAY1) - Math.max(DAY0, minutes(a))) / (DAY1 - DAY0)) * 100)
  /** « 17–19 h » ; les minutes seulement s'il y en a. */
  const span = (s: { start: string; end: string }) => (/:00/.test(s.start) && /:00/.test(s.end) ? `${Number(s.start.slice(0, 2))}–${Number(s.end.slice(0, 2))}\u00a0h` : `${s.start}–${s.end}`)
  /** Un clic sur un jour : le créneau du premier habitué s'ajoute ou s'enlève ce jour-là. */
  function day(d: number) {
    const here = slots.filter((s) => s.day === d)
    if (here.length) {
      for (const f of new Set(here.map((h) => h.friend))) void station.slots(f.id, f.slots.map((s) => ({ ...s, days: s.days.filter((x) => x !== d) })).filter((s) => s.days.length))
      return
    }
    const f: Friend | undefined = station.friends.find((x) => x.enabled)
    if (f) void station.slots(f.id, [...f.slots, { days: [d], start: '18:00', end: '20:00' }])
  }
</script>

{#if l}
  <LendCode
    open={coding && !lent}
    name={room.computer.name}
    code={panel?.code ?? null}
    {apps}
    {duration}
    {steam}
    {working}
    error={coding ? station.error : ''}
    from={() => lender}
    onclose={() => (coding = false)}
    oncreate={(duration, steam) => void ask('lend_code', { duration, steam })}
    oncancel={() => void ask('lend_cancel_code')}
    oncopy={copy}
  />
  <Scene kind="pret" name={room.computer.name} v={{ pretok: l.enabled ? 1 : 0, duree: Math.max(0, DURATIONS.indexOf(duration)) }} x={{ prete: !!lent, ami: lent?.borrower?.name ?? '', t: { v: { duree: [0, 1, 2, 3].map((i) => T(`value.duree.${i}`)) } } }} />
  {#if panel?.requests.length}
    <ul class="rg-gens">
      {#each panel.requests as r (r.id)}
        <li class="rg-dem">
          <Dot state="waiting" /><span><b>{t('lend.wants_to_borrow', { name: r.name })}</b><small>{from(r)}</small></span>
          <Button size="small" kind="primary" onclick={() => ask('lend_answer', { request: r.id, accept: true, steam })}>{T('guests.accepter')}</Button>
          {#if r.kind !== 'slot'}<Button size="small" kind="bare" onclick={() => ask('lend_answer', { request: r.id, accept: false, steam })}>{T('guests.refuser')}</Button>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  <div class="rg-appel" class:is-off={!l.enabled} inert={!l.enabled}>
    {#if lent}
      <Button size="large" onclick={() => ask('lend_take_back', { now: false })}>{T('pret.reprendre')}</Button>
      <p><b>{lent.borrower?.until ? T('pret.enPret', { personne: lent.borrower.name, heure: clock(lent.borrower.until) }) : t('lend.lent_to', { name: lent.borrower?.name ?? '' })}</b> {T('pret.avis', { personne: lent.borrower?.name ?? '' })}</p>
    {:else}
      <Button kind="primary" size="large" bind:el={lender} aria-haspopup="dialog" onclick={() => (coding = true)}>{T('pret.preter')}</Button>
      <p>{T('pret.note')}</p>
    {/if}
  </div>
  <ul class="rg-ls" class:is-off={readonly} inert={readonly}>
    <Row id="pretok" on={l.enabled} onchange={(enabled) => station.put('lend', { enabled })} />
    {#if 'duration' in l}<Row id="duree" off={!l.enabled}><Choice label={T('setting.duree.label')} options={DURATIONS.map((value, i) => ({ value: i, label: T(`value.duree.${i}`) }))} value={DURATIONS.indexOf(duration)} onpick={(i) => station.put('lend', { duration: DURATIONS[i] })} /></Row>{/if}
    <Row id="steam" off={!l.enabled}><Choice label={T('setting.steam.label')} options={[0, 1].map((value) => ({ value, label: T(`value.steam.${value}`) }))} value={steam === 'host' ? 1 : 0} onpick={(v) => localStorage.setItem(KEY, (steam = v === 1 ? 'host' : 'friend'))} /></Row>
    <Row id="permises" off={!l.enabled}>
      <span class="rg-puces">{#each apps as a (a.kind + a.target)}<button type="button" aria-label={T('pret.retireApp', { a: a.name })} onclick={() => (a.kind === 'steam' && !a.target ? station.put('lend', { steam: false }) : send(l.apps.filter((x) => x !== a)))}>{a.name}<Icon name="non" /></button>{/each}</span>
      <Dropdown icon="plus" label={T('pret.app')} options={[...(l.steam ? [] : ['Steam']), ...others.map((a) => a.name)]} value={-1} onpick={(i) => (!l.steam && i === 0 ? station.put('lend', { steam: true }) : send([...(l.apps as Launch[]), others[i - (l.steam ? 0 : 1)]]))}>{T('pret.app')}</Dropdown>
    </Row>
    <Row id="prenom" help={T('setting.prenom.help', { personne: l.host_name || t('settings.your_name') })} off={!l.enabled}>
      {#if naming}
        <!-- svelte-ignore a11y_autofocus -->
        <form onsubmit={(e) => (e.preventDefault(), (naming = false), void station.put('lend', { host_name: new FormData(e.currentTarget).get('name') }))}>
          <input class="kn-field" name="name" aria-label={T('setting.prenom.label')} value={l.host_name ?? ''} maxlength="40" autocomplete="off" autofocus />
          <Button size="small" type="submit">{t('common.ok')}</Button>
        </form>
      {:else}
        <Button size="small" onclick={() => (naming = true)}>{T('button.prenom.label')}</Button>
      {/if}
    </Row>
  </ul>
  <div class="rg-sem" class:is-off={!l.enabled || readonly} inert={!l.enabled || readonly}>
    <div class="rg-st"><div><h4>{T('pret.semaine')}</h4><p>{T('pret.semaineT')}</p></div><Button size="small" icon="plus" onclick={onadmin}>{T('pret.ami')}</Button></div>
    {#if station.friends.length}
      <div class="rg-jours">
        {#each [1, 2, 3, 4, 5, 6, 7] as d, i (d)}
          {@const here = slots.filter((s) => s.day === d)}
          <button type="button" aria-pressed={here.length > 0} aria-label="{T(`pret.jours.${i}`)}{here.map((s) => `, ${s.friend.name} ${s.slot.start}–${s.slot.end}`).join('')}" onclick={() => day(d)}>
            <b>{T(`pret.jours.${i}`)}</b><span class="rg-jour">{#each here as s, k (k)}<i style:top="{top(s.slot.start)}%" style:height="{tall(s.slot.start, s.slot.end)}%"></i>{/each}</span>
            <small>{here[0] ? `${here[0].friend.name} ${span(here[0].slot)}` : '\u00a0'}</small>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}
