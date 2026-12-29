<!-- Sous l'état de l'ordinateur : son écran, la session en détail ou la dernière, et le partage. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Dot, Icon } from '$cristal'
  import { api } from '../lib/api'
  import { ago, duration, mode, ms, when } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import { isLent } from '../lib/lend'
  import { poll } from '../lib/poll'
  import { app } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import { endSession, session } from './live.svelte'
  import { href } from './nav.svelte'
  import { a } from './text'

  const live = $derived(app.status?.activity.live ?? null)
  const last = $derived(app.status?.activity.last ?? null)
  let asking = $state(false)
  let cutButton: HTMLButtonElement | null = $state(null)
  let picture = $state<{ url: string; at: number } | null>(null)
  let failed = $state(false)
  /** Un écran ou un son virtuel sert, sans appareil connu en session : un client qui ne se présente pas. */
  let used = $state(false)
  const other = $derived(used && !live && !isLent(app.status?.lend) && app.status?.share?.origin !== 'local')

  async function look() {
    try {
      const res = await fetch(api.previewUrl(1600, Date.now()), { credentials: 'same-origin' })
      if (!res.ok) throw new Error()
      const at = Date.parse(res.headers.get('x-captured-at') ?? '') / 1000 || Date.now() / 1000
      const url = URL.createObjectURL(await res.blob())
      if (picture) URL.revokeObjectURL(picture.url)
      picture = { url, at }
      failed = false
    } catch {
      failed = !picture
    }
  }
  $effect(() =>
    untrack(() => {
      const stops = [
        poll(look, 60_000),
        poll(async () => {
          const [d, s] = await Promise.all([api.display(), api.audio()])
          used = (!!d.session && d.session.origin !== 'test') || !!s.session
        }, 8000),
      ]
      return () => {
        for (const stop of stops) stop()
        if (picture) URL.revokeObjectURL(picture.url)
      }
    }),
  )
  const line = $derived.by(() => {
    if (live) {
      const screens = live.screens?.length ?? 0
      return [t('overview.since', { duration: duration(session.now - live.started_at) }), screens > 1 ? t('overview.screens', { count: screens }) : live.mode && mode(live.mode), live.profile && t('overview.profile', { profile: live.profile }), live.latency_ms && `${t('overview.medianLatency')} ${ms(live.latency_ms)}`].filter(Boolean).join(' · ')
    }
    if (other) return t('overview.otherTitle')
    return last ? t('overview.lastSession', { name: last.name, when: when(last.ended_at), duration: duration(last.ended_at - last.started_at) }) : ''
  })
</script>

<section class="a-ecran">
  <h2>{t('cristal.screen.title')}</h2>
  <!-- La place de l'image est gardée tant qu'on l'attend : rien ne glisse sous le pointeur quand elle arrive. -->
  {#if picture}<img src={picture.url} alt={t('cristal.screen.alt')} />{:else if !failed}<div class="a-vide"></div>{/if}
  <p class="kn-second">{#if live || other}<Dot />{/if}{[line, picture ? t('overview.previewAgo', { ago: ago(picture.at) }) : failed ? t('overview.previewUnavailable') : ''].filter(Boolean).join(' · ')}</p>
  {#if other}
    <Button size="small" bind:el={cutButton} disabled={session.ending} aria-expanded={asking} onclick={() => (asking = true)}>{t('overview.cutConnection')}</Button>
    <Confirm open={asking} text={t('overview.confirmCut')} yes={t('overview.cutConnection')} onyes={() => ((asking = false), endSession())} oncancel={() => (asking = false)} back={() => cutButton} />
  {/if}
  <ul class="w-liste nav">
    {#if app.status?.share_enabled !== undefined}<li><a href={href('partage')}><Icon name="partage" /><span><b>{t('cristal.share.title')}</b><small>{t('cristal.screen.share')}</small></span><Icon name="suite" /></a></li>{/if}
    <li><a href={href('acces/pret/maintenant')}><Icon name="lend" /><span><b>{t('lend.admin.lendNow')}</b><small>{t('lend.startHelp')}</small></span><Icon name="suite" /></a></li>
    <li><a href={href('evenements')}><Icon name="horloge" /><span><b>{a('eventList.allEvents')}</b><small>{a('eventList.connectionsAndChangesOverThe')}</small></span><Icon name="suite" /></a></li>
  </ul>
</section>
