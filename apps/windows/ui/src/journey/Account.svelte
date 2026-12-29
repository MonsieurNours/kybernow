<!--
  Connecter un compte : la page du relais s'ouvre dans le navigateur, l'app attend. Un autre relais se vérifie pendant la
  frappe ; s'il choisit ses appareils, la demande d'accès se fait ici.
-->
<script lang="ts">
  import { CodeTiles, Dot } from '$cristal'
  import { tx } from '$cristal/texts'
  import Thumb from '../cristal/Thumb.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { values, type Computer } from '../lib/api'
  import { RelayCheck } from '../lib/relayprobe.svelte'
  import Entry from './Entry.svelte'
  import type { Look } from './look.svelte'
  import Stage from './Stage.svelte'
  import Wait from './Wait.svelte'

  let { relay, connected, computers, error, onsignin, oncancel, onclose }: {
    /** Le relais dont la page est ouverte, tel qu'on le montre. */
    relay: string
    /** Le compte vient d'arriver : son nom. */
    connected: string | null
    computers: Computer[]
    error: string | null
    /** Ouvre la page d'un relais (`null` : le relais public) ; rend le refus, ou rien. */
    onsignin: (relay: string | null) => Promise<string | null>
    oncancel: () => void
    onclose: () => void
  } = $props()
  const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
  let view = $state<'browser' | 'relay' | 'access'>('browser')
  let refused = $state<string | null>(null)
  const check = new RelayCheck()
  $effect(() => check.watch(view === 'relay'))
  const found = $derived(check.state.ok)
  const closed = $derived(!!found && !found.accounts && found.approval)
  async function open(to: string | null) {
    refused = await onsignin(to)
    if (!refused) view = 'browser'
  }
  const leave = () => (oncancel(), onclose())
  /** Le relais auquel on demande l'accès : la vérification s'arrête en quittant sa page. */
  let gate = $state('')
  const dark = (beam = 0): Look => ({ at: 'journey', life: 0, picture: null, beam })
  const a = $derived(check.access)
</script>

{#key `${view}${connected}${a?.status}`}
  {#if connected}
    <Stage look={{ at: 'journey', life: 1, picture: computers.find((c) => c.preview)?.preview ?? null }} title={f('tvAccount.sAccountIsConnected', { personne: connected })} lead={f('tvAccount.yourComputersAreArrivingOnThis')} actions={[{ label: f('tvAccount.seeMyComputers'), main: true, run: onclose }]}>
      {#snippet body()}
        <ul>{#each computers.slice(0, 3) as c (c.id)}<li><span><Thumb picture={c.preview} tint={tintOf(c.id)} off={c.online === false} /></span><b>{c.name}</b></li>{/each}</ul>
      {/snippet}
    </Stage>
  {:else if view === 'browser'}
    <Stage look={dark(0.4)} title={f('account.signingIn')} lead={f('account.finishOnTheAccountPage')} error={refused ?? error} actions={[{ label: f('common.cancel'), run: leave }, { label: f('relay.anotherRelay'), bare: true, run: () => (oncancel(), (view = 'relay')) }]}>
      {#snippet body()}<Wait text={f('account.kybernowAccount', { r: relay })} />{/snippet}
    </Stage>
  {:else if view === 'relay'}
    <Stage look={dark()} title={f('relay.anotherRelay')} lead={f('relay.forAnAccountOpenedAt', { relais: values.default_relay })} onback={onclose} error={refused} onsubmit={() => found?.accounts && void open(found.relay)} actions={[closed ? { label: f('relay.requestAccess'), main: true, run: () => ((gate = found!.relay), (view = 'access')) } : { label: f('relay.continue'), main: true, submit: true, disabled: !found?.accounts }, { label: f('relay.backTo', { relais: values.default_relay }), bare: true, run: () => void open(null) }]}>
      {#snippet body()}
        <Entry label={f('relay.relayAddress')} mono placeholder="relais.exemple.org:9443" bind:value={check.typed} error={check.state.no ? f('relay.theRelayIsntAnsweringCheck') : null} />
        {#if check.state.checking}<p class="said" role="status"><Dot state="waiting" /><b>{f('relay.checking')}</b></p>
        {:else if found}
          <p class="said" role="status"><Dot state={found.accounts ? 'on' : 'alert'} /><b>{f(found.accounts ? 'relay.relayReachedAccountsOn' : closed ? 'deviceAccess.thisRelayChoosesItsDevices' : 'relay.relayReachedNoAccounts')}</b></p>
          {#if !found.accounts && !closed}<p class="more">{f('relay.thisRelayHasNoKybernow')}</p>{/if}
        {/if}
      {/snippet}
    </Stage>
  {:else if !a}
    <Stage look={dark()} title={f('deviceAccess.thisRelayChoosesItsDevices')} lead={f('deviceAccess.thePersonWhoManagesHas', { r: gate })} onback={() => (view = 'relay')} error={check.accessError || null} actions={[{ label: f('relay.requestAccess'), main: true, disabled: check.asking, run: () => void check.request(gate) }, { label: f('common.cancel'), run: () => (view = 'relay') }]} />
  {:else if a.status === 'accepted'}
    <Stage look={{ at: 'journey', life: 0.5, picture: null, beam: 1 }} title={f('deviceAccess.accessGranted')} lead={f('deviceAccess.youCanNowConnectYour', { r: a.relay })} error={refused} actions={[{ label: f('account.connectAnAccount'), main: true, run: () => void open(a.relay) }]} />
  {:else}
    {@const no = a.status !== 'pending'}
    <Stage look={dark(no ? 0 : 0.5)} title={f(no ? 'deviceAccess.accessWasRefused' : 'deviceAccess.requestSent')} lead={no ? f('deviceAccess.thePersonWhoManagesDidnt', { r: a.relay }) : f('deviceAccess.giveThisCodeToThe')} error={check.accessError || null} actions={no ? [{ label: f('relay.requestAccess'), main: true, run: () => void check.request(a.relay) }, { label: f('relay.anotherRelay'), run: () => (check.drop(), (view = 'relay')) }] : [{ label: f('common.cancel'), run: () => (check.drop(), (view = 'relay')) }]}>
      {#snippet body()}
        <div class="code" class:more={!no}><small>{f('deviceAccess.thisDevicesCode')}</small><CodeTiles code={a.code.replace('-', ' ')} /></div>
        {#if !no}<Wait text={f('deviceAccess.waitingForTheirApproval')} />{/if}
      {/snippet}
    </Stage>
  {/if}
{/key}

<style>
  ul {
    display: flex;
    gap: 26px;
  }
  li {
    width: 150px;
  }
  li span {
    display: block;
    width: 150px;
    height: 84px;
  }
  li span :global(.vg) {
    width: 150px;
    height: 84px;
  }
  li b {
    display: block;
    margin-top: 14px;
    font-weight: 600;
    font-size: 15.5px;
  }
  .said {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
  }
  .said b {
    font-weight: 600;
  }
  .more {
    margin-top: 8px;
    color: var(--kn-text-second);
    max-width: 52ch;
  }
  .code.more {
    margin: 0 0 24px;
    max-width: none;
  }
  .code small {
    display: block;
    font-size: 15px;
    color: var(--kn-muted);
    margin-bottom: 10px;
  }
  .code :global(.code) {
    font-size: 36px;
  }
</style>
