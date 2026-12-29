<!--
  L'ordinateur ouvert depuis le relais, au nom d'un compte (docs/ouvrir-dans-le-navigateur.md), hors de l'image : ce que
  cette personne peut y faire, ou pourquoi la session est finie et comment rouvrir. Ni réglages de l'ordinateur, ni
  dernière image du bureau.
-->
<script lang="ts">
  import { Button, Dot } from '$cristal'
  import { hhmm } from '../lib/format'
  import { t } from '../lib/i18n/index.svelte'
  import ScreenAgain from './ScreenAgain.svelte'
  import type { ScreenEnd, ScreenInfo } from './screen.svelte'

  let {
    info,
    end,
    text = '',
    busy = false,
    onopen,
    onquit,
  }: {
    info: ScreenInfo | null
    /** La session est finie. */
    end: ScreenEnd | null
    /** Pourquoi elle est finie, ou ce qui n'a pas pu s'ouvrir. */
    text?: string
    busy?: boolean
    onopen: (what: 'desk' | 'watch' | 'join') => void
    onquit: () => void
  } = $props()

  const can = (right: string) => !!info?.rights.includes(right)
  const who = $derived(info?.occupant ?? null)
  /** Prêté : il ne s'ouvre pas d'ici, et ne se regarde pas non plus. La page le relit, et rend les boutons ensuite. */
  const lent = $derived(!!who?.lent)
  const note = $derived(lent ? 'lentText' : !can('session') && !can('view') && !info?.share_open ? 'noShare' : 'shared')
</script>

{#if end}
  <main class="col" role="status">
    <h1 class="ask">{t('session.start.ended')}</h1>
    <p class="kn-second">{text}</p>
    {#if end.code === 'left'}<p class="kn-second">{t('cristal.fromRelay.signOut')}</p>{/if}
    <div class="acts">
      <ScreenAgain {end} />
    </div>
  </main>
{:else if info}
  <nav class="corner"><Button kind="bare" onclick={onquit}>{t('cristal.fromRelay.quit')}</Button></nav>
  <main class="col">
    <p class="state">
      <Dot state={who ? 'waiting' : 'on'} />
      <b>{who ? (who.lent ? (who.until ? t('cristal.fromRelay.lentUntil', { name: who.name, time: hhmm(who.until) }) : t('cristal.fromRelay.lent', { name: who.name })) : t('cristal.fromRelay.busy', { name: who.name })) : t('cristal.fromRelay.free')}</b>
      {#if info.person}<span class="kn-second">{t('cristal.fromRelay.as', { person: info.person })}</span>{/if}
    </p>
    <h1>{(info.computer ?? t('web.app.thisComputer')).replace(/([._])/g, '$1\u200b')}</h1>
    {#if text}<p class="kn-error" role="alert">{text}</p>{:else}<p class="kn-second">{t(`cristal.fromRelay.${note}`)}</p>{/if}
    <div class="acts">
      {#if can('session') && !lent}<Button kind="primary" size="large" disabled={busy} onclick={() => onopen('desk')}>{t('cristal.fromRelay.open')}</Button>{/if}
      {#if lent}<!-- Rien à ouvrir. -->
      {:else if can('session') || can('view')}<Button kind={can('session') ? 'outline' : 'primary'} size="large" disabled={busy} onclick={() => onopen('watch')}>{t('cristal.fromRelay.watch')}</Button>
      {:else if can('share')}<Button kind="primary" size="large" disabled={busy || !info.share_open} onclick={() => onopen('join')}>{t('cristal.fromRelay.join')}</Button>{/if}
    </div>
  </main>
{/if}
