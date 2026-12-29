<!--
  La connexion et la fin, à côté du bloc (docs/link-ui.md, « Connexion ») : les trois étapes, toujours visibles
  (« La Station redémarre… » au dernier recours) ; un ami qui attend l'accord de l'hôte ; puis, à la fin, la raison, les
  « Détails : » du moteur à recopier, et de quoi repartir : « Se reconnecter » ou « Revenir à l'accueil » (hôte),
  « Rejoindre » de nouveau (invité), « Revenir » ou « Fermer » (ami).
-->
<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Dot } from '$cristal'
  import { StepList, Steps, type Stage } from '$cristal/steps'
  import { t } from '../lib/i18n/index.svelte'
  import { step } from './dive.svelte'
  import type { LiveSession } from './livesession.svelte'
  import { tName } from './names'

  let { s }: { s: LiveSession } = $props()

  const borrowing = $derived(s.borrowing)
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
    <h1 class="ask">{s.wasLive || borrowing?.over ? t('session.start.ended') : t('session.start.failed')}</h1>
    <p class="kn-second">{s.error}</p>
    {#if s.errorDetail}<p class="kn-second">{t('session.error.details')}{' '}<code>{s.errorDetail}</code></p>{/if}
    {#if borrowing && !borrowing.over}<p class="kn-second">{t('lend.friend.comeBackHint')}</p>{/if}
    <div class="acts">
      {#if s.guest}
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
