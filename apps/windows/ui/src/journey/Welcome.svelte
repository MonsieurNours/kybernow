<!-- Les trois premiers pas (docs/link-ui.md « Accueil et compte KyberNow ») : ce que fait l'app, le compte, le premier ordinateur. -->
<script lang="ts">
  import { Icon, type IconName } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import { invoke, type Found } from '../lib/api'
  import Line from './Line.svelte'
  import { Settled } from './settled'
  import Stage from './Stage.svelte'
  import Wait from './Wait.svelte'

  let { discovered, relay, signInLabel, signingIn, error, onsignin, oncancelsignin, onadd, onjoin, ondone, onsaid }: {
    /** Les Stations du réseau, sans celles déjà ajoutées. */
    discovered: Found[]
    relay: string
    signInLabel: string | null
    signingIn: boolean
    error: string | null
    onsignin: () => void
    oncancelsignin: () => void
    onadd: (found: Found) => void
    onjoin: () => void
    ondone: () => void
    /** Un mot bref en bas de la fenêtre. */
    onsaid: (text: string) => void
  } = $props()
  const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
  let step = $state(0)
  const still = new Settled()
  $effect(() => still.watch(discovered.map((x) => x.id).join()))
  let failed = $state<string | null>(null)
  const page = (command: string) => invoke(command).then(() => ((failed = null), true), (e) => ((failed = String(e)), false))
  const signUp = async () => void ((await page('welcome_sign_up')) && onsaid(f('welcomeScreen2.yourBrowserIsOpeningOnce')))
  const PERKS: { icon: IconName; title: string; text: string }[] = $derived([
    { icon: 'route', title: f('welcomeScreen2.awayFromHome'), text: f('welcomeScreen2.reachYourComputerFromAnywhere') },
    { icon: 'devices', title: f('welcomeScreen2.allYourDevices'), text: f('welcomeScreen2.yourComputersShowUpOn') },
    { icon: 'guests', title: f('welcomeScreen2.shareAndLend'), text: f('welcomeScreen2.inviteAFriendToPlay') },
    { icon: 'reglages', title: f('welcomeScreen2.yourSettings'), text: f('welcomeScreen2.profileFormatAndBitrateFollow') },
  ])
</script>

{#key step}
  {#if step === 0}
    <Stage look={{ at: 'journey', life: 1, picture: null, beam: 1, ajar: 0.105 }} wide="first" {step} onskip={ondone} title={f('welcomeScreen1.yourComputerOnAllYour')} lead={f('welcomeScreen1.playWorkAndGetBack')} actions={[{ label: f('common.continue'), main: true, run: () => (step = 1) }]} />
  {:else if step === 1}
    <Stage
      look={{ at: 'near', life: 1, picture: null }}
      wide="near"
      {step}
      onskip={ondone}
      title={f('welcomeScreen2.withAnAccountEverythingFollows')}
      lead={f('welcomeScreen2.yourComputersAreWaitingWherever')}
      error={failed ?? error}
      foot={f('welcomeScreen2.youTypeYourPasswordOn', { relais: relay })}
      actions={signingIn
        ? [{ label: f('account.signingIn'), main: true, disabled: true }, { label: f('common.cancel'), run: oncancelsignin }]
        : [{ label: signInLabel ?? f('account.connectAnAccount'), main: true, run: onsignin }, { label: f('account.createAnAccount'), run: signUp }, { label: f('account.continueWithoutAnAccount'), bare: true, run: () => (step = 2) }]}
    >
      {#snippet body()}
        <ul>{#each PERKS as p (p.icon)}<li><Icon name={p.icon} /><div><b>{p.title}</b><p>{p.text}</p></div></li>{/each}</ul>
      {/snippet}
    </Stage>
  {:else}
    <Stage look={{ at: 'journey', life: 0, picture: null }} {step} onskip={ondone} title={f('welcomeScreen3.addYourComputer')} lead={f('welcomeScreen3.kybernowStationGoesOnThe')} error={failed}>
      {#snippet body()}
        <div class="list">
          {#each discovered as x (x.id)}
            <Line strong title={x.name} dot="waiting" text={f('welcomeScreen3.onThisNetwork')} action={f('add.add')} onpick={still.pick(() => onadd(x))}>{#snippet picture()}<BlockThumb off />{/snippet}</Line>
          {:else}<div class="wait"><Wait text={f('add.searchingThisNetwork')} /></div>{/each}
          <Line icon="code" title={f('welcomeScreen3.didAFriendGiveYou')} text={f('welcomeScreen3.enterItToOpenTheir')} onpick={onjoin} />
          <Line icon="telecharger" away title={f('welcomeScreen3.stationNotInstalledYet')} text={f('welcomeScreen3.wwwKybernowAppEnDownload')} onpick={() => page('welcome_station_download')} />
        </div>
      {/snippet}
    </Stage>
  {/if}
{/key}

<style>
  ul {
    margin-bottom: 6px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 24px 34px;
  }
  li {
    display: flex;
    gap: 15px;
  }
  li :global(.kn-pic) {
    font-size: 20px;
    color: var(--kn-accent);
    margin-top: 1px;
  }
  b {
    font-size: 17px;
  }
  p {
    margin-top: 3px;
    font-size: 15.5px;
    line-height: 1.4;
    color: var(--lead, var(--kn-text-second));
  }
  .list {
    display: grid;
    gap: 8px;
  }
  .wait {
    margin-bottom: -8px;
  }
</style>
