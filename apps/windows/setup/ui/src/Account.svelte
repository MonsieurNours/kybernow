<!--
  « Vous avez un compte KyberNow ? », pendant que les fichiers se posent. La page du relais s'ouvre dans cette fenêtre
  (l'installateur pose sa vue sur le cadre) ; connecté, l'app démarre connectée.
-->
<script lang="ts">
  import { Button, Dot, Field, Icon, Surface } from '$cristal'
  import { native, send } from './bridge'
  import { app, DEFAULT_RELAY, next } from './state.svelte'
  import { s, t } from './texts'

  const a = app.account
  let frame: HTMLDivElement | undefined = $state()
  let from: HTMLButtonElement | null = $state(null)
  let relay = $state(false)
  let address = $state('')
  let timer: ReturnType<typeof setTimeout> | undefined
  const answer = $derived(app.relayAnswer && app.relayAnswer.input === address.trim() ? app.relayAnswer : null)

  function open(signup: boolean) {
    a.signup = signup
    a.phase = 'page'
  }
  function back() {
    send({ cmd: 'accountViewHide' })
    a.phase = 'choose'
  }
  // L'adresse est essayée pendant la frappe.
  $effect(() => {
    const wanted = address.trim()
    clearTimeout(timer)
    if (relay && wanted) timer = setTimeout(() => send({ cmd: 'relayProbe', address: wanted }), 450)
  })
  function use(e: SubmitEvent) {
    e.preventDefault()
    if (!answer?.ok || !answer.accounts) return
    a.relay = answer.address
    relay = false
  }

  // La vue de l'installateur suit le cadre de la page du relais.
  $effect(() => {
    if (!frame || a.phase !== 'page' || !native) return
    const el = frame
    const signup = a.signup
    const place = () => {
      const r = el.getBoundingClientRect()
      send({ cmd: 'accountView', relay: a.relay, signup, x: r.left, y: r.top, width: r.width, height: r.height })
    }
    const first = setTimeout(place, 480)
    const seen = new ResizeObserver(place)
    seen.observe(el)
    return () => {
      clearTimeout(first)
      seen.disconnect()
    }
  })
  const bad = $derived(answer && !answer.ok ? t(answer.error === 'bad_address' ? 'relay.bad' : 'relay.unreachable') : null)
</script>

{#if a.phase === 'page'}
  <div class="page">
    <div class="over"><Button kind="bare" size="small" icon="retour" onclick={back}>{t('back')}</Button><span>{a.relay}</span>{#if a.signup}<Button kind="bare" size="small" onclick={() => (a.signup = false)}>{t('created')}</Button>{/if}</div>
    <div class="frame" bind:this={frame}></div>
  </div>
{:else}
  <h1 tabindex="-1">{a.phase === 'failed' ? t('account_failed.title') : s('account.doYouHaveAKybernow')}</h1>
  <p class="lead">{a.phase === 'failed' && a.cancelled ? t('account_failed.cancelled') : s('account.connectItAndYourComputers')}</p>
  <div class="rows">
    <section>
      {#if a.phase === 'done'}<p class="wait"><Dot /> <b>{s('account.sAccountIsConnected', { personne: a.person })}</b></p>
      {:else}
        <div class="acts"><Button kind="primary" size="large" onclick={() => open(false)}>{s('account.connectAnAccount')}</Button><Button kind="bare" onclick={() => open(true)}>{s('account.createAnAccount')}</Button></div>
      {/if}
      <small class="kn-second">{s('account.youTypeYourPasswordOn', { relais: a.relay.split('#')[0] })}</small>
      <button type="button" class="link" bind:this={from} onclick={() => (relay = true)}><span>{s('account.useAnotherRelay')}</span></button>
    </section>
    <section class="single"><button type="button" class="other" onclick={next}><span><b>{s('account.continueWithoutAnAccount')}</b><small>{s('account.youllFindTheComputersOn')}</small></span><Icon name="suite" /></button></section>
  </div>
{/if}

<Surface open={relay} onclose={() => (relay = false)} from={() => from} place="dialog" labelledby="relay-title">
  <form onsubmit={use}>
    <h2 id="relay-title">{t('relay.title')}</h2>
    <p class="kn-second">{t('relay.text')}</p>
    <Field label={t('relay.field')} placeholder={t('relay.example')} bind:value={address} error={bad} />
    <p aria-live="polite">{#if address.trim() && !answer}<Dot state="waiting" /> {t('relay.checking')}{:else if answer?.ok}<Dot state={answer.accounts ? 'on' : 'alert'} /> {t(answer.accounts ? 'relay.ready' : 'relay.no_accounts')}{/if}</p>
    <div class="acts">
      <Button kind="primary" type="submit" disabled={!answer?.ok || !answer.accounts}>{t('relay.use')}</Button>
      {#if a.relay !== DEFAULT_RELAY}<Button onclick={() => ((a.relay = DEFAULT_RELAY), (relay = false))}>{t('relay.default')}</Button>{/if}
      <Button kind="bare" onclick={() => (relay = false)}>{t('relay.cancel')}</Button>
    </div>
  </form>
</Surface>

<style>
  .link {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    margin-bottom: -12px;
    font-size: 14.5px;
    font-weight: 550;
    color: var(--kn-accent);
  }
  .link:hover span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    margin-top: -20px;
  }
  .over {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 14px;
    color: var(--kn-muted);
  }
  .frame {
    flex: 1;
    min-height: 0;
    border-radius: 12px;
    overflow: hidden;
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  form {
    padding: 26px 28px;
  }
  h2 {
    font-size: 24px;
  }
  form > :global(* + *) {
    margin-top: 16px;
  }
  form p {
    min-height: 24px;
  }
</style>
