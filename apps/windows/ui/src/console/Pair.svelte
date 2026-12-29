<!--
  Associer une console : un compte PlayStation Network, puis le code à huit chiffres qu'elle affiche. Sans console :
  un compte de plus, seulement. La page de Sony s'ouvre dans sa propre fenêtre ; à la main si elle ne donne rien.
-->
<script lang="ts">
  import { flushSync, untrack } from 'svelte'
  import { Button, Icon, Surface } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import { swap } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { invoke, psAccountName, psValidId, type PsAccount, type PsFound, type PsKept, type PsState } from '../lib/api'
  import Entry from '../journey/Entry.svelte'
  import Digits from './Digits.svelte'

  let { target, ps, onclose, onaccount, onpaired, onplay }: {
    /** La console ; nulle : « Ajouter un compte ». */
    target: PsFound | null
    ps: PsState
    onclose: () => void
    /** Sans console : le compte est gardé. */
    onaccount: () => void
    /** Associée : son identifiant. */
    onpaired: (id: string) => void
    onplay: (id: string) => void
  } = $props()
  const p = (k: string, v = {}) => tx('games', `pairing.${k}`, v)
  const c = (k: string, v = {}) => tx('games', `common.${k}`, v)

  type Step = 'who' | 'sony' | 'waiting' | 'hand' | 'code' | 'refused' | 'ready'
  /** Comptes gardés pas encore associés à cette console. */
  const free = untrack(() => (target ? ps.accounts.filter((a) => !ps.consoles.find((x) => x.host_id === target.host_id)?.accounts.some((x) => x.id === a.id)) : []))
  let step = $state<Step>(!untrack(() => target) || !free.length ? 'sony' : free.length === 1 ? 'code' : 'who')
  let account = $state<Pick<PsAccount, 'id' | 'name'> | null>(free.length === 1 ? free[0] : null)
  let id = $state('')
  let name = $state('')
  let code = $state('')
  let busy = $state(false)
  let error = $state<string | null>(null)
  let paired = ''
  const who = $derived(account ? psAccountName(account) : '')
  const order: Step[] = ['who', 'sony', 'waiting', 'hand', 'code', 'refused', 'ready']

  let sheet: HTMLElement | null = $state(null)
  function go(to: Step) {
    const direction = order.indexOf(to) >= order.indexOf(step) ? 1 : -1
    const change = () =>
      flushSync(() => {
        step = to
        error = null
      })
    if (sheet) swap(sheet, change, { direction, items: '.side>*' })
    else change()
    sheet?.querySelector<HTMLElement>(':scope > :not(.kn-ghost) :is(input, .kn-bt.primary, .row)')?.focus({ preventScroll: true })
  }

  /** Un compte lu ou saisi. Sans console, c'est fini. */
  function kept(k: PsKept) {
    if (!target) {
      onaccount()
      return leave()
    }
    account = k.account
    code = ''
    go('code')
  }
  let asked = 0
  /** La page de Sony est ouverte : sa réponse, une seule, quel que soit le nombre de clics. */
  let login: Promise<PsKept | null> | null = null
  async function sony() {
    const n = ++asked
    if (step !== 'waiting') go('waiting')
    // Déjà ouverte : elle repasse devant, et c'est toujours sa première attente qui répond.
    if (login) void invoke('ps_login').catch(() => {})
    else {
      const mine = invoke<PsKept | null>('ps_login')
      login = mine
      const over = () => void (login === mine && (login = null))
      mine.then(over, over)
    }
    try {
      const k = await login
      if (n !== asked || step !== 'waiting') return
      if (k) kept(k)
      else go('sony')
    } catch (e) {
      if (n !== asked || step !== 'waiting') return
      go('sony')
      error = String(e)
    }
  }
  /** La page de Sony ne sert plus : elle se ferme. */
  function closeSony() {
    asked++
    if (login) void invoke('ps_login_close').catch(() => {})
  }
  async function byHand() {
    if (!psValidId(id) || !name.trim() || busy) return
    busy = true
    let k: PsKept | null = null
    try {
      k = await invoke<PsKept>('ps_account_manual', { psnId: id.trim(), name: name.trim() })
    } catch (e) {
      error = String(e)
    }
    // Avant la suite : elle ferme la fenêtre, qui reste ouverte tant qu'un travail est en cours.
    busy = false
    if (k) kept(k)
  }
  async function pair() {
    if (code.length !== 8 || busy || !target || !account) return
    busy = true
    error = null
    try {
      paired = await invoke<string>('ps_pair', { hostId: target.host_id, address: target.address, target: target.target, account: account.id, pin: code })
      onpaired(paired)
      go('ready')
    } catch (e) {
      const said = String(e)
      // Le cœur dit la raison ; un compte refusé a sa page, le reste se corrige ici.
      if (said === p('theConsoleRefusesThisAccount')) go('refused')
      else error = said
    } finally {
      busy = false
    }
  }

  let open = $state(true)
  function leave(then?: () => void) {
    if (!open || busy) return
    closeSony()
    open = false
    then?.()
    setTimeout(onclose, 380)
  }
  const back = () => go(free.length ? 'who' : 'sony')
</script>

{#snippet sonyPicture()}
  <div class="picture" aria-hidden="true">
    <div class="window"><header><i></i><i></i><i></i><span><Icon name="cadenas" />{p('sonysPage')}</span></header><p>{p('emailAddress')}</p><i class="field"></i><p>{p('password')}</p><i class="field on">••••••••••</i><i class="go"></i></div>
  </div>
{/snippet}
{#snippet screenPicture()}
  <div class="picture" aria-hidden="true">
    <div class="screen"><p>{p('onTheConsole')}</p><ol>{#each [0, 1, 2, 3] as i (i)}<li style:--i={i}>{p(`consoleSteps.${i}`)}</li>{/each}</ol><div class="shown"><b>4096</b><b>1873</b></div></div>
  </div>
{/snippet}
{#snippet byHandLink()}<button type="button" class="link" onclick={() => (closeSony(), go('hand'))}>{p('enterTheIdByHand')}</button>{/snippet}

<Surface {open} onclose={() => leave()} place="dialog" class="ps-pair" label={target ? p('pair', { n: target.name }) : p('addAnAccount')}>
  <div class="page" bind:this={sheet}>
    {#if step === 'ready'}<div class="picture glow"><BlockThumb tint="rubis" class="big" /></div>{:else if step === 'code' || step === 'refused'}{@render screenPicture()}{:else}{@render sonyPicture()}{/if}
    {#if step === 'who'}
      <div class="side">
        <h2>{c('whichAccount')}</h2>
        <p>{p('pair', { n: target!.name })}</p>
        <div class="rows">
          {#each free as a (a.id)}<button type="button" class="row" onclick={() => ((account = a), (code = ''), go('code'))}><Icon name="accounts" /><span>{psAccountName(a)}</span><Icon name="suite" /></button>{/each}
          <button type="button" class="row" onclick={() => go('sony')}><Icon name="plus" /><span>{p('addAnAccount')}</span></button>
        </div>
        <div class="acts"><Button onclick={() => leave()}>{c('cancel')}</Button></div>
      </div>
    {:else if step === 'sony'}
      <div class="side">
        <p class="step">{p('of2', { x: 1 })}</p>
        <h2>{p('signInToYourPlaystation')}</h2>
        <p>{p('sonysPageOpensInIts')}</p>
        <ul><li><Icon name="oeil" />{p('theAccountsIdAndOnline')}</li><li><Icon name="cadenas" />{p('yourPasswordYouTypeIt')}</li></ul>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <div class="acts"><Button kind="primary" onclick={sony}>{p('signInToPlaystationNetwork')}</Button><Button onclick={() => leave()}>{c('cancel')}</Button></div>
        {@render byHandLink()}
      </div>
    {:else if step === 'waiting'}
      <div class="side">
        <p class="step">{p('of2', { x: 1 })}</p>
        <h2>{p('signInInThePlaystation')}</h2>
        <i class="wait"></i>
        <div class="acts"><Button onclick={sony}>{p('openSonysPageAgain')}</Button><Button kind="bare" onclick={() => leave()}>{c('cancel')}</Button></div>
        {@render byHandLink()}
      </div>
    {:else if step === 'hand'}
      <form class="side" onsubmit={(e) => (e.preventDefault(), byHand())}>
        <p class="step">{p('of2', { x: 1 })}</p>
        <h2>{p('enterTheIdByHand')}</h2>
        <div class="field-of"><Entry tight label={p('accountId')} mono maxlength={12} bind:value={id} {error} oninput={() => (error = null)} /></div>
        <div class="field-of"><Entry tight label={p('name')} help={p('toRecogniseItInThe')} maxlength={40} bind:value={name} /></div>
        <div class="acts"><Button kind="primary" type="submit" disabled={busy || !psValidId(id) || !name.trim()}>{c('continue')}</Button><Button onclick={() => go('sony')}>{c('back')}</Button></div>
      </form>
    {:else if step === 'code'}
      <form class="side" onsubmit={(e) => (e.preventDefault(), pair())}>
        <p class="step">{p('of2', { x: 2 })} · {p('account', { c: who })}</p>
        <h2>{p('enterTheCodeShownBy')}</h2>
        <Digits label={p('n8DigitCode')} of={8} bind:value={code} help={p('itChangesEvery5Minutes')} {error} disabled={busy} oninput={() => (error = null)} />
        <div class="acts"><Button kind="primary" type="submit" disabled={busy || code.length < 8}>{p(busy ? 'pairing' : 'pair2')}</Button><Button disabled={busy} onclick={back}>{c('back')}</Button></div>
      </form>
    {:else if step === 'refused'}
      <div class="side">
        <p class="step">{p('account', { c: who })}</p>
        <h2>{p('theConsoleRefusesThisAccount')}</h2>
        <p>{p('checkThatThisAccountIs')}</p>
        <div class="acts"><Button kind="primary" onclick={back}>{p('pickAnotherAccount')}</Button><Button onclick={() => leave()}>{c('close')}</Button></div>
      </div>
    {:else}
      <div class="side">
        <h2>{p('isPaired', { n: target!.name })}</h2>
        <p>{p('canPlayOnItFrom', { c: who })}</p>
        <div class="acts"><Button kind="primary" onclick={() => leave(() => onplay(paired))}>{c('play')}</Button><Button onclick={() => leave()}>{p('later')}</Button></div>
      </div>
    {/if}
  </div>
</Surface>

<style>
  :global(.at-dialog > .surface.ps-pair) {
    width: min(960px, 100% - 40px);
    height: min(540px, 100% - 40px);
    padding: 0;
    overflow: hidden;
  }
  .page {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-columns: 400px 1fr;
  }
  .page > :global(.kn-ghost) {
    display: grid;
    grid-template-columns: 400px 1fr;
  }
  .picture {
    position: relative;
    display: grid;
    place-items: center;
    background: #0b0f15;
    color: #e3edf0;
  }
  .glow {
    background: radial-gradient(circle at 50% 60%, #2a1220, #0b0f15 70%);
  }
  .picture :global(.big) {
    font-size: 250px;
  }
  .side {
    padding: 40px 44px 32px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
    overflow-y: auto;
  }
  .side > p {
    margin-top: 12px;
    color: var(--kn-text-second);
  }
  h2 {
    font-size: 28px;
    margin-top: 4px;
  }
  .side > .step {
    margin: 0;
    font-size: 15px;
    font-weight: 550;
    color: var(--kn-muted);
  }
  .side > .error {
    color: var(--kn-bad);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: auto;
    padding-top: 22px;
  }
  .field-of {
    width: 100%;
    margin-top: 20px;
  }
  .link {
    min-height: 44px;
    margin-bottom: -12px;
    font-size: 15px;
    font-weight: 600;
    color: var(--kn-accent);
  }
  .link:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  ul {
    margin-top: 20px;
    display: grid;
    gap: 12px;
  }
  li {
    display: flex;
    gap: 13px;
    font-weight: 550;
  }
  ul :global(.kn-pic) {
    color: var(--kn-accent);
    margin-top: 1px;
  }
  .rows {
    display: grid;
    width: 100%;
    margin-top: 18px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 13px;
    min-height: 56px;
    padding: 0 14px;
    font-size: 17px;
    font-weight: 550;
    text-align: left;
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  .row + .row {
    margin-top: -1px;
  }
  .row:first-child {
    border-radius: 12px 12px 0 0;
  }
  .row:last-child {
    border-radius: 0 0 12px 12px;
  }
  .row:hover {
    background: color-mix(in srgb, var(--kn-text) 6%, transparent);
  }
  .row span {
    flex: 1;
  }
  .wait {
    display: block;
    width: 100%;
    height: 3px;
    margin-top: 34px;
    background:
      linear-gradient(90deg, transparent 35%, var(--kn-beam) 50%, transparent 65%) 0 / 300% 100%,
      var(--kn-line);
    animation: pass 1.6s linear infinite;
  }
  @keyframes pass {
    from {
      background-position:
        100% 0,
        0 0;
    }
    to {
      background-position:
        0 0,
        0 0;
    }
  }
  .window {
    width: 292px;
    padding: 0 24px 26px;
    border-radius: 12px;
    background: #f4f6f7;
    color: #1b252c;
    font-size: 14px;
  }
  .window header {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 42px;
    margin: 0 -24px 22px;
    padding: 0 14px;
    border-bottom: 1px solid #d5dde1;
  }
  .window header i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #c1ccd2;
  }
  .window header span {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-left: 10px;
    font-weight: 600;
  }
  .field {
    display: flex;
    align-items: center;
    height: 36px;
    margin: 5px 0 14px;
    padding: 0 12px;
    border-radius: 7px;
    background: #fff;
    box-shadow: inset 0 0 0 1px #bccad1;
    font-style: normal;
    letter-spacing: 0.14em;
  }
  .field.on {
    box-shadow: inset 0 0 0 2px #b3286e;
  }
  .go {
    display: block;
    width: 112px;
    height: 34px;
    margin-top: 20px;
    border-radius: 7px;
    background: #5b6b75;
  }
  .screen {
    width: 316px;
    padding: 26px 28px 30px;
    border-radius: 12px;
    background: #141b23;
    box-shadow:
      inset 0 0 0 2px #2b3742,
      0 22px 0 -16px #2b3742;
  }
  .screen p {
    margin-bottom: 12px;
    font-size: 14.5px;
    color: #a9b7bf;
  }
  .screen li {
    display: block;
    padding-left: calc(var(--i) * 17px);
    font-weight: 560;
    line-height: 1.85;
    color: #a9b7bf;
  }
  .screen li + li::before {
    content: '└ ';
    color: #65737e;
  }
  .screen li:last-child {
    color: #fff;
    font-weight: 650;
  }
  .shown {
    display: flex;
    gap: 16px;
    justify-content: center;
    margin-top: 20px;
    padding: 15px 0;
    border-radius: 9px;
    background: #05070a;
    box-shadow: inset 0 0 0 2px #ff8fc2;
    font: 500 27px/1 var(--kn-font-mono);
    color: #fff;
  }
  .shown b {
    font-weight: 500;
  }
  @media (max-width: 860px) {
    .page {
      grid-template-columns: 1fr;
    }
    .picture {
      display: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .wait {
      animation: none;
    }
  }
</style>
