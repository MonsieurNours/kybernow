<!--
  La mise à jour de la Station de l'ordinateur choisi (docs/link-ui.md, « Mise à jour des Stations ») : proposée,
  en cours, confirmée quand un appareil est en session, en échec, en place. Le cœur dit quoi montrer (`offer`).
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import type { Computer, StationOutcome } from '../lib/api'
  import { invoke, listen, stationRefusal, stationRefusalText } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Band, { type BandAction } from './Band.svelte'

  let { computer }: { computer: Computer } = $props()

  const u = (key: string, v = {}) => tx('link', `start.update.${key}`, v)
  const banner = $derived(computer.offer?.banner ?? { kind: 'none' as const })
  /** La version proposée, gardée pour « Réessayer » et « Plus tard » après un échec. */
  let version = $state('')
  $effect(() => {
    if ('version' in banner) version = banner.version
  })
  let calling = $state(false)
  let confirm = $state<{ device: string | null } | null>(null)
  let failure = $state<string | null>(null)
  let done = $state<string | null>(null)
  const installing = $derived(calling || computer.station_pending === 'update' || banner.kind === 'installing')

  onMount(() => {
    let timer: ReturnType<typeof setTimeout> | undefined
    const off = listen<StationOutcome>('station-outcome', (o) => {
      if (o.id !== computer.id) return
      if (o.outcome === 'updated') {
        failure = null
        done = o.version ?? version
        clearTimeout(timer)
        timer = setTimeout(() => (done = null), 6000)
      } else if (o.outcome === 'update_failed') failure = u('stillWorksWithThePrevious', { n: computer.name })
      else if (o.outcome === 'slow_back' || o.outcome === 'follow_refused') failure = t(`station.${o.outcome}`)
    })
    return () => {
      clearTimeout(timer)
      off.then((f) => f())
    }
  })

  async function update(force = false) {
    confirm = null
    failure = null
    calling = true
    try {
      await invoke('station_update', { id: computer.id, force })
    } catch (e) {
      const r = stationRefusal(e)
      if (r.kind === 'in_session') confirm = { device: r.device }
      else failure = stationRefusalText(r, version)
    } finally {
      calling = false
    }
  }

  function later() {
    confirm = null
    failure = null
    if (version) invoke('station_later', { id: computer.id, version }).catch(() => {})
  }

  /** Gardée le temps de sa fermeture. */
  let connected = $state('')
  $effect(() => {
    if (confirm) connected = confirm.device ? u('isConnected', { appareil: confirm.device }) : t('station.in_session_anonymous')
  })
  const wait: BandAction = $derived({ label: tx('link', 'start.common.later'), run: later })
</script>

{#if done}
  <Band icon="ok" title={u('kybernowStationIsInPlace', { v: done })} />
{:else if installing}
  <Band icon="update" state="busy" title={u('updatingTheStation')} text={u('willBeBackInAbout', { n: computer.name })} />
{:else if failure}
  <Band icon="non" state="failed" title={u('theUpdateDidntGoThrough')} text={failure} actions={[{ label: tx('link', 'start.common.tryAgain'), run: () => update(), main: true }, { label: u('openAdmin'), run: () => invoke('open_admin', { id: computer.id }).catch(() => {}) }]} />
{:else if banner.kind === 'update'}
  <Band icon="arrow" title={u('kybernowStationIsAvailable', { v: banner.version })} text={computer.offer?.away_text ?? u('aboutAMinute')} actions={[{ label: u('update2'), run: () => update(), main: true }, wait]} />
{:else if banner.kind === 'setup'}
  <Band icon="arrow" title={u('kybernowStationIsAvailable', { v: banner.version })} text={u('itInstallsOnTheComputer')} actions={[wait]} />
{:else if banner.kind === 'away'}
  <Band icon="arrow" title={u('kybernowStationIsAvailable', { v: banner.version })} text={u('itCantBeInstalledWhile')} actions={[wait]} />
{/if}

<Surface open={!!confirm} onclose={() => (confirm = null)} role="alertdialog" place="dialog" from={() => document.querySelector('.band button')} class="station-ask" labelledby="station-ask-t">
  <h2 id="station-ask-t">{connected}</h2>
  <p>{u('theUpdateWillCutIts')}</p>
  <div class="acts"><Button kind="primary" size="large" onclick={() => update(true)}>{u('updateAnyway')}</Button><Button size="large" onclick={() => (confirm = null)}>{tx('link', 'connection.cancel')}</Button></div>
</Surface>

<style>
  h2 {
    font-size: 26px;
  }
  h2 + p {
    margin-top: 10px;
    color: var(--kn-text-second);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 26px;
  }
</style>
