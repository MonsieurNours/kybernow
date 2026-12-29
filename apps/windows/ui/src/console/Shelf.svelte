<!--
  Comptes et consoles : ceux de ce PC, les consoles du réseau, et le passage d'un appareil à l'autre. Envoyer : le code
  affiché par l'autre appareil. Recevoir : le nôtre, cinq minutes.
-->
<script lang="ts">
  import { flushSync, onDestroy, untrack } from 'svelte'
  import { Button, Icon, Surface } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import { swap } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { invoke, listen, psAccountName, psConsoleCount, psPlatform, psStatusText, type PsAccount, type PsFound, type PsHandoffEvent, type PsState, type PsWaiting } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Entry from '../journey/Entry.svelte'
  import Digits from './Digits.svelte'

  let { ps, start = 'list', onclose, onpair, onaddaccount, onprobe }: {
    ps: PsState
    start?: 'list' | 'send' | 'receive'
    onclose: () => void
    onpair: (console: PsFound) => void
    onaddaccount: () => void
    /** Une console d'un autre réseau, par son adresse ; rend le refus, ou rien. */
    onprobe: (address: string) => Promise<string | null>
  } = $props()
  const g = (k: string, v = {}) => tx('games', k, v)

  type Page = 'list' | 'send' | 'code' | 'sent' | 'receive' | 'received'
  let page = $state<Page>(untrack(() => start))
  let error = $state<string | null>(null)
  let sheet: HTMLElement | null = $state(null)
  const order: Page[] = ['list', 'send', 'code', 'sent', 'receive', 'received']
  function go(to: Page) {
    const direction = order.indexOf(to) >= order.indexOf(page) ? 1 : -1
    const change = () =>
      flushSync(() => {
        page = to
        error = null
      })
    if (sheet) swap(sheet, change, { direction, items: ':scope>*>*' })
    else change()
    sheet?.querySelector<HTMLElement>(':scope > :not(.kn-ghost) :is(input, .kn-bt.primary, .row, button)')?.focus({ preventScroll: true })
  }

  // ── Les comptes ───────────────────────────────────────────────────────────
  let renaming = $state<string | null>(null)
  let name = $state('')
  let removing = $state<string | null>(null)
  async function call(what: () => Promise<unknown>) {
    error = null
    try {
      await what()
    } catch (e) {
      error = String(e)
    }
  }
  async function rename(a: PsAccount) {
    const next = name.trim()
    renaming = null
    if (next && next !== a.name) await call(() => invoke('ps_account_rename', { account: a.id, name: next }))
  }
  const question = (a: PsAccount) => t(a.consoles === 0 ? 'ps.remove_question_none' : a.consoles === 1 ? 'ps.remove_question_one' : 'ps.remove_question_other', { name: psAccountName(a), n: a.consoles })

  // ── Les consoles : celles gardées, puis celles qui répondent ──────────────
  const consoles = $derived([
    ...ps.consoles.map((c) => ({ id: c.host_id, name: c.name, model: c.model, state: psStatusText(c), detail: c.accounts.length ? g('accounts.paired', { c: c.accounts.map(psAccountName).join(', ') }) : g('accounts.notPairedYet'), pair: c.accounts.length ? null : c.found })),
    ...ps.found.filter((f) => !ps.consoles.some((c) => c.host_id === f.host_id)).map((f) => ({ id: f.host_id, name: f.name, model: f.model, state: g(f.state === 'ready' ? 'common.on' : 'common.inRestMode'), detail: g('accounts.notPairedYet'), pair: f })),
  ])
  let address = $state('')
  let probing = $state(false)
  let missed = $state<string | null>(null)
  async function probe() {
    if (!address.trim() || probing) return
    probing = true
    missed = await onprobe(address.trim())
    probing = false
    if (!missed) address = ''
  }

  // ── Envoyer ───────────────────────────────────────────────────────────────
  let waiting = $state<PsWaiting[]>([])
  let to = $state<PsWaiting | null>(null)
  let code = $state('')
  let sending = $state(false)
  const list = (names: string[]) => (names.length ? names.join(', ') : '–')
  const what = $derived(g('send.accountsConsoles', { comptes: list(ps.accounts.map(psAccountName)), consoles: list(ps.consoles.map((c) => c.name)) }))
  $effect(() => {
    if (page !== 'send') return
    let on = true
    const look = async () => {
      while (on) {
        const found = await invoke<PsWaiting[]>('ps_handoff_discover').catch(() => [])
        if (!on) return
        waiting = found
        await new Promise((r) => setTimeout(r, 2000))
      }
    }
    void look()
    return () => (on = false)
  })
  async function send() {
    if (!to || code.length !== 6 || sending) return
    sending = true
    error = null
    try {
      await invoke<string>('ps_handoff_send', { address: to.address, name: to.name, code })
      go('sent')
    } catch (e) {
      error = String(e)
    } finally {
      sending = false
    }
  }

  // ── Recevoir ──────────────────────────────────────────────────────────────
  let mine = $state<string | null>(null)
  let expired = $state(false)
  let ends = 0
  let left = $state(300)
  let received = $state('')
  async function receive() {
    expired = false
    try {
      mine = await invoke<string | null>('ps_handoff_receive', { on: true })
      ends = Date.now() + 300_000
      left = 300
    } catch (e) {
      error = String(e)
    }
  }
  $effect(() => {
    if (page !== 'receive') return
    untrack(() => void receive())
    const clock = setInterval(() => (left = Math.max(0, Math.ceil((ends - Date.now()) / 1000))), 1000)
    const off = listen<PsHandoffEvent>('ps-handoff', (e) => {
      if (e.event === 'received') {
        received = e.text
        go('received')
      } else if (e.event === 'new_code') mine = e.code
      else expired = true
    })
    return () => {
      clearInterval(clock)
      void off.then((f) => f())
      invoke('ps_handoff_receive', { on: false }).catch(() => {})
      mine = null
    }
  })
  const clock = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`)
  const validity = $derived(g('receive.validForAnother', { t: '\u0000' }).split('\u0000'))

  let open = $state(true)
  let timer = 0
  function leave(then?: () => void) {
    if (!open) return
    open = false
    then?.()
    timer = window.setTimeout(onclose, 380)
  }
  onDestroy(() => clearTimeout(timer))
</script>

<Surface {open} onclose={() => leave()} place="dialog" class="ps-shelf" label={g('common.accountsAndConsoles')}>
  <div class="sheet" bind:this={sheet}>
    {#if page === 'list'}
      <div class="two">
        <header><h2>{g('common.accountsAndConsoles')}</h2><Button kind="bare" icon="non" aria-label={g('common.close')} onclick={() => leave()} /></header>
        <section>
          <h3>{g('accounts.playstationNetworkAccounts')}</h3>
          <ul>
            {#each ps.accounts as a (a.id)}
              <li>
                <Icon name="accounts" />
                {#if renaming === a.id}
                  <!-- svelte-ignore a11y_autofocus -->
                  <input class="rename" aria-label={g('pairing.name')} maxlength="40" autofocus bind:value={name} onblur={() => rename(a)} onkeydown={(e) => (e.key === 'Enter' ? e.currentTarget.blur() : e.key === 'Escape' && (e.stopPropagation(), (name = ''), e.currentTarget.blur()))} />
                {:else if removing === a.id}
                  <div><small class="ask">{question(a)}</small></div>
                  <span class="danger"><Button kind="bare" size="small" onclick={() => ((removing = null), call(() => invoke('ps_account_remove', { account: a.id })))}>{g('accounts.remove')}</Button></span><Button kind="bare" size="small" onclick={() => (removing = null)}>{g('common.cancel')}</Button>
                {:else}
                  <div><b>{psAccountName(a)}</b><small>{psConsoleCount(a.consoles)}</small></div>
                  <Button kind="bare" size="small" onclick={() => ((name = a.name ?? ''), (renaming = a.id))}>{g('accounts.rename')}</Button><Button kind="bare" size="small" onclick={() => (removing = a.id)}>{g('accounts.remove')}</Button>
                {/if}
              </li>
            {/each}
          </ul>
          <Button size="small" icon="plus" onclick={() => leave(onaddaccount)}>{g('pairing.addAnAccount')}</Button>
        </section>
        <section>
          <h3>{g('accounts.consolesOnThisNetwork')}</h3>
          <ul>
            {#each consoles as c (c.id)}
              <li>
                <span class="stele"><BlockThumb tint="rubis" /></span>
                <div><b>{c.name}</b><small>{c.model} · {c.state}</small><small>{c.detail}</small></div>
                {#if c.pair}{@const found = c.pair}<Button kind="primary" size="small" onclick={() => leave(() => onpair(found))}>{g('common.pair')}</Button>{/if}
              </li>
            {:else}<li class="none"><small>{g(ps.searched ? 'web.noConsole' : 'common.searching')}</small></li>{/each}
          </ul>
          <form class="address" onsubmit={(e) => (e.preventDefault(), probe())}>
            <Entry label={t('ps.by_address')} placeholder="192.168.1.20" mono bind:value={address} error={missed} disabled={probing} oninput={() => (missed = null)} />
            <Button size="small" type="submit" disabled={probing || !address.trim()}>{tx('link', 'start.add.add')}</Button>
          </form>
        </section>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <section class="pass">
          <div><h3>{g('accounts.yourOtherDevices')}</h3><p>{g('accounts.accountsAndPairedConsolesTravel')}</p></div>
          <Button icon="suite" disabled={!ps.accounts.length} onclick={() => go('send')}>{g('accounts.sendToADevice')}</Button>
          <Button icon="telecharger" onclick={() => go('receive')}>{g('accounts.receiveFromAnotherDevice')}</Button>
        </section>
      </div>
    {:else if page === 'send'}
      <div class="one">
        <h2>{g('send.sendToADevice')}</h2>
        <p>{g('send.goTogetherEncryptedOverYour', { x: what })}</p>
        <h3>{g('send.devicesWaiting')}</h3>
        {#if waiting.length}
          <div class="rows">{#each waiting as d (d.address)}<button type="button" class="row" onclick={() => ((to = d), (code = ''), go('code'))}><Icon name={/tv|webos/.test(d.platform) ? 'tv' : 'laptop'} /><span>{d.name}<small>{psPlatform(d.platform)}</small></span><Icon name="suite" /></button>{/each}</div>
        {:else}<p role="status">{g('send.noDeviceWaiting')}</p>{/if}
        <p class="aid">{g('send.onTheTvOrThe')}</p>
        <div class="acts"><Button onclick={() => go('list')}>{g('common.back')}</Button></div>
      </div>
    {:else if page === 'code' && to}
      <form class="one" onsubmit={(e) => (e.preventDefault(), send())}>
        <h2>{g('send.enterTheCodeShownOn', { a: to.name })}</h2>
        <Digits label={g('send.n6DigitCode')} of={6} bind:value={code} {error} disabled={sending} oninput={() => (error = null)} />
        <div class="acts"><Button kind="primary" type="submit" disabled={sending || code.length < 6}>{g('send.send')}</Button><Button disabled={sending} onclick={() => go('send')}>{g('common.back')}</Button></div>
      </form>
    {:else if page === 'sent' && to}
      <div class="one">
        <h2>{g('send.accountsAndConsolesSentTo', { a: to.name })}</h2>
        <p>{g('send.nothingToRedoThereThe')}</p>
        <div class="acts"><Button kind="primary" onclick={() => leave()}>{g('common.close')}</Button></div>
      </div>
    {:else if page === 'receive'}
      <div class="one">
        <h2>{g('receive.receiveFromAnotherDevice')}</h2>
        <p class="code" class:dead={expired} aria-label={mine ?? undefined}>{#each (mine ?? '      ').split(' ') as part, i (i)}<span>{part}</span>{/each}</p>
        <p>{g('receive.onYourComputerOrPhone')}</p>
        {#if error}<p class="error" role="alert">{error}</p>{:else if expired}<p role="status">{g('receive.codeExpired')}</p>{:else}<p class="aid" role="timer" aria-live="off">{validity[0]}<span class="mono">{clock}</span>{validity[1] ?? ''}</p>{/if}
        <div class="acts">{#if expired}<Button kind="primary" onclick={receive}>{g('receive.newCode')}</Button>{/if}<Button onclick={() => go('list')}>{g('common.back')}</Button></div>
      </div>
    {:else}
      <div class="one">
        <h2>{received}</h2>
        <p>{g('send.nothingToRedoThereThe')}</p>
        <div class="acts"><Button kind="primary" onclick={() => leave()}>{g('common.close')}</Button></div>
      </div>
    {/if}
  </div>
</Surface>

<style>
  :global(.at-dialog > .surface.ps-shelf) {
    width: min(900px, 100% - 40px);
    max-height: min(720px, 100% - 24px);
    padding: 0;
    overflow: auto;
  }
  .sheet {
    position: relative;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 26px 44px;
    padding: 30px 40px 34px;
  }
  header,
  .pass,
  .two > .error {
    grid-column: 1/-1;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h3 {
    font-size: 16px;
    font-weight: 620;
    font-stretch: 100%;
    letter-spacing: 0;
    margin-bottom: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 62px;
    padding: 8px 0;
    border-top: 1px solid var(--kn-line);
  }
  li > div {
    flex: 1;
    min-width: 0;
  }
  li > :global(.kn-pic) {
    color: var(--kn-muted);
  }
  small {
    display: block;
    color: var(--kn-muted);
    font-size: 14.5px;
    line-height: 1.35;
  }
  .ask {
    color: var(--kn-text);
  }
  .danger :global(.kn-bt) {
    color: var(--kn-bad);
  }
  .stele {
    font-size: 42px;
  }
  section > :global(.kn-bt) {
    margin-top: 10px;
  }
  .rename {
    flex: 1;
    min-width: 0;
    height: 44px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--kn-r-field);
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
  }
  .address {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    margin-top: 12px;
  }
  .address > :global(:first-child) {
    flex: 1;
  }
  .pass {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    padding: 20px 22px;
    border-radius: 14px;
    background: var(--kn-band);
  }
  .pass > div {
    flex: 1 1 260px;
    margin-right: 14px;
  }
  .pass h3 {
    margin: 0 0 4px;
  }
  .pass p {
    font-size: 15px;
    color: var(--kn-text-second);
  }
  .pass > :global(.kn-bt) {
    margin: 0;
  }
  .one {
    max-width: 620px;
    margin: 0 auto;
    padding: 44px 40px 38px;
  }
  .one h2 {
    font-size: 28px;
  }
  .one > p {
    margin-top: 12px;
    color: var(--kn-text-second);
  }
  .one > h3 {
    margin-top: 24px;
  }
  .one > .aid {
    font-size: 15px;
    color: var(--kn-muted);
  }
  .one > .error,
  .two > .error {
    color: var(--kn-bad);
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 22px;
  }
  .rows {
    display: grid;
    margin-top: 6px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 56px;
    padding: 0 16px;
    font-size: 17px;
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
  .row:only-child {
    border-radius: 12px;
  }
  .row:hover {
    background: color-mix(in srgb, var(--kn-text) 6%, transparent);
  }
  .row span {
    flex: 1;
  }
  .one > .code {
    display: flex;
    gap: 0.45em;
    margin: 26px 0 22px;
    font: 500 82px/1 var(--kn-font-mono);
    letter-spacing: -0.05em;
    color: var(--kn-text);
    min-height: 1em;
  }
  .code.dead {
    opacity: 0.3;
  }
  .mono {
    font-family: var(--kn-font-mono);
    color: var(--kn-text);
  }
  @media (max-width: 760px) {
    .two {
      grid-template-columns: 1fr;
      padding: 24px;
    }
  }
</style>
