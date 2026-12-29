<!--
  La connexion et la fin, à côté du bloc (docs/link-ui.md, « Connexion ») : les trois étapes, toujours visibles
  (« La Station redémarre… » au dernier recours) ; un ami qui attend l'accord de l'hôte ; puis, à la fin, la raison, les
  « Détails : » du moteur à recopier, et de quoi repartir : « Se reconnecter » ou « Revenir à l'accueil » (hôte),
  « Rejoindre » de nouveau (invité), « Revenir » ou « Fermer » (ami), la clé de nouveau (venu du relais avec son compte).
-->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Dot } from '$cristal'
  import { StepList, Steps, type Stage } from '$cristal/steps'
  import { hhmm } from '../lib/format'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import { step } from './dive.svelte'
  import type { LiveSession } from './livesession.svelte'
  import { tName } from './names'
  import { canReopen, START } from './screen.svelte'

  let { s }: { s: LiveSession } = $props()

  const borrowing = $derived(s.borrowing)
  const screen = $derived(s.screen)
  /** Quelqu'un se sert de l'ordinateur qu'on ouvre depuis le relais. */
  const who = $derived(screen?.occupant ?? null)
  /** Titre de l'écran de connexion d'un ami : « Ordinateur de {hôte} ». */
  const title = $derived(borrowing ? borrowing.startTitle : s.title)
  /** Une liste d'étapes par connexion : « Se reconnecter » en demande une neuve. */
  const steps = $derived.by(() => (void s.attempt, new Steps('computer', matchMedia('(prefers-reduced-motion: reduce)').matches)))
  let wake: () => void = () => {}
  const stage = $derived<Stage>(s.phase === 'restarting' ? 'restarting' : s.phase === 'connecting' ? (s.connectStep === 'kyber' ? 'connecting' : 'first_images') : 'preparing')
  $effect(() => {
    if (s.phase === 'live') steps.picture()
    else if (s.phase !== 'ended' && s.phase !== 'waiting') steps.at(stage)
    untrack(() => wake())
  })
</script>

{#if s.phase === 'ended'}
  <main class="col steps-col" role="status">
    <h1 class="ask">{s.wasLive || borrowing?.over || screen?.over ? t('session.start.ended') : t('session.start.failed')}</h1>
    <p class="kn-second">{s.error}</p>
    {#if s.errorDetail}<p class="kn-second">{t('session.error.details')}{' '}<code>{s.errorDetail}</code></p>{/if}
    {#if borrowing && !borrowing.over}<p class="kn-second">{t('lend.friend.comeBackHint')}</p>{/if}
    <div class="acts">
      {#if screen?.over}
        <!-- La session du compte est finie : la clé de nouveau, si elle peut encore ouvrir ; sinon « Vos ordinateurs ». -->
        {#if canReopen(screen.over.code)}<Button kind="primary" size="large" href={`${START}?lang=${i18n.lang}`}>{t('cristal.fromRelay.useKey')}</Button>{/if}
        {#if screen.over.again}<Button size="large" href={screen.over.again} rel="noreferrer">{t('cristal.fromRelay.computers')}</Button>{/if}
      {:else if screen}
        {#if !s.guest}<Button kind="primary" size="large" onclick={() => s.reconnect()}>{t('session.start.reconnect')}</Button>{/if}
        <Button kind={s.guest ? 'primary' : 'outline'} size="large" onclick={() => s.quit()}>{t('session.start.home')}</Button>
      {:else if s.guest}
        <!-- Un invité sorti du partage ne le reprend pas : il rejoint de nouveau avec un code. -->
        <Button kind="primary" size="large" onclick={() => s.quit()}>{t('share.join.button')}</Button>
      {:else if borrowing}
        <!-- Un ami : « Revenir » au même prêt tant qu'il n'est pas fini (15 min), ou « Fermer ». -->
        {#if !borrowing.over}<Button kind="primary" size="large" onclick={() => borrowing.comeBack()}>{t('lend.friend.comeBack')}</Button>{/if}
        <Button kind={borrowing.over ? 'primary' : 'outline'} size="large" onclick={() => s.quit()}>{t('lend.close')}</Button>
      {:else}
        <Button kind="primary" size="large" onclick={() => s.reconnect()}>{t(s.idle.ended ? 'session.idle.comeBack' : 'session.start.reconnect')}</Button>
        <Button size="large" onclick={() => s.quit()}>{t('session.start.home')}</Button>
      {/if}
    </div>
  </main>
{:else if s.phase === 'waiting' && screen && who}
  <!-- Quelqu'un s'en sert : son nom, et l'accord avant de le couper. Un prêt ne se coupe pas d'ici. -->
  <main class="col steps-col" role="status">
    <p class="state"><Dot state="waiting" /><b>{s.hostname}</b></p>
    <h1 class="ask">{who.lent ? (who.until ? t('cristal.fromRelay.lentUntil', { name: who.name, time: hhmm(who.until) }) : t('cristal.fromRelay.lent', { name: who.name })) : t('cristal.fromRelay.busy', { name: who.name })}</h1>
    <p class="kn-second">{who.lent ? t('cristal.fromRelay.lentText') : t('cristal.fromRelay.busyText', { name: who.name })}</p>
    <div class="acts">
      {#if !who.lent}<Button size="large" onclick={() => screen.replace()}>{t('cristal.fromRelay.openAnyway')}</Button>{/if}
      {#if screen.canWatch}<Button size="large" onclick={() => screen.watchInstead()}>{t('cristal.fromRelay.watch')}</Button>{/if}
      <Button kind="bare" size="large" onclick={() => s.quit()}>{t('session.start.cancel')}</Button>
    </div>
  </main>
{:else if s.phase === 'waiting' && borrowing}
  <!-- Un ami attend l'accord de l'hôte (ordinateur utilisé). -->
  <main class="col steps-col" role="status">
    <h1 class="ask">{title}</h1>
    <p class="state"><Dot state="waiting" /><b>{borrowing.host ? tName('lend.friend.waiting', 'host', borrowing.host) : t('share.join.waiting')}</b></p>
    <div class="acts"><Button onclick={() => borrowing.cancel()}>{t('share.cancel')}</Button></div>
  </main>
{:else}
  <main class="col steps-col">
    <b class="name">{title}</b>
    {#key steps}<StepList {steps} first={borrowing ? t('lend.steps.preparing') : undefined} onstep={step} onwake={(f) => (wake = f)} />{/key}
    <Button onclick={() => (borrowing ? borrowing.cancel() : s.quit())}>{t('session.start.cancel')}</Button>
  </main>
{/if}
