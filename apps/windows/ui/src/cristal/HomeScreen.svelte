<!--
  L'accueil de la 0.90 (docs/link-ui.md, « Version 0.90 ») : l'ordinateur choisi à côté de son bloc, les autres en
  bas, le compte et les réglages en haut. Il reçoit ce que l'app sait et en tire ce qui se lit (`Hero`, `Others`) ;
  les règles sont celles d'avant la 0.90 (états, quatre ordinateurs, « Regarder », prêt, consoles, mise à jour).
-->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button, MenuItem, Surface, type IconName } from '$cristal'
  import { tx } from '$cristal/texts'
  import type { AccountView, Battery, Computer, DisplaysInfo, Found, Friend, PsConsole, PsFound, SessionPlan, Settings, ThisPc, WatchWords, WelcomeView } from '../lib/api'
  import { clock, countdown, friendStateText, invoke, listen, psAccountName, psStatusText, psTarget, slotText, stationBannerFor, values, watchRight } from '../lib/api'
  import { i18n, t } from '../lib/i18n/index.svelte'
  import AllTitles from './AllTitles.svelte'
  import { available } from './available.svelte'
  import Band from './Band.svelte'
  import Hero, { type HeroAction, type HeroFacts } from './Hero.svelte'
  import Journey from './Journey.svelte'
  import Option from './Option.svelte'
  import Others, { type Tile } from './Others.svelte'
  import StationBand from './StationBand.svelte'
  import { tintOf } from './tints.svelte'
  import TitleRow from './TitleRow.svelte'
  import { titles, type Title } from './titles.svelte'

  let {
    computers,
    discovered,
    thisPc,
    battery,
    selected,
    friends = [],
    selectedFriend = null,
    sessions = [],
    retrying,
    error,
    fresh,
    list,
    lists,
    onlist,
    onselect,
    onconnect,
    onwatch,
    onshow,
    onretry,
    onwake,
    onsettings,
    ontitle,
    planned = null,
    onunplan,
    onnotice,
    onprofile,
    onadd,
    onjoin,
    onborrow,
    onremovefriend,
    ontakeback,
    consoles = [],
    psFound = [],
    selectedConsole = null,
    psSearching = false,
    onplay,
    onpair,
    onconsolesettings,
    onchooseaccount,
    onpssearch,
    accounts = [],
    signingIn = false,
    signInLabel = null,
    onsignin,
    oncancelsignin,
    onswitch,
    onmanage,
    onsignout,
    signingOut = null,
    accountMenu = $bindable(null),
    onapp,
    onpalette,
    welcome = null,
    pairedHint = null,
    onsignup,
    onclosecard,
    onpairedlater,
    update = null,
    progress = null,
    oninstall,
    onnews,
  }: {
    computers: Computer[]
    discovered: Found[]
    thisPc: ThisPc | null
    battery: Battery
    selected: Computer | null
    friends?: Friend[]
    selectedFriend?: Friend | null
    sessions?: string[]
    retrying: boolean
    error: string | null
    /** Le texte de l'ordinateur joue son arrivée. */
    fresh: boolean
    /** Les listes d'ordinateurs : chez vous, puis chaque équipe d'un compte. Une seule : pas de choix. */
    list: string
    lists: { value: string; label: string }[]
    onlist: (v: string) => void
    onselect: (id: string, from?: HTMLElement) => void
    onconnect: (id: string) => void
    onwatch: (id: string) => void
    onshow: (id: string) => void
    onretry: (id: string) => void
    onwake: (id: string) => void
    onsettings: (id: string, rubric?: string) => void
    /** Un jeu ou une app : la session s'ouvre avec lui ; ordinateur éteint, il l'attend. */
    ontitle: (id: string, title: Title, art: Element | null) => void
    /** Le titre qui s'ouvrira quand l'ordinateur répondra. */
    planned?: { id: string; title: Title } | null
    /** « Ne plus attendre » : le titre prévu s'oublie aussi. */
    onunplan: () => void
    /** Un mot bref en bas de la fenêtre. */
    onnotice: (text: string, icon?: IconName) => void
    onprofile: (id: string, p: Settings['profile']) => void
    onadd: (found?: Found) => void
    onjoin: () => void
    onborrow: (f: Friend) => void
    onremovefriend: (id: string) => void
    ontakeback: (id: string, now: boolean) => void
    consoles?: PsConsole[]
    psFound?: PsFound[]
    selectedConsole?: PsConsole | null
    psSearching?: boolean
    onplay: (id: string) => void
    onpair: (found: PsFound) => void
    onconsolesettings: (id: string) => void
    onchooseaccount: (id: string, account: string) => void
    onpssearch: () => void
    accounts?: AccountView[]
    signingIn?: boolean
    signInLabel?: string | null
    onsignin: () => void
    oncancelsignin: () => void
    onswitch: (key: string) => void
    onmanage: (key: string) => void
    onsignout: (key: string) => void
    signingOut?: string | null
    /** Le menu du compte, ouvert ; `confirm` : la déconnexion de ce compte à confirmer. */
    accountMenu?: { confirm: string | null } | null
    onapp: () => void
    /** « Rechercher », ou Ctrl+K. */
    onpalette: () => void
    welcome?: WelcomeView | null
    pairedHint?: string | null
    onsignup: () => void
    onclosecard: () => void
    onpairedlater: () => void
    /** Une version de l'app attend. */
    update?: { version: string } | null
    progress?: number | null
    oninstall: () => void
    onnews: () => void
  } = $props()

  const h = (key: string, v = {}) => tx('link', `home.${key}`, v)
  const w = (key: string, v = {}) => tx('link', `titles.wake.${key}`, v)

  const inSession = $derived(!!selected && sessions.includes(selected.id))
  /** Quatre ordinateurs sont déjà en session : la raison est écrite sous le bouton. */
  const full = $derived(sessions.length >= values.max_sessions)

  // « Regarder » (droit d'un compte) : seul, il remplace « Se connecter ». Le mot vient du cœur.
  const watching = $derived(selected ? watchRight(selected) : null)
  let watchWord = $state('')
  $effect(() => {
    void i18n.lang
    if (!watching) return
    invoke<WatchWords>('share_watch_words', { name: '' })
      .then((x) => (watchWord = x.action))
      .catch(() => {})
  })

  // Ce que la session demandera : le calcul du cœur, revu quand l'ordinateur, ses réglages ou les écrans changent.
  let info = $state<DisplaysInfo | null>(null)
  let homeHdr = $state(false)
  let screensEpoch = $state(0)
  let asked = 0
  const displaysKey = $derived(
    selected
      ? JSON.stringify([selected.id, $state.snapshot(selected.settings), selected.info?.virtual_display?.max_screens, selected.info?.virtual_display?.available, battery, $state.snapshot(thisPc), screensEpoch])
      : null,
  )
  $effect(() => {
    const key = displaysKey
    if (!key) {
      info = null
      return
    }
    const [id, settings] = JSON.parse(key) as [string, unknown]
    const n = ++asked
    invoke<DisplaysInfo>('displays_info', { id, settings })
      .then((i) => n === asked && (info = i))
      .catch(() => {})
  })
  $effect(() => {
    void screensEpoch
    invoke<boolean>('home_hdr')
      .then((on) => (homeHdr = on))
      .catch(() => {})
  })
  onMount(() => {
    const off = listen<null>('displays', () => screensEpoch++)
    return () => off.then((f) => f())
  })

  const plan = $derived(info?.plan as SessionPlan | undefined)
  const line = $derived.by(() => {
    if (!selected || !thisPc || !info) return ''
    // L'app écrit elle-même la ligne quand elle en sait plus (« Vu hier à 23 h 10 »).
    if (info.line) return info.line
    const hdr = info.hdr_on ? '_hdr' : ''
    if (!info.virtual_display) return t('home.screens_as_is')
    if (info.count > 1) return t(`home.screens_many${hdr}`, { count: info.count })
    if (!plan) return ''
    const same = !selected.settings.custom && plan.width === thisPc.width && plan.height === thisPc.height
    return t(`home.${same ? 'screen_match' : 'screen'}${hdr}`, { width: plan.width, height: plan.height, refresh: plan.refresh })
  })

  // Le réveil. L'app sonde l'ordinateur deux minutes ; ensuite, on dit quoi vérifier. « Ne plus attendre » : la page oublie la demande.
  const waking = $derived(!!selected?.waking && !selected.online)
  let wakeOf = $state<{ id: string; state: 'asked' | 'silent' | 'left' } | null>(null)
  $effect(() => {
    const id = selected?.id
    if (!id) return
    if (waking) {
      if (wakeOf?.id !== id) wakeOf = { id, state: 'asked' }
    } else if (wakeOf?.id === id) {
      if (selected?.online) wakeOf = null
      else if (wakeOf.state === 'asked') wakeOf = { id, state: 'silent' }
      else if (wakeOf.state === 'left') wakeOf = null
    } else wakeOf = null
  })
  const wake = $derived(selected && wakeOf?.id === selected.id && wakeOf.state !== 'left' ? wakeOf.state : null)

  let now = $state(Date.now() / 1000)
  $effect(() => {
    if (!selected?.lend?.notice_at) return
    const timer = setInterval(() => (now = Date.now() / 1000), 1000)
    return () => clearInterval(timer)
  })
  const takingBack = $derived(selected?.lend?.notice_at && selected.lend.notice_at > now ? t('lend.taking_back', { time: countdown(selected.lend.notice_at, now) }) : null)
  let confirmRemove = $state<string | null>(null)
  const canBorrow = (f: Friend) => ['free', 'busy', 'password', 'unknown', 'refused'].includes(f.state)

  const profileKeys = { jeu: 'game', bureau: 'desktop', max: 'max', auto: 'auto' } as const
  const profiles = $derived((Object.keys(profileKeys) as (keyof typeof profileKeys)[]).map((value) => ({ value, label: h(`profiles.${profileKeys[value]}.name`) })))
  const limit = $derived(full ? t('common.four_at_most') : undefined)

  const stateOf = (c: Computer, busy = false) =>
    c.lend && c.online !== false
      ? c.lend.until
        ? h('states.lent', { personne: c.lend.name, heure: clock(c.lend.until) })
        : t('lend.lent_to', { name: c.lend.name })
      : c.waking && !c.online
        ? h('states.waking')
        : busy || c.online == null
          ? h('states.searching')
          : h(c.online ? (c.away ? 'states.away' : 'states.online') : 'states.offline')
  const dot = (c: Computer, busy = false) => (c.online ? 'on' : c.waking || busy || c.online == null ? 'waiting' : 'off')

  /** La première phrase dit qui a demandé ; la suite, dessous. */
  function note(text: string, asked: boolean) {
    const at = text.indexOf('. ') + 1
    return asked && at > 0 ? { strong: text.slice(0, at), text: text.slice(at + 1) } : { text }
  }

  const computerFacts = $derived.by((): HeroFacts | null => {
    const c = selected
    if (!c) return null
    const settings: HeroAction = { id: 'computer', label: h('computer'), run: () => onsettings(c.id) }
    const actions: HeroAction[] = []
    if (c.lend && c.online !== false) actions.push({ id: 'back', label: takingBack ? t('lend.take_back_now') : h('takeBack'), main: true, run: () => ontakeback(c.id, !!takingBack) }, settings)
    else if (inSession) actions.push({ id: 'show', label: h('showSession'), main: true, run: () => onshow(c.id) }, settings)
    else if (c.online === false && wake === 'asked') actions.push({ id: 'stop', label: w('stop'), run: () => (onunplan(), (wakeOf = { id: c.id, state: 'left' })) }, settings)
    else if (c.online === false && (c.wake?.length ?? 0) > 0)
      actions.push({ id: 'wake', label: wake === 'silent' ? w('encore') : tx('link', 'titles.reveiller'), icon: 'power', main: true, disabled: waking, run: () => onwake(c.id) }, wake === 'silent' ? { id: 'computer', label: w('regler'), run: () => onsettings(c.id, 'network') } : settings)
    else if (c.online === false) actions.push({ id: 'retry', label: h('retry'), main: true, disabled: retrying, run: () => onretry(c.id) }, settings)
    else if (watching?.only) actions.push({ id: 'watch', label: watchWord, main: true, disabled: full || !watchWord, why: limit, run: () => onwatch(c.id) }, settings)
    else {
      actions.push({ id: 'connect', label: h('connect'), main: true, disabled: full, why: limit, run: () => onconnect(c.id) })
      if (watching && watchWord) actions.push({ id: 'watch', label: watchWord, icon: 'oeil', disabled: full, run: () => onwatch(c.id) })
      actions.push(settings)
    }
    const custom = plan?.custom ?? false
    return {
      key: c.id,
      dot: wake === 'silent' ? 'alert' : wake === 'asked' ? 'waiting' : dot(c, retrying),
      state: wake === 'silent' ? w('rien') : wake === 'asked' ? w('etat') : stateOf(c, retrying),
      // D'où il vient, quand un compte est connecté (« Compte », « Ouvert par Léa », « Appairé »).
      system: [c.info?.os || c.os, c.origin].filter(Boolean).join(' · '),
      name: c.name,
      line: takingBack ?? (watching?.only ? '' : line),
      // Qui a envoyé la demande, puis quoi vérifier : les mots du cœur (`wake_note`), jamais « réveillé ».
      wake: wake === 'asked' && planned?.id === c.id ? { ...note(c.wake_note ?? w('moi'), true), text: tx('link', 'titles.prevu', { t: planned.title.name, n: c.name }) } : wake ? note(wake === 'asked' ? (c.wake_note ?? `${w('moi')} ${w('attente')}`) : (c.wake_note ?? w('rienT', { p: 'KyberNow', n: c.name })), wake === 'asked') : undefined,
      alert: c.problem ? t(`home.problem_${c.problem}`) : (error ?? undefined),
      actions,
      profile: watching?.only
        ? undefined
        : { value: custom ? null : c.settings.profile, options: profiles, text: h(`profiles.${custom ? 'custom' : profileKeys[c.settings.profile]}.text`), pick: (v) => onprofile(c.id, v as Settings['profile']) },
    }
  })

  const friendFacts = $derived.by((): HeroFacts | null => {
    const f = selectedFriend
    if (!f) return null
    const removing = confirmRemove === f.id
    return {
      key: f.id,
      dot: f.state === 'free' ? 'on' : f.state === 'unknown' || f.state === 'busy' ? 'waiting' : 'off',
      state: friendStateText(f.state) || h('states.searching'),
      system: f.computer,
      name: t('lend.computer_of', { host: f.owner }),
      line: removing ? t('lend.remove_confirm', { host: f.owner }) : (slotText(f.slot) ?? ''),
      alert: error ?? undefined,
      actions: removing
        ? [
            { id: 'remove', label: t('station.remove'), main: true, run: () => ((confirmRemove = null), onremovefriend(f.id)) },
            { id: 'keep', label: t('common.cancel'), run: () => (confirmRemove = null) },
          ]
        : [
            { id: 'borrow', label: f.state === 'busy' ? t('lend.ask', { host: f.owner }) : t('lend.borrow'), main: true, disabled: full || !canBorrow(f), why: limit, run: () => onborrow(f) },
            { id: 'remove', label: t('lend.remove'), run: () => (confirmRemove = f.id) },
          ],
    }
  })

  const consoleFacts = $derived.by((): HeroFacts | null => {
    const c = selectedConsole
    if (!c) return null
    const on = c.status === 'on' || c.status === 'away'
    const main: HeroAction =
      c.accounts.length === 0
        ? { id: 'pair', label: t('ps.pair'), main: true, run: () => onpair(psTarget(c)) }
        : c.in_session
          ? { id: 'show', label: h('showSession'), main: true, run: () => onshow(c.id) }
          : c.waking
            ? { id: 'play', label: t('ps.waking'), main: true, disabled: true, run: () => {} }
            : c.reaching
              ? { id: 'play', label: t('ps.connecting'), main: true, disabled: true, run: () => {} }
              : c.status === 'offline'
                ? { id: 'retry', label: h('retry'), main: true, disabled: psSearching, run: onpssearch }
                : { id: 'play', label: c.status === 'standby' ? t('ps.wake_and_play') : t('ps.play'), main: true, icon: c.status === 'standby' ? 'power' : undefined, disabled: !on && c.status !== 'standby', run: () => onplay(c.id) }
    const chosen = c.accounts.find((a) => a.id === c.chosen) ?? c.accounts[0]
    return {
      key: c.id,
      dot: c.waking || c.reaching || c.status === 'searching' || (psSearching && c.status === 'offline') ? 'waiting' : on ? 'on' : 'off',
      state: psStatusText(c),
      system: c.model,
      name: c.name,
      line: c.running_app ?? '',
      alert: error ?? undefined,
      actions: [main, { id: 'console', label: t('home.settings'), run: () => onconsolesettings(c.id) }],
      // Associée avec plusieurs comptes : celui avec lequel la console ouvre la partie.
      profile: c.accounts.length > 1 && chosen ? { value: chosen.id, options: c.accounts.map((a) => ({ value: a.id, label: psAccountName(a) })), text: '', pick: (v) => onchooseaccount(c.id, v) } : undefined,
    }
  })
  const facts = $derived(consoleFacts ?? friendFacts ?? computerFacts)

  /** « HDR » : montré seulement sur un écran HDR ; sa place définitive est dans les réglages (« Couleurs »). */
  const hdr = $derived.by(() => {
    if (selectedConsole) {
      const c = selectedConsole
      return c.accounts.length > 0 && c.model === 'PS5' && homeHdr && thisPc?.hdr ? { on: c.hdr, why: null, toggle: () => invoke('ps_set_hdr', { id: c.id, on: !c.hdr }).catch(() => {}) } : null
    }
    if (!selected || watching?.only || !info?.hdr.shown) return null
    const c = selected
    const on = info.hdr.available && (c.settings.hdr ?? true)
    return { on, why: info.hdr.reason, toggle: () => invoke('save_settings', { id: c.id, settings: { ...$state.snapshot(c.settings), hdr: !on } }).catch(() => {}) }
  })

  /** « Image : Auto » ou « Personnalisé » d'une console associée : ses réglages d'un geste. */
  const pictureOf = $derived(selectedConsole && selectedConsole.accounts.length > 0 ? selectedConsole : null)

  /** Les consoles du réseau pas encore associées. */
  const unpaired = $derived(psFound.filter((f) => !consoles.some((c) => c.host_id === f.host_id)))

  const tiles = $derived.by((): Tile[] => {
    const here = consoleFacts?.key ?? friendFacts?.key ?? computerFacts?.key
    const mine = computers.filter((c) => (c.account?.owner.kind === 'organization' ? c.account.owner.id : 'home') === list)
    const all: Tile[] = mine.map((c) => ({
      id: c.id,
      name: c.name,
      state: c.offer?.chip ? `${stateOf(c)} · ${t('station_offer.chip')}` : stateOf(c),
      dot: dot(c),
      picture: c.preview,
      tint: tintOf(c.id),
      off: c.online === false,
      pick: (from) => onselect(c.id, from),
    }))
    if (list === 'home') {
      for (const c of consoles) all.push({ id: c.id, name: c.name, state: c.waking ? t('ps.waking') : psStatusText(c), dot: c.status === 'on' || c.status === 'away' ? 'on' : c.status === 'searching' || c.waking ? 'waiting' : 'off', picture: null, tint: 'spectre', off: false, console: true, pick: () => onselect(c.id) })
      for (const f of friends) all.push({ id: f.id, name: t('lend.computer_of', { host: f.owner }), state: friendStateText(f.state) || f.computer, dot: f.state === 'free' ? 'on' : 'off', picture: null, tint: 'spectre', off: !canBorrow(f), pick: () => onselect(f.id) })
      for (const f of discovered) all.push({ id: `found-${f.id}`, name: f.name, state: h('nearby'), dot: 'waiting', picture: null, tint: 'spectre', off: true, pick: () => onadd(f) })
      for (const f of unpaired) all.push({ id: `found-${f.host_id}`, name: f.name, state: h('nearby'), dot: 'waiting', picture: null, tint: 'spectre', off: true, console: true, pick: () => onpair(f) })
    }
    return all.filter((x) => x.id !== here)
  })

  // Jeux et apps (docs/titres.md) : seulement l'ordinateur choisi, jamais une console ni l'ordinateur d'un ami.
  const shelfOf = $derived(available.titles && selected && !selectedConsole && !selectedFriend && !watching?.only && !selected.lend ? selected : null)
  const shelf = $derived(titles.of(shelfOf?.id))
  const rowShown = $derived(!!shelfOf && shelf.shelf !== 'hidden')
  $effect(() => {
    void i18n.lang
    if (shelfOf) void titles.read(shelfOf.id)
  })
  let allOpen = $state(false)
  let allButton: HTMLButtonElement | null = $state(null)
  $effect(() => {
    if (!rowShown) allOpen = false
  })
  function openTitle(t: Title, art: Element | null) {
    if (!shelfOf) return
    allOpen = false
    ontitle(shelfOf.id, t, art)
  }
  async function favourite(t: Title) {
    if (!shelfOf) return
    const on = !t.favourite
    const failed = await titles.favourite(shelfOf.id, t, on)
    onnotice(failed ?? tx('link', on ? 'titles.mis' : 'titles.enleve', { t: t.name }), failed ? 'non' : 'etoile')
  }
  // Les deux menus de l'accueil.
  let plusOpen = $state(false)
  let plusButton: HTMLButtonElement | null = $state(null)
  let accountButton: HTMLButtonElement | null = $state(null)
  const act = (f: () => void) => {
    plusOpen = false
    accountMenu = null
    f()
  }
  const accountName = $derived(accounts.map((a) => a.name).join(' · '))

  /** Une seule invitation au compte, la plus utile : après un ajout, sinon la carte de temps en temps. */
  const invite = $derived(accounts.length > 0 || !selected ? null : pairedHint === selected.id ? 'paired' : welcome?.card ? 'card' : null)
  const stationBand = $derived(!!selected && !selectedConsole && !selectedFriend && sessions.length === 0 && (stationBannerFor(selected, sessions) || !!selected.station_pending))

  /** Le bouton principal reçoit le focus quand l'accueil revient au clavier. */
  export async function focusMain() {
    await tick()
    document.querySelector<HTMLElement>('.hero [data-act]')?.focus({ preventScroll: true })
  }
</script>

<div class="top">
  {#if update}<span class="new"><Button kind="bare" icon="telecharger" disabled={progress !== null} onclick={oninstall}>{progress === null ? t('app.update_ready', { version: update.version }) : `${progress} %`}</Button><Button kind="bare" onclick={onnews}>{t('app.whats_new')}</Button></span>{/if}
  {#if available.palette && facts}<span class="search"><Button kind="bare" icon="loupe" aria-haspopup="dialog" aria-keyshortcuts="Control+K" onclick={onpalette}>{tx('link', 'titles.search.ouvrir')}<kbd>Ctrl K</kbd></Button></span>{/if}
  <Button kind="bare" icon="reglages" onclick={onapp}>{h('settings')}</Button>
  {#if signingIn}
    <Button kind="bare" icon="accounts" title={t('common.cancel')} onclick={oncancelsignin}>{tx('link', 'start.account.signingIn')}</Button>
  {:else if accounts.length}
    <span class="account"><Button kind="bare" icon="accounts" bind:el={accountButton} title={accountName} aria-haspopup="menu" aria-expanded={!!accountMenu} onclick={() => (accountMenu = accountMenu ? null : { confirm: null })}>{accountName}</Button></span>
  {:else if facts}
    <Button kind="bare" icon="accounts" onclick={onsignin}>{signInLabel ?? h('connectAccount')}</Button>
  {/if}
</div>

{#if facts}
  {#snippet under()}
    {#if hdr || pictureOf}<p class="hdr">{#if pictureOf}<Button size="small" icon="ecran" onclick={() => onconsolesettings(pictureOf.id)}>{tx('games', pictureOf.custom ? 'common.pictureCustom' : 'common.pictureAuto')}</Button>{/if}{#if hdr}<Button size="small" aria-pressed={hdr.on} disabled={!!hdr.why} title={hdr.why ?? undefined} onclick={hdr.toggle}>{hdr.on ? t('hdr.on') : t('hdr.off')}</Button>{/if}</p>{/if}
    {#if stationBand && selected}
      {#key selected.id}<StationBand computer={selected} />{/key}
    {:else if invite}
      <Band
        icon="accounts"
        title={tx('link', invite === 'paired' ? 'start.accountHint.findItAwayFromHome' : 'start.accountHint.findYourComputersEverywhere')}
        text={invite === 'paired' ? '' : tx('link', 'start.accountHint.onAllYourDevicesEven')}
        actions={[
          { label: signInLabel ?? h('connectAccount'), run: onsignin, main: true, disabled: signingIn },
          invite === 'paired' ? { label: tx('link', 'start.common.later'), run: onpairedlater } : { label: tx('link', welcome?.card_final ? 'start.accountHint.dontShowAgain' : 'start.common.later'), run: onclosecard },
        ]}
        link={invite === 'card' ? { label: tx('link', 'start.account.createAnAccount'), run: onsignup } : undefined}
      />
    {/if}
  {/snippet}
  <Hero {facts} titles={rowShown} {fresh} band={hdr || stationBand || invite ? under : undefined} />
  {#if shelfOf && rowShown}
    {#key shelfOf.id}<TitleRow computer={shelfOf.id} name={shelfOf.name} view={shelf} picture={shelfOf.preview} off={shelfOf.online === false} planned={planned?.id === shelfOf.id ? planned.title : null} bind:all={allButton} onopen={openTitle} onall={() => (allOpen = true)} onfavourite={favourite} onapps={() => onsettings(shelfOf.id)} />{/key}
  {/if}
{:else}
  <Journey
    page={{
      title: tx('link', 'start.emptyHome.findYourComputers'),
      lead: tx('link', 'start.emptyHome.withAKybernowAccountYour'),
      actions: signingIn
        ? [
            { label: tx('link', 'start.account.signingIn'), run: () => {}, main: true, disabled: true },
            { label: t('common.cancel'), run: oncancelsignin },
          ]
        : [
            { label: signInLabel ?? h('connectAccount'), run: onsignin, main: true },
            { label: tx('link', 'start.account.createAnAccount'), run: onsignup },
          ],
    }}
  >
    {#if error}<p class="kn-error empty-error" role="alert">{error}</p>{/if}
    <div class="or">
      <p>{tx('link', 'start.emptyHome.orWithoutAnAccount')}</p>
      <div>
        <Option icon="plus" title={h('add')} dot="waiting" text={discovered.length ? tx('link', 'start.emptyHome.isNearby', { n: discovered[0].name }) : tx('link', 'start.emptyHome.searchingThisNetwork')} onpick={() => onadd(discovered[0])} />
        {#each unpaired as c (c.host_id)}<Option icon="pad" title={c.name} dot="waiting" text={h('nearby')} onpick={() => onpair(c)} />{/each}
        <Option icon="code" title={h('join')} text={tx('link', 'start.add.someoneIsSharingOrLending')} onpick={onjoin} />
      </div>
    </div>
  </Journey>
{/if}

{#if facts}<Others {tiles} {lists} {list} {onlist} {plusOpen} onplus={() => (plusOpen = !plusOpen)} bind:plus={plusButton} />{/if}

<div class="menus">
  {#if shelfOf && rowShown}<AllTitles open={allOpen} computer={shelfOf.id} name={shelfOf.name} view={shelf} from={() => allButton} onclose={() => (allOpen = false)} onopen={openTitle} onfavourite={favourite} />{/if}
  <Surface open={plusOpen} onclose={() => (plusOpen = false)} role="menu" label={tx('link', 'titles.plus')} veil={false} from={() => plusButton} class="plus-menu">
    <MenuItem icon="plus" label={h('add')} onpick={() => act(() => onadd())} />
    <MenuItem icon="code" label={h('join')} onpick={() => act(onjoin)} />
    {#if available.extraDisplay}<MenuItem icon="ecranplus" label={tx('link', 'titles.useAsDisplay.menu')} onpick={() => act(() => {})} />{/if}
  </Surface>
  <Surface open={!!accountMenu && accounts.length > 0} onclose={() => (accountMenu = null)} role="menu" label={t('account.button', { name: accountName })} veil={false} from={() => accountButton} class="account-menu">
    {#each accounts as a (a.key)}
      <p class="who"><b>{a.name}</b><small>{a.email}</small></p>
      {#if accountMenu?.confirm === a.key}
        <p class="confirm">{t('account.sign_out_confirm', { account: a.name })}</p>
        <MenuItem icon="retour" label={h('accountMenu.signOut')} danger disabled={signingOut === a.key} onpick={() => act(() => onsignout(a.key))} />
        <MenuItem icon="non" label={t('common.cancel')} onpick={() => (accountMenu = { confirm: null })} />
      {:else}
        <MenuItem icon="accounts" label={h('accountMenu.switch')} disabled={signingIn || signingOut === a.key} onpick={() => act(() => onswitch(a.key))} />
        <MenuItem icon="reglages" label={h('accountMenu.manage')} onpick={() => act(() => onmanage(a.key))} />
        <MenuItem icon="retour" label={h('accountMenu.signOut')} disabled={signingOut === a.key} onpick={() => (accountMenu = { confirm: a.key })} />
      {/if}
    {/each}
  </Surface>
</div>

<style>
  .top {
    position: absolute;
    right: 28px;
    top: 42px;
    display: flex;
    gap: 2px;
    z-index: 7;
  }
  .new {
    display: flex;
  }
  /* Le nom et la touche sont deux éléments du bouton : le même écart qu'avec le picto. */
  .search :global(.kn-bt > span) {
    display: inline-flex;
    align-items: center;
    gap: 0.55em;
  }
  kbd {
    font: 500 12px/1 var(--kn-font-mono);
    letter-spacing: 0;
    padding: 5px 6px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    color: var(--kn-muted);
    margin-left: 2px;
  }
  .new :global(.kn-bt:first-child) {
    color: var(--kn-accent);
  }
  .hdr {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .or {
    margin-top: 28px;
    padding-top: 20px;
    border-top: 1px solid var(--kn-line);
  }
  .or > p {
    font-size: 15px;
    color: var(--kn-muted);
    margin-bottom: 10px;
  }
  .or > div {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .empty-error {
    margin-top: 14px;
  }
  /* L'ombre suit la découpe du front : elle est sur la couche, pas sur le menu. */
  .menus {
    position: absolute;
    inset: 0;
    z-index: 20;
    pointer-events: none;
  }
  .menus > :global(*) {
    pointer-events: auto;
  }
  .menus :global(.plus-menu) {
    right: 28px;
    bottom: 86px;
    width: 326px;
    padding: 6px;
  }
  .menus :global(.account-menu) {
    right: 28px;
    top: 92px;
    width: 270px;
    padding: 6px;
  }
  .who {
    padding: 10px 14px 12px;
    margin-bottom: 4px;
    border-bottom: 1px solid var(--kn-line);
  }
  .who b,
  .who small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who small {
    color: var(--kn-muted);
    font-size: 14.5px;
  }
  .confirm {
    padding: 8px 14px;
    font-size: 14.5px;
    color: var(--kn-text-second);
  }
</style>
