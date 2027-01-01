<!--
  Après une mise à jour de l'app : les Stations qui ont aussi la leur (docs/link-ui.md « Mise à jour des Stations »), l'une
  après l'autre. Quelqu'un s'en sert : on demande avant de couper sa session.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Dot, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import Thumb from '../cristal/Thumb.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { invoke, listen, stationRefusal, stationRefusalText, type Computer, type StationNotice, type StationOutcome } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'

  let { notice, computers, version, onclose }: { notice: StationNotice; computers: Computer[]; version: string; onclose: () => void } = $props()
  const f = (k: string, v = {}) => tx('link', `start.update.${k}`, v)
  type Row = { state: 'idle' | 'busy' | 'done' } | { state: 'asked'; device: string | null } | { state: 'failed'; text: string }
  let rows = $state<Record<string, Row>>({})
  const row = (id: string): Row => rows[id] ?? { state: 'idle' }
  const busy = $derived(notice.stations.some((s) => row(s.id).state === 'busy'))
  const done = $derived(notice.stations.every((s) => row(s.id).state === 'done'))
  /** Hors ligne : à faire plus tard, sur place. */
  const off = $derived(computers.filter((c) => c.online === false && c.account?.owner.kind !== 'organization' && !notice.stations.some((s) => s.id === c.id)))
  const of = (id: string) => computers.find((c) => c.id === id)

  onMount(() => {
    const stop = listen<StationOutcome>('station-outcome', (o) => {
      if (!notice.stations.some((s) => s.id === o.id)) return
      if (o.outcome === 'updated') rows[o.id] = { state: 'done' }
      else if (o.outcome === 'update_failed' || o.outcome === 'slow_back' || o.outcome === 'follow_refused') rows[o.id] = { state: 'failed', text: t(`station.${o.outcome}`) }
    })
    return () => void stop.then((x) => x())
  })
  async function one(id: string, force = false) {
    const s = notice.stations.find((x) => x.id === id)!
    rows[id] = { state: 'busy' }
    try {
      await invoke('station_update', { id, force })
    } catch (e) {
      const r = stationRefusal(e)
      rows[id] = r.kind === 'in_session' ? { state: 'asked', device: r.device } : { state: 'failed', text: stationRefusalText(r, s.version) ?? r.message }
    }
  }
  async function all() {
    for (const s of notice.stations) if (['idle', 'failed'].includes(row(s.id).state)) await one(s.id)
  }
  let open = $state(true)
  function leave() {
    if (!open) return
    open = false
    for (const s of notice.stations) if (!['busy', 'done'].includes(row(s.id).state)) invoke('station_later', { id: s.id, version: s.version }).catch(() => {})
    setTimeout(onclose, 380)
  }
</script>

<Surface {open} onclose={leave} place="dialog" labelledby="stations-t">
  <h2 id="stations-t">{f('yourStationsHaveAnUpdate')}</h2>
  <p>{f('kybernowLinkIsNowUpdate', { v: version })}</p>
  <ul>
    {#each notice.stations as s (s.id)}
      {@const r = row(s.id)}
      {@const c = of(s.id)}
      <li>
        <span class="vg"><Thumb picture={c?.preview ?? null} tint={tintOf(s.id)} off={false} /></span>
        <div><b>{c?.name ?? s.name}</b><small role="status">{r.state === 'failed' ? r.text : r.state === 'asked' ? (r.device ? f('isConnected', { appareil: r.device }) + '. ' : '') + f('theUpdateWillCutIts') : f('version', { v: s.version })}</small></div>
        {#if r.state === 'done'}<em><Dot state="on" />{f('upToDate')}</em>
        {:else if r.state === 'busy'}<em><Dot state="waiting" />{f('updating')}</em>
        {:else}<Button size="small" onclick={() => one(s.id, r.state === 'asked')}>{f(r.state === 'asked' ? 'updateAnyway' : 'update2')}</Button>{/if}
      </li>
    {/each}
    {#each off as c (c.id)}<li><span class="vg"><Thumb picture={c.preview} tint={tintOf(c.id)} off /></span><div><b>{c.name}</b><small>{f('offlineToDoLater')}</small></div></li>{/each}
  </ul>
  <div class="acts">
    {#if done}<Button kind="primary" size="large" onclick={leave}>{tx('link', 'start.common.close')}</Button>
    {:else}<Button kind="primary" size="large" disabled={busy} onclick={all}>{f('updateAll')}</Button><Button size="large" onclick={leave}>{tx('link', 'start.common.later')}</Button>{/if}
  </div>
</Surface>

<style>
  h2 {
    font-size: 26px;
  }
  p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  ul {
    margin-top: 20px;
    border-block: 1px solid var(--kn-line);
  }
  li {
    display: flex;
    align-items: center;
    gap: 20px;
    min-height: 74px;
    padding: 8px 0;
  }
  li + li {
    border-top: 1px solid var(--kn-line);
  }
  li > div {
    flex: 1;
    min-width: 0;
  }
  .vg,
  .vg :global(.vg) {
    display: block;
    width: 84px;
    height: 48px;
  }
  .vg :global(.thumb) {
    font-size: 26px;
  }
  b {
    display: block;
    font-weight: 620;
  }
  small {
    color: var(--kn-muted);
    font-size: 14.5px;
  }
  em {
    display: flex;
    align-items: center;
    gap: 9px;
    font-style: normal;
    font-weight: 550;
    padding-right: 6px;
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 26px;
  }
</style>
