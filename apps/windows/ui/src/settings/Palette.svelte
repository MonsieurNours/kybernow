<!--
  Ctrl+K : un ordinateur, une console, un jeu, un réglage, une action. Tout au clavier, hors session seulement. Les
  derniers choix restent sur ce PC. Rien ne part sur le réseau : tout ce qui se trouve ici est déjà dans l'app.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Icon, Surface, type IconName } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { known, tx } from '$cristal/texts'
  import { marker } from '../../../../../brand/v3/produits/web/mouvement.js'
  import { available } from '../cristal/available.svelte'
  import { canBorrow } from '../cristal/loans.svelte'
  import TitleArt from '../cristal/TitleArt.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { plain, steady, titles, type Title } from '../cristal/titles.svelte'
  import { friendStateText, invoke, values, watchRight, type Computer, type Friend, type MicSettings, type PsConsole, type WatchWords } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { page } from './page.svelte'
  import { ABSENT, APP, hasRubric, MINE, missing, THEIRS, type Place } from './rubrics'
  import { lastRights, lastSeen } from './station.svelte'

  export type Choice =
    /** `see` : le montrer seulement, ses propres boutons disent quoi faire. */
    | { do: 'computer'; id: string; act: 'show' | 'connect' | 'watch' | 'wake' | 'see' }
    | { do: 'friend'; id: string; borrow: boolean }
    | { do: 'console'; id: string }
    | { do: 'title'; id: string; title: Title; art: Element | null }
    | { do: 'setting'; app: boolean; at: string }
    | { do: 'action'; id: string }

  let { open, computers, friends = [], sessions = [], selected, consoles, listOf, consoleState, display = false, from, onclose, onpick }: {
    open: boolean
    computers: Computer[]
    /** Les ordinateurs d'amis, avec les droits de leur tuile. */
    friends?: Friend[]
    sessions?: string[]
    selected: Computer | null
    consoles: PsConsole[]
    /** Où est rangé un ordinateur : « Chez vous », une équipe. */
    listOf: (c: Computer) => string
    consoleState: (c: PsConsole) => string
    /** Un ordinateur sait se servir de ce PC comme écran. */
    display?: boolean
    from: () => Element | null | undefined
    onclose: () => void
    onpick: (c: Choice) => void
  } = $props()

  const S = (k: string, v = {}) => tx('link', `titles.search.${k}`, v)
  type Group = 'recents' | 'ordis' | 'titres' | 'reglages' | 'actions'
  type Item = { group: Group; id: string; name: string; detail: string; verb: string; more: string; icon?: IconName; computer?: Computer; friend?: Friend; title?: Title; choice: Choice; /** Se voit sans s'ouvrir : `detail` dit pourquoi. */ shut?: boolean }

  $effect(() => {
    if (open) for (const c of computers) void titles.read(c.id)
  })
  let mic = $state(true)
  let watchWord = $state('')
  $effect(() => {
    if (!open) return
    void invoke<MicSettings>('mic_settings').then((m) => (mic = m.devices.length > 0), () => {})
    if (computers.some((c) => watchRight(c)?.only)) void invoke<WatchWords>('share_watch_words', { name: '' }).then((w) => (watchWord = w.action), () => {})
  })
  const full = $derived(sessions.length >= values.max_sessions)
  /** Ce que fait un choix, comme le bouton de sa page : prêté, avec un problème à régler ou déjà occupé, il se montre. */
  function actOf(c: Computer): { act: 'show' | 'connect' | 'watch' | 'wake' | 'see'; verb: string } {
    if (sessions.includes(c.id)) return { act: 'show', verb: tx('link', 'home.showSession') }
    const see = { act: 'see' as const, verb: S('aller') }
    if (c.lend || c.problem || c.waking || c.info?.station?.restarting) return see
    if (c.online === false) return { act: 'wake', verb: tx('link', 'titles.reveiller') }
    if (full) return see
    if (watchRight(c)?.only) return watchWord ? { act: 'watch', verb: watchWord } : see
    return { act: 'connect', verb: S('connecter') }
  }
  const settings = (places: Place[], app: boolean, about: string, without = new Set<string>()): Item[] =>
    places.flatMap((p) => {
      const rubric = tx('settings', `section.${p.id}.title`)
      const title = p.id === 'appareil' ? page.here.moi : rubric
      return p.rows
        .filter((r) => !without.has(r) && (!(r in ABSENT) || available[ABSENT[r as keyof typeof ABSENT]]))
        .map((r) => ({ group: 'reglages', id: `rg:${app ? 'app' : 'pc'}:${p.id}:${r}`, name: tx('settings', `setting.${r}.label`, { version: '' }).trim(), detail: `${about} · ${title}`, verb: S('regler'), more: `${known('settings', `searchWords.${r}`)} ${title}`, icon: 'reglages', choice: { do: 'setting', app, at: `${p.id}:${r}` } }))
    })
  const all = $derived.by((): Item[] => {
    if (!open) return []
    const wake = tx('link', 'titles.reveiller')
    const items: Item[] = computers.map((c) => ({ group: 'ordis', id: `pc:${c.id}`, name: c.name, detail: `${tx('link', `home.states.${c.online === false ? 'offline' : 'online'}`)} · ${listOf(c)}`, verb: actOf(c).verb, more: c.os, computer: c, choice: { do: 'computer', id: c.id, act: actOf(c).act } }))
    // « Ordinateur de Camille » se trouve aussi par le nom de la machine.
    for (const f of friends) {
      const borrow = canBorrow(f) && !full
      items.push({ group: 'ordis', id: `am:${f.id}`, name: t('lend.computer_of', { host: f.owner }), detail: friendStateText(f.state) || f.computer, verb: !borrow ? S('aller') : f.state === 'busy' ? tx('settings', 'lend.ask', { h: f.owner }) : tx('settings', 'lend.borrow'), more: f.computer, friend: f, choice: { do: 'friend', id: f.id, borrow } })
    }
    for (const c of consoles) items.push({ group: 'ordis', id: `ps:${c.id}`, name: c.name, detail: consoleState(c), verb: S('jouer'), more: 'playstation console', icon: 'pad', choice: { do: 'console', id: c.id } })
    // D'un ordinateur prêté, ou montré à un invité, un titre se voit sans s'ouvrir, avec la raison écrite sous sa rangée.
    for (const c of computers.filter((c) => !watchRight(c)?.only)) {
      const v = titles.of(c.id)
      const why = !v.can_launch ? tx('link', 'titles.inviteT', { personne: c.name }) : c.lend ? `${c.name} · ${tx('link', 'titles.prete')}` : ''
      for (const x of v.titles) items.push({ group: 'titres', id: `ti:${c.id}:${x.id}`, name: x.name, detail: why || (x.game ? `${c.name} · ${x.source_text}` : c.name), verb: why ? '' : c.online === false ? wake : S('lancer'), more: `${c.name} ${x.source_text}`, computer: c, title: x, shut: !!why, choice: { do: 'title', id: c.id, title: x, art: null } })
    }
    if (selected) {
      const all = lastSeen(selected.id)
      const without = missing(selected, computers.filter((c) => c.id !== selected.id), all, lastRights(selected.id), mic, !!page.mock)
      items.push(...settings([...MINE, ...THEIRS.filter((p) => hasRubric(p.id, all))], false, selected.name, without))
    }
    items.push(...settings(APP, true, S('app')))
    const actions: [string, string, IconName][] = [['installer', tx('link', 'home.add'), 'plus'], ['rejoindre', tx('link', 'home.join'), 'code'], ...(available.extraDisplay && display ? [['ecran', tx('link', 'titles.useAsDisplay.menu'), 'ecranplus'] as [string, string, IconName]] : []), ['reglagesapp', tx('link', 'home.settings'), 'reglages'], ['compte', tx('link', 'home.accountMenu.switch'), 'accounts']]
    for (const [id, name, icon] of actions) items.push({ group: 'actions', id: `ac:${id}`, name, detail: '', verb: S('aller'), more: S(`mots.${id}`), icon, choice: { do: 'action', id } })
    return items
  })

  // ── Chercher ──────────────────────────────────────────────────────────────
  const KEY = 'kybernow.palette'
  const recents = (): string[] => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '[]')
    } catch {
      return []
    }
  }
  let query = $state('')
  let at = $state(0)
  let chosen = ''
  const groups = $derived.by((): [Group, Item[]][] => {
    const q = plain(query.trim())
    if (!q) {
      const last = recents().flatMap((id) => all.find((x) => x.id === id) ?? []).slice(0, 4)
      const rest = (g: Group, n: number) => all.filter((x) => x.group === g && !last.includes(x)).slice(0, n)
      return ([['recents', last], ['ordis', rest('ordis', 4)], ['actions', rest('actions', 3)]] as [Group, Item[]][]).filter((g) => g[1].length)
    }
    const words = q.split(/\s+/)
    const rate = (x: Item) => {
      const n = plain(x.name)
      const d = ` ${plain(`${x.detail} ${x.more}`)}`
      let sum = 0
      for (const w of words) {
        const a = n.startsWith(w) ? 0 : ` ${n}`.includes(` ${w}`) ? 1 : n.includes(w) ? 3 : d.includes(` ${w}`) ? 4 : w.length > 2 && d.includes(w) ? 6 : 99
        if (a === 99) return 99
        sum += a
      }
      return sum
    }
    const seen = new Set<string>()
    const found = new Map<Group, [number, Item[]]>()
    for (const [n, x] of all.map((x) => [rate(x), x] as const).filter((x) => x[0] < 99).sort((a, b) => a[0] - b[0])) {
      // Le même jeu sur plusieurs ordinateurs : une ligne, sauf si l'on tape son nom.
      if (x.title) {
        const k = plain(x.title.name)
        if (seen.has(k) && seen.size > 1 && n > 0) continue
        seen.add(k)
      }
      const g = found.get(x.group) ?? [n, []]
      g[1].push(x)
      found.set(x.group, g)
    }
    return [...found].sort((a, b) => a[1][0] - b[1][0]).map(([g, [, l]]) => [g, l.slice(0, g === 'reglages' ? 5 : 4)])
  })
  const flat = $derived(groups.flatMap((g) => g[1]))
  /** Le nom, coupé autour de ce qui a été tapé. */
  function cut(name: string): [string, string, string] {
    const q = plain(query.trim())
    const n = plain(name)
    const i = q && n.length === name.length ? n.indexOf(q) : -1
    return i < 0 ? [name, '', ''] : [name.slice(0, i), name.slice(i, i + q.length), name.slice(i + q.length)]
  }

  let box: HTMLElement | undefined = $state()
  async function move(to: number, jump = false) {
    if (!flat.length) return void (chosen = '')
    at = (to + flat.length) % flat.length
    const now = `${flat[at].group} ${flat[at].id}`
    if (now !== chosen) said = ''
    chosen = now
    await tick()
    const el = box?.querySelector<HTMLElement>(`#po-${at}`)
    if (!box || !el) return
    if (jump) box.querySelector(':scope > .kn-marker')?.remove()
    marker(box, el)
    const top = el.offsetTop - (at === 0 ? 40 : 0)
    if (top < box.scrollTop) box.scrollTop = top - 4
    else if (el.offsetTop + el.offsetHeight > box.scrollTop + box.clientHeight) box.scrollTop = el.offsetTop + el.offsetHeight - box.clientHeight + 6
  }
  // Une nouvelle recherche repart du haut ; des titres qui arrivent laissent le choix où il est.
  let typed = ''
  $effect(() => {
    void groups
    untrack(() => {
      const same = query === typed && open ? flat.findIndex((x) => `${x.group} ${x.id}` === chosen) : -1
      typed = query
      if (same < 0 && box) box.scrollTop = 0
      void move(Math.max(0, same), true)
    })
  })
  $effect(() => {
    if (!open) query = ''
  })
  $effect(() => {
    void query
    untrack(() => (asked++, (said = '')))
  })
  /** Une ligne, et ce qu'elle ferait : « Emprunter » devenu « Demander à… » n'est plus le même choix. */
  const aim = (x: Item | undefined) => (x ? `${x.group} ${x.id} ${x.verb}` : '')
  /** Une ligne qui vient de se poser, ou de changer d'action, ne prend pas un double appui. */
  const held = steady(() => flat.map(aim).join('\n'))
  let said = $state('')
  let asked = 0
  /** Entrée, tapée aussitôt après les lettres, attend la fin de la demi-seconde ; la ligne choisie ou son action change, elle s'annule. */
  function enter(n = ++asked, mine = aim(flat[at])) {
    if (n !== asked || !open || !mine || aim(flat[at]) !== mine) return
    if (!held()) pick(flat[at])
    else if (query.trim()) setTimeout(() => enter(n, mine), 40)
  }
  function pick(x: Item | undefined, i = at) {
    if (!x || held()) return
    if (x.shut) return void (said = x.detail)
    try {
      localStorage.setItem(KEY, JSON.stringify([x.id, ...recents().filter((id) => id !== x.id)].slice(0, 6)))
    } catch {}
    const art = box?.querySelector(`#po-${i} .art`) ?? null
    onpick(x.choice.do === 'title' ? { ...x.choice, art } : x.choice)
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      void move(at + (e.key === 'ArrowDown' ? 1 : -1))
    } else if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault()
      if (!e.repeat) enter()
    }
  }
</script>

<Surface {open} {onclose} label={S('nom')} {from} focus="input" items=".q, h3, [role=option], footer" class="palette">
  <label class="q"><Icon name="loupe" /><input type="text" role="combobox" aria-expanded="true" aria-controls="po-list" aria-autocomplete="list" aria-activedescendant={flat.length ? `po-${at}` : undefined} aria-label={S('nom')} placeholder={S('champ')} autocomplete="off" spellcheck="false" bind:value={query} onkeydown={key} /></label>
  <div role="listbox" id="po-list" aria-label={S('nom')} tabindex="-1" bind:this={box}>
    {#each groups as [g, items] (g)}
      <div role="group" aria-labelledby="pg-{g}">
        <h3 id="pg-{g}">{S(`groupes.${g}`)}</h3>
        {#each items as x (x.id)}
          {@const i = flat.indexOf(x)}
          {@const [a, b, c] = cut(x.name)}
          <!-- Le clavier passe par le champ. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div role="option" id="po-{i}" tabindex="-1" aria-selected={i === at} aria-disabled={x.shut} onpointermove={() => i !== at && move(i)} onclick={() => pick(x, i)}>
            <span class="i">{#if x.title && x.computer}<TitleArt computer={x.computer.id} title={x.title} />{:else if x.computer}<BlockThumb tint={tintOf(x.computer.id)} off={x.computer.online === false} />{:else if x.friend}<BlockThumb tint="spectre" off={x.friend.state === 'offline'} />{:else if x.icon}<Icon name={x.icon} />{/if}</span>
            <span class="n"><b>{a}{#if b}<mark>{b}</mark>{/if}{c}</b>{#if x.detail}<small>{x.detail}</small>{/if}</span>
            {#if !x.shut}<span class="v">{x.verb}<kbd>↵</kbd></span>{/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="none"><b>{S('rien', { q: query.trim() })}</b><p>{S('rienT')}</p></div>
    {/each}
  </div>
  <p class="kn-sr" role="status">{said ? said : !query.trim() ? '' : !flat.length ? S('rien', { q: query.trim() }) : flat.length === 1 ? S('countOne') : S('count', { x: flat.length })}</p>
  <footer aria-hidden="true"><span><kbd>↑</kbd><kbd>↓</kbd>{S('touches.0')}</span><span><kbd>↵</kbd>{S('touches.1')}</span><span><kbd>Esc</kbd>{S('touches.2')}</span></footer>
</Surface>

<style>
  :global(.surface.palette) {
    left: 50%;
    top: 92px;
    width: min(660px, 100vw - 40px);
    transform: translateX(-50%);
    overflow: hidden;
  }
  .q {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 64px;
    padding: 0 22px;
    border-bottom: 1px solid var(--kn-line);
    font-size: 19px;
    cursor: text;
  }
  .q :global(.kn-pic),
  h3,
  small,
  footer,
  .none p {
    color: var(--kn-muted);
  }
  .q input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: none;
    font-size: 19px;
    outline: none;
  }
  .q input::placeholder {
    color: var(--kn-muted);
    opacity: 1;
  }
  [role='listbox'] {
    position: relative;
    max-height: min(430px, 100vh - 260px);
    overflow-y: auto;
    padding: 6px 8px 10px;
    scrollbar-width: thin;
    scrollbar-color: var(--kn-line-strong) transparent;
    outline: none;
  }
  h3 {
    padding: 12px 14px 6px;
    font-size: 14px;
    font-weight: 600;
    font-stretch: 100%;
    letter-spacing: 0;
  }
  [role='option'] {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 52px;
    padding: 5px 14px;
    cursor: pointer;
    outline: none;
  }
  [role='listbox'] > :global(.kn-marker) {
    border-radius: 10px;
    background: color-mix(in srgb, var(--kn-accent) 13%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--kn-accent) 46%, transparent);
  }
  .i {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    font-size: 17px;
    color: var(--kn-text-second);
  }
  .i :global(.thumb) {
    font-size: 36px;
  }
  .i :global(.art) {
    width: 28px;
    border-radius: 4px;
    box-shadow: none;
  }
  .i :global(.art.app) {
    width: 34px;
    border-radius: 9px;
  }
  .n {
    flex: 1;
    min-width: 0;
  }
  .n b {
    font-weight: 580;
  }
  .n b,
  .n small {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 1.3;
  }
  small,
  footer {
    font-size: 14px;
  }
  mark {
    background: none;
    color: var(--kn-accent);
    font-weight: 720;
  }
  .v {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14.5px;
    color: var(--kn-text-second);
    opacity: 0;
  }
  [aria-selected='true'] > .v {
    opacity: 1;
  }
  footer {
    display: flex;
    gap: 22px;
    padding: 11px 22px;
    border-top: 1px solid var(--kn-line);
  }
  footer span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  kbd {
    font: 500 12px/1 var(--kn-font-mono);
    padding: 5px 6px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1px var(--kn-line-strong);
    margin-left: 2px;
    color: var(--kn-muted);
  }
  footer kbd + kbd {
    margin-left: -3px;
  }
  .none {
    padding: 46px 20px 50px;
    text-align: center;
  }
  .none p {
    margin-top: 4px;
  }
  @media (forced-colors: active) {
    [aria-selected='true'] {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
  }
</style>
