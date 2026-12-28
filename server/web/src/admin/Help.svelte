<!-- Pour comprendre ce qui ne marche pas : redémarrer, rallumer les écrans, revenir en arrière, le journal ; puis tout le reste d'Admin. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Dot, Expand, Icon, type IconName } from '$cristal'
  import { api } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { app, errorText, notify, refreshStatus } from '../lib/store.svelte'
  import { computer, readComputer } from './computer.svelte'
  import Confirm from './Confirm.svelte'
  import { data, watch } from './data.svelte'
  import { href } from './nav.svelte'
  import Scheme from './Scheme.svelte'
  import { start, station, type Task } from './station.svelte'
  import { a } from './text'

  watch(['update'], 60_000)
  onMount(() => poll(readComputer, 30_000))
  let displays = $state<'' | 'busy' | 'done'>('')
  /** « Revenir » se confirme : on dit à quelle version. */
  let back = $state(false)

  async function light() {
    displays = 'busy'
    try {
      await api.displayStop()
      displays = 'done'
      notify('ok', t('imageSound.toast.displaysBack'))
    } catch (e) {
      displays = ''
      notify('error', errorText(e))
    }
  }
  let serviceBusy = $state(false)
  let stopping = $state(false)
  async function service(action: 'start' | 'stop') {
    serviceBusy = true
    stopping = false
    try {
      await api.service(action)
      notify('ok', t(action === 'stop' ? 'system.server.stopped' : 'system.server.started'))
      await refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      serviceBusy = false
    }
  }
  const stateOf = (k: Task) => (station.running === k ? 'busy' : station.done === k ? 'done' : '')
  const pads = $derived(computer.now?.pads)
  let padsAsk = $state(false)

  const MORE: { path: string; icon: IconName; title: string; text: string }[] = $derived([
    { path: 'depannage/image', icon: 'ecran', title: a('advanced.pictureAndSound'), text: t('cristal.help.image') },
    { path: 'depannage/videos', icon: 'recordings', title: t('app.spaces.recordings'), text: t('cristal.help.videos') },
    { path: 'depannage/ordinateur', icon: 'update', title: t('cristal.help.stationTitle'), text: t('cristal.help.station') },
    { path: 'depannage/avance', icon: 'reglages', title: a('advanced.advancedSettings'), text: a('advanced.theDefaultValuesAreAlmost') },
    { path: 'evenements', icon: 'horloge', title: a('eventList.allEvents'), text: a('eventList.connectionsAndChangesOverThe') },
  ])
</script>

{#snippet busyState(s: string)}{#if s === 'busy'}<span class="o-etat" role="status"><Dot state="waiting" />{t('cristal.help.restarting')}</span>{:else}<span class="o-etat" role="status"><Dot />{a('home.status.good.label')}</span>{/if}{/snippet}

<div class="a-int">
  <header class="a-tit"><div><h1>{a('help.title')}</h1><p class="kn-second">{a('help.text')}</p></div></header>
  <div class="a-cols haut">
    <ul class="a-rang haut etroit">
      <li>
        <div class="o-sch"><Scheme name="restart" /></div>
        <div>
          <b>{a('help.restart.label')}</b><small class="kn-second">{a('help.restart.help')}</small>
          <Confirm open={station.asking?.task === 'restart'} text={station.asking?.text ?? ''} yes={a('features.aide.restart')} onyes={() => start('restart', true)} oncancel={() => (station.asking = null)} />
        </div>
        {#if stateOf('restart')}{@render busyState(stateOf('restart'))}{:else}<Button size="small" disabled={!!station.running} onclick={() => start('restart')}>{a('features.aide.restart')}<span class="kn-sr"> : {a('help.restart.label')}</span></Button>{/if}
      </li>
      <li>
        <div class="o-sch"><Scheme name="displays" /></div>
        <div><b>{a('help.displays.label')}</b><small class="kn-second">{a('help.displays.help')}</small></div>
        <Button size="small" disabled={displays === 'busy' || !!station.running} onclick={light}>{a('features.aide.displays')}<span class="kn-sr"> : {a('help.displays.label')}</span></Button>
      </li>
      {#if data.update?.rollback}
        {@const version = data.update.rollback}
        <li>
          <div class="o-sch"><Scheme name="rollback" /></div>
          <div>
            <b>{a('help.rollback.label')}</b><small class="kn-second">{a('help.rollback.help')}</small>
            <Confirm open={back || station.asking?.task === 'rollback'} text={station.asking?.task === 'rollback' ? station.asking.text : t('system.update.confirmRollback', { version })} yes={a('features.aide.rollback')} onyes={() => (station.asking ? start('rollback', true) : ((back = false), start('rollback')))} oncancel={() => ((back = false), (station.asking = null))} />
          </div>
          {#if stateOf('rollback')}{@render busyState(stateOf('rollback'))}{:else}<Button size="small" disabled={!!station.running} onclick={() => (back = true)}>{a('features.aide.rollback')}<span class="kn-sr"> : {a('help.rollback.label')}</span></Button>{/if}
        </li>
      {/if}
      <li>
        <div class="o-sch"><Scheme name="log" /></div>
        <div><b>{a('help.log.label')}</b><small class="kn-second">{a('help.log.help')}</small></div>
        <Button size="small" icon="telecharger" href={href('depannage/journal')}>{a('features.aide.log')}</Button>
      </li>
    </ul>

    {#if pads}
      <section class="kn-slab a-cote a-pad">
        <h2>{a('features.pads.titre')}</h2>
        <div class="a-pe">
          <p class="o-etat" role="status"><Dot state={pads.driver === 'installing' ? 'waiting' : 'on'} />{a(`features.pads.${{ dualsense: 'neuf', installing: 'cours', legacy: 'vieux' }[pads.driver]}`)}</p>
          <p>{a(pads.driver === 'dualsense' ? 'features.pads.neufA' : 'features.pads.vieuxA')}</p>
          {#if pads.driver === 'dualsense'}<ul class="a-oks">{#each [0, 1, 2] as i (i)}<li><Icon name="ok" />{a(`features.pads.marche.${i}`)}</li>{/each}</ul>{/if}
        </div>
        <Confirm class="a-ask" open={padsAsk} text={a('features.pads.demande')} yes={a('features.pads.oui')} size="normal" onyes={() => ((padsAsk = false), pads.set?.('legacy'))} oncancel={() => (padsAsk = false)} />
        {#if !padsAsk && pads.driver !== 'installing'}
          <div class="a-ret"><Button size="small" onclick={() => (pads.driver === 'dualsense' ? (padsAsk = true) : pads.set?.('dualsense'))}>{a(pads.driver === 'dualsense' ? 'features.pads.revenir' : 'features.pads.installer')}</Button></div>
        {/if}
        <div class="a-tri"><b>{a('features.pads.triche')}</b><p class="kn-second">{a('features.pads.tricheA')}</p></div>
      </section>
    {/if}
  </div>

  <div class="a-suite">
    <section>
      <h2>{t('cristal.help.more')}</h2>
      <ul class="w-liste nav">
        {#each MORE as m (m.path)}<li><a href={href(m.path)}><Icon name={m.icon} /><span><b>{m.title}</b><small>{m.text}</small></span><Icon name="suite" /></a></li>{/each}
      </ul>
    </section>
    <section>
      <h2>{t('system.server.title')}</h2>
      <ul class="w-liste reg">
        <li>
          <div>
            <b>{t(app.status?.service.state === 'stopped' ? 'system.server.stoppedState' : 'system.server.running')}</b><small>{t('cristal.help.stopText')}</small>
            <Expand open={stopping}><div class="w-dem"><p>{t('system.server.confirmStop')}</p><div class="act"><Button size="small" disabled={serviceBusy} onclick={() => service('stop')}>{t('system.server.stop')}</Button><Button size="small" kind="bare" onclick={() => (stopping = false)}>{a('common.cancel')}</Button></div></div></Expand>
          </div>
          {#if app.status?.service.state === 'stopped'}<Button size="small" disabled={serviceBusy} onclick={() => service('start')}>{t('system.server.start')}</Button>
          {:else if !stopping}<Button size="small" disabled={serviceBusy || !!station.running} onclick={() => (stopping = true)}>{t('system.server.stop')}</Button>{/if}
        </li>
      </ul>
    </section>
  </div>
</div>
