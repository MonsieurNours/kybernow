<!-- L'accueil sans ordinateur : se connecter à un compte, ou en ajouter un. Un ordinateur est tout près : lui d'abord. -->
<script lang="ts">
  import { tx } from '$cristal/texts'
  import Line from '../journey/Line.svelte'
  import { Settled } from '../journey/settled'
  import Stage from '../journey/Stage.svelte'
  import type { Found, PsFound } from '../lib/api'

  let { discovered, consoles, signInLabel, signingIn, error, onsignin, oncancelsignin, onsignup, onadd, onjoin, onpair }: {
    discovered: Found[]
    /** Les consoles du réseau pas encore associées. */
    consoles: PsFound[]
    signInLabel: string | null
    signingIn: boolean
    error: string | null
    onsignin: () => void
    oncancelsignin: () => void
    onsignup: () => void
    onadd: (found?: Found) => void
    onjoin: () => void
    onpair: (found: PsFound) => void
  } = $props()
  const e = (k: string, v = {}) => tx('link', `start.emptyHome.${k}`, v)
  const a = (k: string) => tx('link', `start.account.${k}`)
  const near = $derived(discovered[0])
  const still = new Settled()
  $effect(() => still.watch(`${near?.id} ${consoles.map((c) => c.host_id).join()}`))
  const signIn = $derived(signInLabel ?? a('connectAnAccount'))
</script>

{#snippet others()}{#each consoles as c (c.host_id)}<Line icon="pad" title={c.name} dot="waiting" text={tx('link', 'home.nearby')} onpick={still.pick(() => onpair(c))} />{/each}{/snippet}

{#if near}
  <Stage look={{ at: 'journey', life: 0.12, picture: null, beam: 0.5 }} title={e('isNearby', { n: near.name })} lead={e('kybernowStationIsInstalledOn')} {error} actions={[{ label: e('add', { n: near.name }), main: true, run: still.pick(() => onadd(near)) }, { label: e('joinWithACode'), run: still.pick(onjoin) }]}>
    {#snippet after()}
      <div class="or"><div class="one"><Line icon="accounts" title={signingIn ? a('signingIn') : signIn} text={tx('link', 'start.add.yourComputersArriveByThemselves')} onpick={still.pick(signingIn ? oncancelsignin : onsignin)} />{@render others()}</div></div>
    {/snippet}
  </Stage>
{:else}
  <Stage look={{ at: 'journey', life: 0, picture: null }} title={e('findYourComputers')} lead={e('withAKybernowAccountYour')} {error} actions={signingIn ? [{ label: a('signingIn'), main: true, disabled: true }, { label: tx('link', 'start.common.cancel'), run: oncancelsignin }] : [{ label: signIn, main: true, run: still.pick(onsignin) }, { label: a('createAnAccount'), run: still.pick(onsignup) }]}>
    {#snippet after()}
      <div class="or">
        <p>{e('orWithoutAnAccount')}</p>
        <div class="two">
          <Line icon="plus" title={e('addAComputer')} dot="waiting" text={e('searchingThisNetwork')} onpick={still.pick(() => onadd())} />
          <Line icon="code" title={e('joinWithACode')} text={tx('link', 'start.add.someoneIsSharingOrLending')} onpick={still.pick(onjoin)} />
          {@render others()}
        </div>
      </div>
    {/snippet}
  </Stage>
{/if}

<style>
  .or {
    margin-top: 28px;
    padding-top: 20px;
    border-top: 1px solid var(--kn-line);
  }
  .or > p {
    margin-bottom: 10px;
    font-size: 15px;
    color: var(--kn-muted);
  }
  .one,
  .two {
    display: grid;
    gap: 8px;
  }
  .two {
    grid-template-columns: 1fr 1fr;
  }
</style>
