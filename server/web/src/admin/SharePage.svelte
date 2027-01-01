<!-- Montrer un écran de l'ordinateur à quelqu'un (docs/kybernow-share.md) : le code, le lien, les demandes et les invités. -->
<script lang="ts">
  import { Button, CodeTiles, Dot, Icon, Toggle, type IconName } from '$cristal'
  import { api, joinedGuests, localShare, shareRequests, type LocalDisplay, type ShareGuest, type ShareRole, type ShareView } from '../lib/api'
  import { copyText, imageQuality, screenLine, sinceText } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import { app, errorText, notify, refreshStatus, setShare } from '../lib/store.svelte'
  import { session } from './live.svelte'
  import { places } from './places'
  import Qr from './Qr.svelte'
  import { relayed } from './relayed.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  const share = $derived(app.status?.share ?? null)
  const live = $derived(app.status?.activity.live ?? null)
  const reason = $derived(app.status?.share_enabled === false ? t('cristal.share.off') : live && !share ? t('share.inSession', { name: live.name }) : '')
  const guests = $derived(joinedGuests(share))
  const queue = places<ShareGuest>(() => 0)
  const requests = $derived(queue.of(shareRequests(share)))
  const relay = relayed(() => share)
  let displays = $state<LocalDisplay[] | null>(null)
  let busy = $state(false)
  $effect(() => {
    if (!share && !reason) api.displays().then((d) => (displays = d), (e) => notify('error', errorText(e)))
  })

  async function run(call: () => Promise<unknown>, done?: string) {
    busy = true
    try {
      const v = (await call()) as ShareView | { open: false } | null
      setShare(v && 'code' in v ? v : null)
      if (done) notify('ok', done)
    } catch (e) {
      notify('error', errorText(e))
      refreshStatus()
    } finally {
      busy = false
    }
  }
  let copied = $state(false)
  async function copy() {
    if (!share || !(await copyText(share.web))) return notify('error', t('share.copyFailed'))
    copied = true
    setTimeout(() => (copied = false), 2400)
  }
  const appIcon = (x: string): IconName => (['ios', 'android'].includes(x) ? 'phone' : ['tvos', 'webos'].includes(x) ? 'tv' : x === 'web' ? 'navigateur' : 'laptop')
  const appName = (x: string) => {
    const n = t(`share.apps.${x}`)
    return n.startsWith('share.') ? x : n
  }
  /** Deux droits indépendants : les manettes, le clavier et la souris. */
  function moves(g: ShareGuest): { label: string; role: ShareRole }[] {
    const pads = g.role.startsWith('player')
    const keys = g.role.includes('kbm')
    const role = (p: boolean, k: boolean): ShareRole => (p ? (k ? 'player_kbm' : 'player') : k ? 'kbm' : 'spectator')
    return [
      { label: t(pads ? 'share.takePads' : 'share.givePads'), role: role(!pads, keys) },
      { label: t(keys ? 'share.takeKbm' : 'share.giveKbm'), role: role(pads, !keys) },
    ]
  }
</script>

<div class="w-corps">
  <Title title={t('cristal.share.title')} text={t('share.startHelp')} />
  <div class="w-col">
    {#if !share}
      {#if reason}<p class="w-note">{reason}</p>
      {:else if displays && !displays.length}<p class="w-note">{t('cristal.share.none')}</p>
      {:else if displays}
        <h2>{t('share.choose')}</h2>
        <ul class="w-liste">{#each displays as d (d.id)}<li><Icon name="ecran" /><div><b>{d.label}</b><small>{d.width} × {d.height}</small></div><Button size="small" disabled={busy} onclick={() => run(() => api.shareOpen(d.id))}>{t('cristal.share.show')}<span class="kn-sr"> {d.label}</span></Button></li>{/each}</ul>
      {/if}
    {:else}
      <section class="kn-slab w-secu libre">
        <p class="o-etat"><Dot />{share.origin === 'local' ? screenLine(share.display) : t('share.openedBy', { name: share.host })}</p>
        {#if share.watch}<p>{t('share.watchFor', { name: share.watch })}</p>
        {:else}
          <CodeTiles code="{share.code.slice(0, 3)} {share.code.slice(3)}" />
          {#if relay.now !== 'waiting'}<Qr text={share.link} label={t('share.qrLabel')} />{/if}
          <p class="kn-second">{relay.now === 'waiting' ? t('share.relayPreparing') : relay.now === 'joined' ? t('share.helpRelay') : `${t('share.help')}${relay.now === 'unreachable' ? ` ${t('share.relayUnreachable')}` : ''}`}</p>
        {/if}
        <div class="act">
          {#if !share.watch}<Button kind="primary" icon="lien" disabled={relay.now === 'waiting'} onclick={copy}>{a(copied ? 'common.linkCopied' : 'common.copyTheLink')}</Button><Button disabled={busy} onclick={() => run(localShare.code)}>{t('share.newCode')}</Button>{/if}
          <Button disabled={busy} onclick={() => run(localShare.stop, t('share.stopped'))}>{t('share.stop')}</Button>
        </div>
      </section>
      {#if requests.length}
        <h2>{t('share.requests')}</h2>
        <ul class="w-liste">
          {#each requests as g (g.id)}
            <li><Icon name={appIcon(g.app)} /><div><b>{t('share.asks', { name: g.name })}</b><small>{appName(g.app)} · {t('share.away')}</small></div><Button size="small" disabled={busy} onclick={() => queue.steady() && run(() => localShare.accept(g.id))}>{t('share.accept')}</Button><Button size="small" kind="bare" disabled={busy} onclick={() => queue.steady() && run(() => localShare.refuse(g.id))}>{t('share.refuse')}</Button></li>
          {/each}
        </ul>
      {/if}
      <h2>{t('share.people')}</h2>
      {#if guests.length}
        <ul class="w-liste">
          {#each guests as g (g.id)}
            <li>
              <Icon name={appIcon(g.app)} />
              <div>
                <b>{t(`share.role.${g.role}`, { name: g.name })}</b>
                <small>{[appName(g.app), g.via === 'relay' && t('share.away'), g.image?.follows_host === false && imageQuality(g.image), t('share.since', { duration: sinceText(session.now - g.since) })].filter(Boolean).join(' · ')}</small>
                <div class="act">{#each moves(g) as m (m.role)}<Button size="small" disabled={busy} onclick={() => run(() => localShare.role(g.id, m.role))}>{m.label}</Button>{/each}<Button size="small" kind="bare" disabled={busy} onclick={() => run(() => localShare.remove(g.id))}>{t('share.remove')}<span class="kn-sr"> {g.name}</span></Button></div>
              </div>
            </li>
          {/each}
        </ul>
        {#if guests.length >= 4}<p class="w-aide">{t('share.limit')}</p>{/if}
      {:else}<p class="w-aide">{t('share.nobody')}</p>{/if}
      {#if !share.watch && share.guests_speak !== undefined}
        <ul class="w-liste"><li><Icon name="micro" /><div><b>{t('share.speak')}</b><small>{t('share.speakHelp')}</small></div><Toggle label={t('share.speak')} on={!!share.guests_speak} disabled={busy} onchange={(v) => run(() => localShare.speak!(v))} /></li></ul>
      {/if}
    {/if}
  </div>
</div>
