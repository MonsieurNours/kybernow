<!--
  L'ordinateur ouvert depuis le relais, au nom d'un compte (docs/ouvrir-dans-le-navigateur.md), hors de l'image : ce que
  cette personne peut y faire, ou pourquoi la session est finie et comment rouvrir. Ni réglages de l'ordinateur, ni
  dernière image du bureau.
-->
<script lang="ts">
  import { Button, Dot } from '$cristal'
  import { hhmm } from '../lib/format'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { canReopen, START, type ScreenEnd, type ScreenInfo } from './screen.svelte'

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
</script>

{#if end}
  <main class="col" role="status">
    <h1 class="ask">{t('session.start.ended')}</h1>
    <p class="kn-second">{text}</p>
    <div class="acts">
      {#if canReopen(end.code)}<Button kind="primary" size="large" href={`${START}?lang=${i18n.lang}`}>{t('cristal.fromRelay.useKey')}</Button>{/if}
      {#if end.again}<Button size="large" href={end.again} rel="noreferrer">{t('cristal.fromRelay.computers')}</Button>{/if}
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
    {#if text}<p class="kn-error" role="alert">{text}</p>{:else}<p class="kn-second">{t('cristal.fromRelay.nothingKept')}</p>{/if}
    <div class="acts">
      {#if can('session')}<Button kind="primary" size="large" disabled={busy || !!who?.lent} onclick={() => onopen('desk')}>{t('cristal.fromRelay.open')}</Button>{/if}
      {#if can('session') || can('view')}<Button kind={can('session') ? 'outline' : 'primary'} size="large" disabled={busy} onclick={() => onopen('watch')}>{t('cristal.fromRelay.watch')}</Button>
      {:else if can('share')}<Button kind="primary" size="large" disabled={busy || !info.share_open} onclick={() => onopen('join')}>{t('cristal.fromRelay.join')}</Button>{/if}
    </div>
    {#if !can('session') && !can('view') && !info.share_open}<p class="kn-second">{t('cristal.fromRelay.noShare')}</p>{/if}
  </main>
{/if}
