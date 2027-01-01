<!--
  « Mise à jour » de la Station : version, versions reçues, redémarrage. Après un appel accepté, l'app suit la
  Station jusqu'à son retour (`station_pending`, puis `station-outcome`). Quelqu'un s'en sert : on demande d'abord.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Dot, Surface } from '$cristal'
  import { invoke, listen, stationRefusal, stationRefusalText, type StationOutcome } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { placed } from './facets'
  import type { StationSettings } from './station.svelte'

  let { room, station, version }: { room: Room; station: StationSettings; version: string } = $props()
  const T = page.text
  type Kind = 'restart' | 'update'
  let calling = $state<Kind | null>(null)
  let searching = $state(false)
  let outcome = $state('')
  let ask = $state<{ kind: Kind; device: string | null } | null>(null)
  let last: typeof ask = $state(null)
  let el: Record<Kind, HTMLButtonElement | null> = $state({ restart: null, update: null })

  const info = $derived(room.computer.info?.station ?? null)
  const pending = $derived(room.computer.station_pending ?? null)
  const update = $derived(info?.update.available && info.update.version ? info.update : null)
  const restarting = $derived(calling === 'restart' || pending === 'restart' || !!info?.restarting)
  const installing = $derived(calling === 'update' || pending === 'update' || !!info?.update.installing)
  const busy = $derived(restarting || installing)
  const now = $derived(info?.version || room.computer.info?.admin_version || '')
  const can = $derived(station.rights)
  const channel = $derived(station.all?.update?.channel ?? null)

  onMount(() => {
    const off = listen<StationOutcome>('station-outcome', (o) => {
      if (o.id !== room.computer.id) return
      outcome = { restarted: t('station.restarted'), updated: t('station.updated', { version: o.version ?? '' }), update_failed: t('station.update_failed'), slow_back: t('station.slow_back'), follow_refused: t('station.follow_refused'), restart_refused: t('station.restart_refused'), silent: '' }[o.outcome] ?? ''
      void station.read()
    })
    return () => void off.then((f) => f())
  })
  async function run(kind: Kind, force = false) {
    ask = null
    outcome = ''
    calling = kind
    try {
      await invoke(kind === 'restart' ? 'station_restart' : 'station_update', { id: room.computer.id, force })
    } catch (e) {
      const r = stationRefusal(e)
      if (r.kind === 'in_session') last = ask = { kind, device: r.device }
      outcome = stationRefusalText(r, update?.version ?? '') ?? ''
    } finally {
      calling = null
    }
  }
  async function search() {
    searching = true
    outcome = ''
    try {
      await invoke('station_check', { id: room.computer.id })
    } catch (e) {
      outcome = String(e)
    } finally {
      searching = false
    }
  }
</script>

<Scene kind="maj" name={room.computer.name} here={String(page.names.moi)} x={{ marks: [placed('station', tintOf(room.computer.id), 150, 34), placed('link', tintOf(room.computer.id), 720, 34)], ver: now, link: version, cours: installing }} />
<ul class="rg-ls">
  <Row id="version" title={t('station.name_version', { version: now })} help={T('setting.version.help')}>
    {#if busy}<span class="o-etat" role="status"><Dot state="waiting" />{T(restarting ? 'stationUpdate.redemarre' : 'stationUpdate.cours')}</span>
    {:else}
      <span class="o-etat" role="status"><Dot state={update ? 'waiting' : 'on'} />{update ? T('stationUpdate.dispo', { version: update.version ?? '' }) : T('stationUpdate.ajour')}</span>
      {#if update?.installable && can?.update}<Button size="small" kind="primary" bind:el={el.update} onclick={() => run('update')}>{T('button.version.done')}</Button>
      {:else if !update && can?.update}<Button size="small" aria-disabled={searching} onclick={() => !searching && search()}>{T(searching ? 'stationUpdate.cherche' : 'button.version.label')}</Button>{/if}
    {/if}
    {#snippet more()}
      {#if update?.requires_setup}<p class="rg-av">{t('station.requires_setup', { version: update.version ?? '' })}</p>{/if}
      {#if outcome}<p class="rg-av" role="status">{outcome}</p>{/if}
    {/snippet}
  </Row>
  {#if channel}<Row id="canal"><Choice label={T('setting.canal.label')} options={(['stable', 'beta'] as const).map((value, i) => ({ value, label: T(`value.canal.${i}`) }))} value={channel} onpick={(c) => station.put('update', { channel: c })} /></Row>{/if}
  {#if can?.restart}<Row id="relance"><Button size="small" disabled={busy} bind:el={el.restart} onclick={() => run('restart')}>{T(restarting ? 'stationUpdate.redemarre' : 'button.relance.label')}</Button></Row>{/if}
</ul>
{#if update?.installable && can?.update && room.computer.offer?.away_text}<p class="d2 rg-pied">{room.computer.offer.away_text}</p>{/if}
{#if room.relayed && can && !(can.restart && can.update)}<p class="d2 rg-pied">{t('station.via_relay')}</p>{/if}
<Surface open={!!ask} onclose={() => (ask = null)} role="alertdialog" place="dialog" labelledby="rg-coupe" describedby="rg-coupe-t" focus="[data-no]" from={() => last && el[last.kind]}>
  {#if last}
    <h2 id="rg-coupe">{last.device ? t('station.in_session_title', { device: last.device }) : t('station.in_session_anonymous')}</h2>
    <p id="rg-coupe-t">{t(last.kind === 'restart' ? 'station.in_session_restart' : 'station.in_session_update')}</p>
    <div class="rg-bts"><Button kind="primary" onclick={() => last && run(last.kind, true)}>{t(last.kind === 'restart' ? 'station.restart_anyway' : 'station.update_anyway')}</Button><Button data-no onclick={() => (ask = null)}>{t('common.cancel')}</Button></div>
  {/if}
</Surface>
