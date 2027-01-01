<!--
  Ajouter un ordinateur : la liste du réseau d'abord, puis un code à comparer sur son écran. Sinon un lien, une adresse,
  un compte, un code reçu. L'accès au nom d'un compte passe toujours par l'empreinte, à comparer avec Admin.
-->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { CodeTiles, Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { tx } from '$cristal/texts'
  import Thumb from '../cristal/Thumb.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { invoke, sameComputer, samePrint, values, type Candidate, type Computer, type Found, type LendInvite, type PsFound } from '../lib/api'
  import { sounds } from '../lib/sounds'
  import { t } from '../lib/i18n/index.svelte'
  import Entry from './Entry.svelte'
  import Groups from './Groups.svelte'
  import Line from './Line.svelte'
  import { Settled } from './settled'
  import type { Look } from './look.svelte'
  import Stage from './Stage.svelte'
  import Wait from './Wait.svelte'

  type View = 'list' | 'code' | 'declined' | 'expired' | 'link' | 'address' | 'check' | 'wrong' | 'credentials' | 'friend' | 'added' | 'password' | 'reinstalled'
  export type Start = { kind: 'list' } | { kind: 'found'; found: Found } | { kind: 'address'; host: string } | { kind: 'password' | 'reinstalled'; computer: Computer }

  let { start, discovered, computers, onclose, onadded, onfriend, onlend, onaccount, onjoin, onconsole, onconsolefound, onconnect }: {
    start: Start
    discovered: Found[]
    computers: Computer[]
    onclose: () => void
    /** Ajouté : l'accueil le choisit déjà, derrière cette page. */
    onadded: (id: string) => void
    onfriend: (id: string) => void
    /** Le lien collé est celui d'un prêt : sa page compare l'empreinte. */
    onlend: (link: string, invite: LendInvite) => void
    onaccount: () => void
    onjoin: () => void
    onconsole: () => void
    onconsolefound: (f: PsFound) => void
    onconnect: (id: string) => void
  } = $props()

  const f = (k: string, v = {}) => tx('link', `start.${k}`, v)
  const first = untrack(() => start)
  const known = first.kind === 'password' || first.kind === 'reinstalled' ? first.computer : null
  let view = $state<View>(first.kind === 'found' ? 'code' : first.kind)
  let candidate = $state.raw<Candidate | null>(first.kind === 'found' ? of(first.found) : known ? { host: known.host, port: known.port, name: known.name, fingerprint: known.fingerprint, fingerprint_short: known.fingerprint_short } : null)
  let error = $state<string | null>(null)
  let working = $state(false)
  let added = $state<string | null>(null)
  const name = $derived(candidate?.name || candidate?.host || '')
  function of(x: Found): Candidate {
    return { host: x.host, port: x.port, name: x.name, fingerprint: x.fingerprint }
  }
  const near = $derived([...discovered.filter((x) => !computers.some((c) => sameComputer(c, x))).map((x) => ({ found: x, computer: null })), ...computers.filter((c) => c.online && !c.away && !c.account).map((c) => ({ found: null, computer: c }))])

  const still = new Settled()
  $effect(() => still.watch(near.map((n) => n.found?.id ?? n.computer!.id).join()))

  /** La page a changé, ou s'est fermée (Échap) : une réponse partie d'avant ne mène plus nulle part. */
  let visit = 0
  onDestroy(() => void visit++)
  function go(to: View) {
    visit++
    working = false
    if (view === 'code' && to !== 'code') stopCode()
    error = null
    old = false
    view = to
  }
  /** Comparés : le code d'une Station d'avant la 0.90, ou l'identifiant. */
  function match() {
    if (!old) return go('credentials')
    compared = true
    void askCode()
  }
  /** `null` : elle ne concerne plus cette page. */
  async function run<T>(work: () => Promise<T>): Promise<T | undefined | null> {
    const mine = visit
    working = true
    error = null
    try {
      const v = await work()
      return mine === visit ? v : null
    } catch (e) {
      if (mine !== visit) return null
      error = String(e)
      void sounds.play('snag')
    } finally {
      if (mine === visit) working = false
    }
  }

  // ── Le code à comparer : un appel à la fois, 1,5 s après la réponse ───────
  /** Le banc des maquettes n'attend pas une seconde et demie. */
  const EVERY = import.meta.env.DEV && new URLSearchParams(location.search).has('vitrine') ? 40 : 1500
  let code = $state<string | null>(null)
  let turn = 0
  function stopCode() {
    turn++
    code = null
    invoke('pair_cancel').catch(() => {})
  }
  onDestroy(stopCode)
  /** Les quatre groupes de `candidate` ont été comparés ; `old` : ils le sont pour une Station d'avant la 0.90, avant son code. */
  let compared = false
  let old = $state(false)
  async function askCode() {
    go('code')
    const n = ++turn
    code = null
    try {
      const c = await invoke<{ state: 'ready'; code: string } | { state: 'old'; candidate: Candidate }>('pair_start', { candidate, compared })
      // Partie ailleurs entre-temps : ce code ne sert plus.
      if (n !== turn) return void invoke('pair_cancel').catch(() => {})
      if (c.state === 'old') {
        candidate = c.candidate
        go('check')
        old = seen = true
        return
      }
      code = c.code
      while (n === turn) {
        await new Promise((r) => setTimeout(r, EVERY))
        if (n !== turn) return
        const r = await invoke<string>('pair_poll')
        if (n !== turn) return
        if (r === 'pending') continue
        void sounds.play(r === 'refused' || r === 'expired' ? 'snag' : 'key')
        if (r === 'refused') return go('declined')
        if (r === 'expired') return go('expired')
        return done(r)
      }
    } catch (e) {
      if (n !== turn) return
      error = String(e)
      void sounds.play('snag')
    }
  }
  if (first.kind === 'found') void askCode()
  function choose(x: Found) {
    candidate = of(x)
    compared = false
    void askCode()
  }
  function done(id: string) {
    turn++
    added = id
    onadded(id)
    go('added')
  }

  // ── Lien, adresse ─────────────────────────────────────────────────────────
  let link = $state('')
  let host = $state(first.kind === 'address' ? first.host : '')
  async function fromLink() {
    const given = link.trim()
    const r = await run(async () => {
      const invite = await invoke<LendInvite | null>('lend_invite', { link: given }).catch(() => null)
      return { invite, c: invite ? null : await invoke<Candidate | null>('parse_link', { link: given }) }
    })
    if (r === null) return
    if (r?.invite) return onlend(given, r.invite)
    const c = r?.c
    if (!c) return void (error = f('scan.thisLinkIsntCompleteCopy'))
    // Comme un lien ouvert : seule l'adresse en est gardée. L'empreinte se lit chez l'ordinateur, et se compare.
    host = `${c.host.includes(':') ? `[${c.host}]` : c.host}:${c.port}`
    go('address')
  }
  async function paste() {
    link = (await navigator.clipboard.readText().catch(() => '')).trim() || link
  }
  /** Une console répond-elle là ? Sinon, une Station. « hôte:port » pour un autre port. */
  async function fromAddress() {
    const mine = visit
    working = true
    error = null
    const [, h, p] = /^(\[[^\]]+\]|[^:]+|[^:]*:[^:]*:.*?)(?::(\d+))?$/.exec(host.trim()) ?? [, host.trim()]
    const at = (h ?? '').replace(/^\[|\]$/g, '')
    const console = await invoke<PsFound | null>('ps_probe_address', { host: at }).catch(() => null)
    if (mine !== visit) return
    if (console) return onconsolefound(console)
    const c = await run(() => invoke<Candidate>('probe_address', { host: at, port: Number(p) || values.admin_port }))
    if (c === null) return
    if (!c) return void (error = f('address.nothingAnswersAtThisAddress'))
    candidate = c
    go('check')
    seen = true
  }

  // ── L'empreinte : lue chez l'ordinateur, jamais seulement annoncée ────────
  let seen = $state(false)
  async function look() {
    const said = candidate!
    go('check')
    seen = false
    const c = await run(() => invoke<Candidate>('probe_address', { host: said.host, port: said.port }))
    if (c === null) return
    if (!c?.fingerprint) return void (error = f('address.nothingAnswersAtThisAddress'))
    if (!samePrint(said.fingerprint, c.fingerprint)) return go('wrong')
    candidate = { ...c, name: said.name ?? c.name }
    seen = true
  }

  // ── Identifiant et mot de passe ───────────────────────────────────────────
  let user = $state(known?.user ?? '')
  let password = $state('')
  let remember = $state(true)
  async function withPassword() {
    // Gardé sans empreinte : elle se compare avant que le mot de passe parte.
    if (!candidate?.fingerprint) return look()
    const id = await run(() => invoke<string>('add_computer', { candidate, user, password }))
    if (!id) return
    if (view === 'password') {
      onadded(id)
      onconnect(id)
    } else done(id)
  }
  async function withFriend() {
    const id = await run(() => invoke<string>('lend_add', { link: null, candidate, compared: null, login: user, password, remember }))
    if (id) onfriend(id)
  }

  // ── Réinstallée : ce que l'app connaissait, ce qui répond maintenant ──────
  let now = $state.raw<Candidate | null>(null)
  let details = $state(false)
  if (known && first.kind === 'reinstalled') void invoke<Candidate>('probe_address', { host: known.host, port: known.port }).then((c) => (now = c), () => {})
  function again() {
    if (now) candidate = { ...now, name: known?.name ?? now.name }
    compared = false
    void askCode()
  }

  const dark = (at: Look['at'], beam = 0): Look => ({ at, life: 0, picture: null, beam })
  const half = $derived<Look>({ at: 'journey', life: 0.42, picture: known?.preview ?? null })
  const list = () => (first.kind === 'list' ? go('list') : onclose())
</script>

{#key view}
  {#if view === 'list'}
    <Stage look={dark('near')} wide="near" title={f('add.addAComputer')} onback={onclose} foot={f('add.addAPlaystationConsole')} onfoot={onconsole}>
      {#snippet body()}
        {#if near.length}
          <div class="list" role="group" aria-label={f('add.onThisNetwork')}>
            {#each near as n (n.found?.id ?? n.computer!.id)}
              {#if n.found}
                <Line strong title={n.found.name} dot="waiting" text={f('add.onThisNetwork')} action={f('add.add')} onpick={still.pick(() => choose(n.found!))}>{#snippet picture()}<BlockThumb off />{/snippet}</Line>
              {:else if n.computer}
                <Line disabled title={n.computer.name} dot="on" text={n.computer.info?.os || n.computer.os} note={f('add.alreadyAdded')}>{#snippet picture()}<span class="vg"><Thumb picture={n.computer!.preview} tint={tintOf(n.computer!.id)} off={false} /></span>{/snippet}</Line>
              {/if}
            {/each}
          </div>
        {/if}
        {#if !near.some((n) => n.found)}<div class="wait"><Wait text={f('add.searchingThisNetwork')} /></div>{/if}
        <h2>{f('add.notInTheList')}</h2>
        <div class="pairs">
          <Line icon="biais" title={f('add.pasteALink')} text={f('add.theOneInAdminOn')} onpick={() => go('link')} />
          <Line icon="network" title={f('add.enterAnAddress')} text={f('add.throughAVpnOrAnother')} onpick={() => go('address')} />
          <Line icon="accounts" title={f('add.connectAnAccount')} text={f('add.yourComputersArriveByThemselves')} onpick={onaccount} />
          <Line icon="code" title={f('add.joinWithACode')} text={f('add.someoneIsSharingOrLending')} onpick={onjoin} />
        </div>
      {/snippet}
    </Stage>
  {:else if view === 'code'}
    <Stage look={dark('journey', 0.35)} title={f('compareCode.compareThisCode')} lead={f('compareCode.aRequestIsShowingOn', { n: name })} onback={list} {error} actions={[error ? { label: f('compareCode.askForANewCode'), main: true, run: () => void askCode() } : { label: f('common.cancel'), run: list }, { label: f('compareCode.imNotAtTheComputer'), bare: true, run: () => void look() }]}>
      {#snippet body()}
        {#if !error}
          <div class="code"><small>{f('compareCode.thisDevicesCode')}</small><CodeTiles code={code ? `${code.slice(0, 3)} ${code.slice(3)}` : '      '} /></div>
          <Wait text={f('compareCode.waitingForYouToAccept', { n: name })} more={f('compareCode.youOnlyDoThisOnce')} />
        {/if}
      {/snippet}
    </Stage>
  {:else if view === 'declined'}
    <Stage look={dark('journey')} title={f('compareCode.theRequestWasDeclinedOn', { n: name })} lead={f('compareCode.ifThatWasAMistake')} onback={list} actions={[{ label: f('compareCode.askForANewCode'), main: true, run: () => void askCode() }, { label: f('wrongComputer.backToTheList'), run: list }]} />
  {:else if view === 'expired'}
    <Stage look={dark('journey')} title={t('add.expired')} lead={t('add.expired_text', { name })} onback={list} actions={[{ label: f('compareCode.askForANewCode'), main: true, run: () => void askCode() }, { label: f('wrongComputer.backToTheList'), run: list }]} />
  {:else if view === 'link'}
    <Stage look={dark('journey')} title={f('scan.pasteTheLink')} lead={f('scan.onTheComputerOpenAdmin')} onback={list} onsubmit={fromLink} actions={[{ label: f('common.continue'), main: true, submit: true, disabled: !link.trim() || working }, { label: f('scan.paste'), run: paste }]}>
      {#snippet body()}<Entry label={f('scan.adminLink')} mono placeholder="kybernow://" bind:value={link} {error} oninput={() => (error = null)} />{/snippet}
    </Stage>
  {:else if view === 'address'}
    <Stage look={dark('journey')} title={f('address.enterTheComputersAddress')} lead={f('address.itsShownInAdminOn')} onback={list} onsubmit={fromAddress} actions={[{ label: f('address.continue'), main: true, submit: true, disabled: !host.trim() || working }]}>
      {#snippet body()}
        <Entry label={f('address.address')} mono placeholder={values.address_example} bind:value={host} {error} oninput={() => (error = null)} />
        {#if working}<Wait text={f('address.lookingForTheComputer')} />{/if}
      {/snippet}
    </Stage>
  {:else if view === 'check'}
    <Stage look={dark('journey', 0.35)} title={f('checkComputer.isThisReally', { n: name })} lead={f('checkComputer.lookAtAdminOnThe')} onback={list} foot={f('checkComputer.adminCallsThemTheFingerprint')} {error} actions={error ? [{ label: f('common.tryAgain'), main: true, run: () => void look() }, { label: f('common.cancel'), run: list }] : [{ label: f('checkComputer.theyMatch'), main: true, disabled: !seen, run: match }, { label: f('checkComputer.theyreDifferent'), disabled: !seen, run: () => go('wrong') }]}>
      {#snippet body()}
        {#if !seen && !error}<Wait text={f('address.lookingForTheComputer')} />{/if}
        {#if seen}<div class="compare">
          <div><small>{f('checkComputer.onThisDevice')}</small><Groups fingerprint={candidate?.fingerprint_short ?? candidate?.fingerprint ?? null} /><p class="hint">{t('add.compare_admin')}</p></div>
          <div aria-hidden="true"><small>{f('checkComputer.inAdmin')}</small><!-- Jamais ce que l'ordinateur a répondu : la comparaison se fait sur son écran. --><div class="admin"><span></span><p><i></i><i></i><i></i></p><Groups small fingerprint={null} /></div></div>
        </div>{/if}
      {/snippet}
    </Stage>
  {:else if view === 'wrong'}
    <Stage look={dark('journey')} title={f('wrongComputer.dontGoAnyFurther')} lead={f('wrongComputer.thisIsntTheComputerYou')} onback={list} actions={[{ label: f('wrongComputer.backToTheList'), main: true, run: list }]} />
  {:else if view === 'credentials' || view === 'friend'}
    {@const friend = view === 'friend'}
    <Stage
      look={dark('journey', 0.7)}
      title={f('credentials.yourAccessTo', { n: name })}
      lead={f('credentials.theUsernameAndPasswordChosen')}
      onback={list}
      onsubmit={friend ? withFriend : withPassword}
      actions={[
        { label: f('credentials.addTheComputer'), main: true, submit: true, disabled: !user.trim() || !password || working },
        { label: friend ? t('add.own_account') : t('lend.with_friend'), bare: true, run: () => go(friend ? 'credentials' : 'friend') },
      ]}
    >
      {#snippet body()}
        <div class="two">
          <Entry label={f('credentials.username')} autocomplete="username" bind:value={user} />
          <Entry label={f('credentials.password')} secret autocomplete="current-password" bind:value={password} {error} help={f('credentials.thisDeviceKeepsItIn')} oninput={() => (error = null)} />
        </div>
      {/snippet}
    </Stage>
  {:else if view === 'added'}
    {@const c = computers.find((x) => x.id === added)}
    <Stage look={{ at: 'journey', life: 1, picture: c?.preview ?? null }} title={f('added.hasBeenAdded', { n: c?.name ?? name })} lead={c?.preview ? f('added.hereIsItsLatestPicture') : ''} onback={onclose} actions={[{ label: f('common.connect'), main: true, run: () => added && onconnect(added) }, { label: f('common.backToHome'), run: onclose }]}>
      {#snippet after()}
        {#if !c?.account}<div class="or"><Line icon="accounts" title={f('add.connectAnAccount')} text={f('accountHint.findItAwayFromHomeAnd')} onpick={onaccount} /></div>{/if}
      {/snippet}
    </Stage>
  {:else if view === 'password'}
    <Stage look={half} {name} dot="alert" title={f('passwordChanged.thePasswordHasChanged')} lead={f('passwordChanged.noLongerAcceptsTheOne', { n: name })} onback={onclose} onsubmit={withPassword} actions={[{ label: f('common.connect'), main: true, submit: true, disabled: !password || working }, { label: f('passwordChanged.askForAccessWithA'), run: () => void askCode() }]}>
      {#snippet body()}<div class="one"><Entry label={f('passwordChanged.newPassword')} secret autocomplete="current-password" bind:value={password} {error} help={f('credentials.thisDeviceKeepsItIn')} oninput={() => (error = null)} /></div>{/snippet}
    </Stage>
  {:else}
    <Stage look={half} {name} dot="alert" title={f('reinstalled.thisDeviceNoLongerRecognises', { n: name })} lead={f('reinstalled.thatsNormalIfYouReinstalled')} onback={onclose} actions={[{ label: f('reinstalled.iReinstalledIt'), main: true, disabled: !now, run: again }, { label: f('reinstalled.dontConnect'), run: onclose }]}>
      {#snippet body()}
        <details bind:open={details}>
          <summary>{f('reinstalled.compareBeforeAndNow')}<Icon name="bas" /></summary>
          <dl><div><dt>{f('reinstalled.before')}</dt><dd><Groups small fingerprint={known?.fingerprint_short ?? null} /></dd></div><div><dt>{f('reinstalled.now')}</dt><dd>{#if now}<Groups small fingerprint={now.fingerprint_short ?? now.fingerprint} />{/if}</dd></div></dl>
        </details>
      {/snippet}
    </Stage>
  {/if}
{/key}

<style>
  .list + .wait {
    margin-top: 16px;
  }
  .list,
  .pairs {
    display: grid;
    gap: 8px;
  }
  .pairs {
    grid-template-columns: 1fr 1fr;
  }
  h2 {
    margin: 22px 0 8px;
    font-size: 16px;
    font-weight: 600;
    font-stretch: 100%;
    letter-spacing: 0;
    color: var(--kn-text-second);
  }
  .vg {
    display: block;
    width: 64px;
    height: 38px;
  }
  .vg :global(.vg) {
    width: 64px;
    height: 38px;
  }
  .vg :global(:is(img, .ink)) {
    border-radius: 6px;
  }
  .vg :global(.thumb) {
    font-size: 22px;
    right: -6px;
    bottom: -6px;
    margin: 0;
  }
  .code {
    margin-bottom: 24px;
  }
  .code small,
  .compare small {
    display: block;
    font-size: 15px;
    color: var(--kn-muted);
    margin-bottom: 10px;
  }
  .code :global(.code) {
    font-size: 36px;
  }
  .compare {
    display: flex;
    gap: 28px;
    align-items: flex-start;
  }
  .compare > div {
    position: relative;
  }
  /* Sous l'empreinte, sans rien décaler. */
  .hint {
    position: absolute;
    top: calc(100% + 10px);
    white-space: nowrap;
    font-size: 14.5px;
    color: var(--kn-muted);
  }
  .admin {
    width: 226px;
    padding: 0 10px 10px;
    border-radius: 8px;
    background: var(--kn-band);
    box-shadow: inset 0 0 0 1px var(--kn-line);
  }
  .admin > span:first-child {
    display: block;
    height: 16px;
    margin: 0 -10px;
    border-bottom: 1px solid var(--kn-line);
  }
  .admin p {
    display: flex;
    gap: 7px;
    margin: 10px 0;
  }
  .admin p i {
    width: 34px;
    height: 5px;
    border-radius: 3px;
    background: var(--kn-line-strong);
  }
  .admin p i:nth-child(2) {
    background: var(--kn-accent);
  }
  .admin :global(.groups i) {
    box-shadow: inset 0 0 0 1px var(--kn-accent);
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
  }
  .one {
    max-width: 420px;
  }
  .or {
    margin-top: 28px;
    padding-top: 20px;
    border-top: 1px solid var(--kn-line);
  }
  summary {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    font-weight: 600;
    cursor: pointer;
    list-style: none;
  }
  summary :global(.kn-pic) {
    font-size: 13px;
    transition: rotate 0.2s;
  }
  details[open] summary :global(.kn-pic) {
    rotate: 180deg;
  }
  dl {
    display: grid;
    gap: 10px;
    padding: 8px 0 2px;
  }
  dl div {
    display: grid;
    grid-template-columns: 110px 1fr;
    align-items: center;
  }
  dt {
    color: var(--kn-muted);
  }
  dl :global(.groups) {
    font-size: 17px;
  }
</style>
