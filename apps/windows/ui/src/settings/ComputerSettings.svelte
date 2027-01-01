<!--
  « Votre ordinateur » (docs/refonte-0.90/REGLAGES.md) : à gauche ce qui vaut pour ce PC, en dessous ce qui vaut pour
  l'ordinateur et tous ses appareils, ouvert aux appareils de confiance. Un seul endroit par réglage.
-->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Dot, Icon, Surface, theme } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import { lang, tx } from '$cristal/texts'
  import { available } from '../cristal/available.svelte'
  import { tintOf } from '../cristal/tints.svelte'
  import { invoke, type Battery, type Computer, type Settings, type ThisPc } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Apps from './Apps.svelte'
  import Ask from './Ask.svelte'
  import AutoTest from './AutoTest.svelte'
  import Card from './Card.svelte'
  import Connection from './Connection.svelte'
  import Controls from './Controls.svelte'
  import Displays from './Displays.svelte'
  import Guests from './Guests.svelte'
  import Image from './Image.svelte'
  import Lend from './Lend.svelte'
  import { Room } from './model.svelte'
  import { page } from './page.svelte'
  import { ABSENT, MINE, THEIRS, type Place } from './rubrics'
  import Recordings from './Recordings.svelte'
  import Shell, { type Group } from './Shell.svelte'
  import Sleep from './Sleep.svelte'
  import Sound from './Sound.svelte'
  import { StationSettings } from './station.svelte'
  import StationUpdate from './StationUpdate.svelte'
  import './settings.css'

  let { computer, others = [], thisPc, battery, start, accountName = null, inSession = false, version, onback, onremoved, onwake, onfix }: {
    computer: Computer
    /** Les autres ordinateurs de l'app. */
    others?: Computer[]
    thisPc: ThisPc | null
    battery: Battery
    /** La rubrique à ouvrir, et le réglage à montrer après « : ». */
    start: string | null
    accountName?: string | null
    inSession?: boolean
    version: string
    onback: () => void
    onremoved: () => void
    onwake: (id: string) => void
    /** Mot de passe refusé, Station réinstallée : la page qui le règle. */
    onfix: (c: Computer) => void
  } = $props()

  const room = untrack(() => new Room(computer, thisPc, battery))
  const station = untrack(() => new StationSettings(computer.id))
  // Les rubriques d'hier, telles que les notifications et l'icône les nomment encore.
  const OLD: Record<string, string> = { profile: 'image', format: 'image', bitrate: 'image', display: 'image', audio: 'son', input: 'commandes', network: 'connexion', session: 'connexion', station: 'maj', share: 'invites', lend: 'pret', recordings: 'videos' }
  const [first, aim] = untrack(() => (start ?? 'image').split(':'))
  let at = $state(OLD[first] ?? first)
  page.aim = aim ?? ''
  let more = $state(0)
  let testing = $state<HTMLElement | null>(null)
  let silent = $state<Record<string, boolean>>({})
  let shell: ReturnType<typeof Shell>

  $effect(() => room.follow(computer))
  $effect(() => {
    room.thisPc = thisPc
    room.battery = battery
  })
  $effect(() => room.read())
  onMount(() => room.start())
  // Ce que la Station ouvre à cet appareil : relu à l'ouverture, à chaque rubrique, quand elle répond de nouveau, quand un
  // prêt commence ou finit, et au retour dans l'app (le droit vient d'être donné dans Admin).
  const offline = $derived(computer.online === false)
  const ready = $derived(!!computer.info)
  const lent = $derived(!!computer.lend)
  const reread = () => void station.read()
  $effect(() => {
    void [offline, ready, lent, at]
    untrack(reread)
  })
  // « Toujours pas de réponse » : la demande est partie, l'ordinateur n'est pas revenu.
  const was: Record<string, boolean> = {}
  $effect(() => {
    for (const c of [computer, ...others]) {
      if (c.waking || c.online) silent[c.id] = false
      else if (was[c.id]) silent[c.id] = true
      was[c.id] = !!c.waking
    }
  })

  $effect.pre(() => {
    void lang()
    page.names = { n: computer.name, c: computer.name, ...page.here, l: thisPc?.width ?? 1920, h: thisPc?.height ?? 1080, hz: thisPc?.refresh ?? 60, relais: computer.relay_label || t('relay.default') }
  })

  const T = page.text
  // ── Rubriques ─────────────────────────────────────────────────────────────
  const all = $derived(station.all)
  /** Les lignes que cet ordinateur et ce PC n'ont pas : ni montrées, ni trouvées. */
  const without = $derived.by(() => {
    const no = new Set<string>()
    const drop = (on: unknown, ...ids: string[]) => on || ids.forEach((id) => no.add(id))
    for (const [id, f] of Object.entries(ABSENT)) drop(available[f], id)
    drop(room.hasMic, 'micro')
    drop(room.mac || page.mock, 'cmd')
    drop(room.windows, 'gamma')
    if (!all) return no
    drop(all.waking, 'reveilpar', 'reveille', 'essaireveil')
    drop(all.awake, 'eveille')
    drop(all.startup, 'demarrer')
    drop(all.titles, 'titres', 'catalogue', 'titresinv', 'titrespret')
    drop(all.lend, 'titrespret')
    drop(all.lend && 'duration' in all.lend, 'duree')
    return no
  })
  const there = $derived((id: string) => !all || { ecrans: !!all.screen, invites: !!all.share, pret: !!all.lend?.available, videos: !!all.recordings }[id] !== false)
  const list = $derived((l: Place[]) => l.map((r) => ({ ...r, rows: r.rows.filter((x) => !without.has(x)), title: T(`section.${r.id}.title`) })))
  /** Pourquoi une rubrique de l'ordinateur est fermée. La veille reste ouverte quand il dort, la mise à jour a ses propres droits. */
  const why = $derived((id: string): 'hors' | 'manque' | 'pret' | '' => {
    if (!THEIRS.some((r) => r.id === id)) return ''
    if (offline) return id === 'veille' ? '' : 'hors'
    if (id === 'maj' && (station.rights?.restart || station.rights?.update)) return ''
    return !station.rights?.kind || station.rights.kind === 'open' ? '' : station.rights.kind === 'lent' ? 'pret' : 'manque'
  })
  const lock = $derived(why(at))
  /** Prêté, on peut encore le reprendre et voir ses vidéos ; les réglages de ces deux pages se lisent seulement. */
  const useful = $derived(lock === 'pret' && (at === 'pret' || at === 'videos'))
  const groups: Group[] = $derived([
    { title: page.here.moi, computer: false, rubrics: list(MINE) },
    { title: computer.name, computer: true, rubrics: list(THEIRS).filter((r) => there(r.id)).map((r) => ({ ...r, locked: !!why(r.id) })) },
  ])
  const system = $derived(computer.info?.os || computer.os)
  const admin = () => void invoke('open_admin', { id: computer.id }).catch((e) => (station.error = String(e)))
  /** Fermée faute de confiance ; sinon la Station dit elle-même pourquoi (trop ancienne, par exemple). */
  const trust = $derived(station.rights?.kind === 'not_trusted')
  const trusted = $derived(station.rights?.kind === 'open')
  let badge = $state(false)
  let badgeEl: HTMLButtonElement | undefined = $state()
  const access = $derived(T(trusted ? 'computerCard.acces' : 'computerCard.accesNon'))
</script>

<svelte:window onfocus={reread} />

{#snippet head(go: (to: string) => void)}
  <button type="button" class="rg-id" aria-current={at === 'fiche' ? 'page' : undefined} onclick={() => go('fiche')}>
    <BlockThumb tint={tintOf(computer.id)} off={offline} />
    <span><b>{computer.name}</b><small><Dot state={offline ? 'off' : 'on'} />{offline ? tx('link', 'home.states.offline') : system}</small></span>
    <Icon name="suite" />
  </button>
{/snippet}
{#snippet foot()}
  <button type="button" class="rg-adm" disabled={computer.away} title={computer.away ? t('station.via_relay') : undefined} onclick={admin}><Icon name="security" /><span><b>{T('admin')}</b><small>{T('adminT')}</small></span><Icon name="biais" /></button>
{/snippet}
{#snippet tools()}
  <!-- Ce qui ouvre ces réglages : un droit donné à cet appareil, qui se reprend dans Admin. -->
  <div class="o-conf">
    <button type="button" aria-expanded={badge} aria-haspopup="dialog" bind:this={badgeEl} onclick={() => (badge = !badge)}><Icon name="lend" /><b>{T('trust.badge')}</b></button>
    <Surface open={badge} onclose={() => (badge = false)} place="menu" veil={false} class="dalle" label={T('trust.badge')} from={() => badgeEl}><b>{T('trust.titre')}</b><p>{T('trust.texte')}</p></Surface>
  </div>
{/snippet}
{#snippet locked(lock: 'hors' | 'manque' | 'pret')}
  <div class="rg-verrou">
    <Icon name="cadenas" />
    <div>
      <b>{lock === 'hors' ? T('trust.hors') : lock === 'pret' ? t('settings.lent_now') : trust ? T('trust.manque') : station.rights?.text.replace(/\.$/, '')}</b>
      {#if lock !== 'manque' || trust}<p>{lock === 'hors' ? T('trust.horsT') : lock === 'pret' ? station.rights?.text : T('trust.manqueT')}</p>{/if}
    </div>
    {#if lock === 'manque' && !computer.away}<Button size="small" onclick={admin}>{T('admin')}</Button>{/if}
  </div>
{/snippet}
{#snippet body()}
  {#if lock}{@render locked(lock)}{/if}
  {#if station.error}<p class="rg-av bloc-av" role="alert">{station.error}</p>{/if}
  {#if station.all?.restart_pending && !lock && at !== 'maj'}<p class="rg-av bloc-av">{t('settings.restart_pending')}</p>{/if}
  <div class="rg-corps" class:is-off={!!lock && !useful} inert={!!lock && !useful}>
    {#if at === 'image'}<Image {room} ontest={(el) => (testing = el)} />
    {:else if at === 'son'}<Sound {room} />
    {:else if at === 'commandes'}<Controls {room} />
    {:else if at === 'connexion'}<Connection {room} {station} />
    {:else if at === 'ecrans'}<Displays {room} {station} />
    {:else if at === 'veille'}<Sleep {room} {station} {others} {silent} onwake={(c) => onwake(c.id)} onadmin={admin}>{#snippet closed()}{@render locked('hors')}{/snippet}</Sleep>
    {:else if at === 'apps'}<Apps {room} {station} onlend={() => shell.open('pret')} />
    {:else if at === 'invites'}<Guests {room} {station} {inSession} />
    {:else if at === 'pret'}<Lend {room} {station} readonly={!!lock} onadmin={admin} />
    {:else if at === 'videos'}<Recordings {room} {station} readonly={!!lock} />
    {:else if at === 'maj'}<StationUpdate {room} {station} {version} />
    {:else}<Card {room} {access} {accountName} {onremoved} onfix={() => onfix(computer)} onsaved={() => more++} />{/if}
  </div>
{/snippet}

<Shell
  bind:this={shell}
  theme={theme.now}
  tint={tintOf(computer.id)}
  {groups}
  bind:at
  {head}
  {foot}
  tools={THEIRS.some((r) => r.id === at) && !lock && !offline && trusted ? tools : undefined}
  {body}
  {onback}
  title={at === 'fiche' ? computer.name : T(`section.${at}.title`)}
  help={T(`section.${at}.help`)}
  scope={at === 'fiche' ? null : THEIRS.some((r) => r.id === at)}
  saved={room.saved + station.saved + more}
/>

{#if testing}
  <div class="kn rg" data-theme={theme.now} data-tint={tintOf(computer.id)}>
    <AutoTest {computer} here={page.here.lemoi} dark={theme.now === 'dark'} from={() => testing} onclose={() => (testing = null)} onapplied={(s: Settings) => room.applied(s)} />
  </div>
{/if}

{#if station.confirm}
  {@const c = station.confirm}
  <div class="kn rg" data-theme={theme.now} data-tint={tintOf(computer.id)}>
    <Ask text={c.text} onyes={c.run} onclose={() => (station.confirm = null)} />
  </div>
{/if}
