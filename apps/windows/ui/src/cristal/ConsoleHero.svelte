<!--
  Une console, à côté de sa stèle : son état, ce qui s'y passe, jouer, avec quel compte. Pas encore associée : un seul
  bouton, « Associer ».
-->
<script lang="ts">
  import { Button, Dot, Icon, MenuItem, Surface } from '$cristal'
  import { tx } from '$cristal/texts'
  import { psAccountName, psStatusText, psTarget, type PsConsole, type PsFound } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'

  let { console: c, fresh, error, searching, hdr, link, onplay, onshow, onpair, onsearch, onsettings, onaccount, onhdr }: {
    console: PsConsole
    fresh: boolean
    error: string | null
    /** « Réessayer » d'une console hors ligne, en cours. */
    searching: boolean
    /** Ce PC a un écran HDR : la console le propose. */
    hdr: boolean
    /** L'ordinateur qui fait le lien, hors de chez soi. */
    link: string | null
    onplay: () => void
    onshow: () => void
    onpair: (found: PsFound) => void
    onsearch: () => void
    onsettings: () => void
    onaccount: (id: string) => void
    onhdr: (on: boolean) => void
  } = $props()
  const g = (k: string, v = {}) => tx('games', `common.${k}`, v)

  const paired = $derived(c.accounts.length > 0)
  const on = $derived(c.status === 'on' || c.status === 'away')
  const dot = $derived(c.waking || c.reaching || c.status === 'searching' || (searching && c.status === 'offline') || c.status === 'standby' ? 'waiting' : on ? 'on' : 'off')
  const said = $derived(
    !paired
      ? g('kybernowFoundItAtHome')
      : c.status === 'standby'
        ? g('itWakesUpWhenYou')
        : c.status === 'offline'
          ? g('itIsOffOrNot')
          : c.status === 'away'
            ? link
              ? g('connectsYouToItThrough', { m: link })
              : ''
            : c.status === 'on'
              ? c.running_app
                ? g('isOpenOnTheConsole', { j: c.running_app })
                : g('theConsolesHomeScreenIs')
              : '',
  )
  const main = $derived(
    !paired
      ? { label: g('pair'), run: () => onpair(psTarget(c)) }
      : c.in_session
        ? { label: tx('link', 'home.showSession'), run: onshow }
        : c.waking
          ? { label: t('ps.waking'), off: true, run: onplay }
          : c.reaching
            ? { label: t('ps.connecting'), off: true, run: onplay }
            : c.status === 'offline'
              ? { label: g(searching ? 'searching' : 'tryAgain'), icon: 'update' as const, off: searching, run: onsearch }
              : { label: g(c.status === 'standby' ? 'wakeAndPlay' : 'play'), off: !on && c.status !== 'standby', run: onplay },
  )
  const chosen = $derived(c.accounts.find((a) => a.id === c.chosen) ?? c.accounts[0])
  let open = $state(false)
  let button: HTMLButtonElement | null = $state(null)
  const pick = (run: () => void) => () => {
    open = false
    run()
  }
</script>

{#key c.id}
  <div class="hero" class:kn-rise={fresh}>
    <p class="state"><Dot state={dot} /><b>{paired || c.status !== 'searching' ? psStatusText(c) : g('onYourNetwork')}</b><span>{c.model}</span></p>
    <h1>{c.name}</h1>
    {#if said}<p class="said">{said}</p>{/if}
    {#if error}<p class="kn-error" role="alert">{error}</p>{/if}
    <div class="acts">
      <Button kind="primary" size="large" icon={main.icon} disabled={main.off} data-act="play" onclick={main.run}>{main.label}</Button>
      {#if paired && c.accounts.length + c.free_accounts > 1 && c.status !== 'offline' && chosen}
        <span class="who"><Button size="large" icon="accounts" bind:el={button} aria-haspopup="menu" aria-expanded={open} aria-label={g('accountForTheGame', { c: psAccountName(chosen) })} onclick={() => (open = !open)}>{psAccountName(chosen)}<Icon name="bas" /></Button></span>
      {/if}
      {#if paired}<Button size="large" onclick={onsettings}>{g('consoleSettings')}</Button>{/if}
    </div>
    {#if paired}
      <div class="chips">
        <button type="button" onclick={onsettings}><Icon name="ecran" /><span>{g(c.custom ? 'pictureCustom' : 'pictureAuto')}</span></button>
        {#if hdr && c.model === 'PS5'}<button type="button" role="switch" aria-checked={c.hdr} onclick={() => onhdr(!c.hdr)}><Icon name={c.hdr ? 'ok' : 'plus'} /><span>{g('hdr')}</span></button>{/if}
      </div>
    {/if}
  </div>
{/key}
<div class="over">
  <Surface {open} onclose={() => (open = false)} role="menu" label={g('whichAccount')} veil={false} place="menu" from={() => button} class="account-pick">
    {#each c.accounts as a (a.id)}<MenuItem icon="accounts" label={psAccountName(a)} checked={a.id === chosen?.id} one onpick={pick(() => onaccount(a.id))} />{/each}
    <MenuItem icon="plus" label={tx('games', 'settings.pairWithAnotherAccount')} onpick={pick(() => onpair(psTarget(c)))} />
  </Surface>
</div>

<style>
  .hero {
    position: absolute;
    left: calc(var(--left) * 1px + 536px);
    top: calc(var(--top) * 1px + 186px);
    width: 704px;
  }
  .state {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .state b {
    font-weight: 600;
  }
  .state span {
    margin-left: 4px;
    color: var(--kn-muted);
  }
  h1 {
    font-size: 58px;
    margin: 10px 0 12px -0.03em;
    letter-spacing: -0.03em;
    line-height: 1;
    overflow-wrap: anywhere;
  }
  .said {
    max-width: 46ch;
    font-size: 17px;
    color: var(--kn-muted);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 22px;
  }
  .who :global(.kn-bt > span) {
    display: inline-flex;
    align-items: center;
    gap: 11px;
  }
  .who :global(.kn-bt > span .kn-pic) {
    font-size: 0.8em;
  }
  .chips {
    display: flex;
    gap: 8px;
    margin-top: 18px;
  }
  .chips button {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 44px;
    padding: 0 16px 0 13px;
    border-radius: 9px;
    font-size: 15px;
    font-weight: 550;
    color: var(--kn-text-second);
    background: color-mix(in srgb, var(--kn-background) 42%, transparent);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    transition: background 0.2s;
  }
  .chips button:hover {
    background: color-mix(in srgb, var(--kn-text) 12%, transparent);
  }
  .chips [aria-checked='true'] {
    color: var(--kn-text);
    box-shadow: inset 0 0 0 1.5px var(--kn-accent);
  }
  .chips [aria-checked='false'] {
    color: var(--kn-muted);
  }
  .over {
    position: absolute;
    inset: 0;
    z-index: 20;
    pointer-events: none;
  }
  .over > :global(*) {
    pointer-events: auto;
  }
  .over :global(.account-pick) {
    width: 286px;
    padding: 6px;
  }
</style>
