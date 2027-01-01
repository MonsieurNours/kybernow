<!-- « Réglages de l'app » : ce qui vaut pour tous les ordinateurs, sur ce PC. La même ossature que ceux d'un ordinateur. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Button, Choice, Dot, Icon, Mark, theme, type Appearance } from '$cristal'
  import { lang } from '$cristal/texts'
  import { available } from '../cristal/available.svelte'
  import { appearance, setAppAppearance } from '../lib/appearance.svelte'
  import { invoke, psStatusText, type AccountView, type AppInfo, type Battery, type PsFound, type PsState, type ShortcutSheet, type ShortcutTexts, type ThisPc, type Update } from '../lib/api'
  import { sounds } from '../lib/sounds'
  import { setLang, t } from '../lib/i18n/index.svelte'
  import Accounts from './Accounts.svelte'
  import Gamepads from './Gamepads.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import { ABSENT, APP } from './rubrics'
  import Shell from './Shell.svelte'
  import ThisPcPage from './ThisPcPage.svelte'
  import './settings.css'

  let { start, update, progress, thisPc, battery, check: checkNow = false, accounts, signingIn, signInError, lastRelay, ps, onsignin, oncancelsignin, onbattery, onback, oninstall, onwelcome, onpsaccount, onpshandoff, onpair }: {
    start: string | null
    update: Update | null
    progress: number | null
    thisPc: ThisPc | null
    battery: Battery
    /** « Rechercher des mises à jour », depuis l'icône : la recherche part tout de suite. */
    check?: boolean
    accounts: AccountView[]
    signingIn: boolean
    signInError: string | null
    lastRelay: { relay: string; label: string } | null
    ps: PsState
    onsignin: (relay: string | null) => Promise<string | null>
    oncancelsignin: () => void
    onbattery: (b: Battery) => void
    onback: () => void
    oninstall: () => void
    onwelcome: () => void
    onpsaccount: () => void
    onpshandoff: () => void
    onpair: (found: PsFound) => void
  } = $props()

  const T = page.text
  const [first, aim] = untrack(() => (start ?? (checkNow ? 'majapp' : 'comptes')).split(':'))
  let at = $state(first)
  page.aim = aim ?? ''
  $effect.pre(() => {
    void lang()
    page.names = { ...page.here }
  })
  let info = $state<AppInfo | null>(null)
  let error = $state('')
  let saved = $state(0)
  const read = () => invoke<AppInfo>('app_info').then((i) => (info = i))
  onMount(() => {
    void read()
    void readShortcuts()
    if (checkNow && !update) void search()
  })
  /** Un interrupteur de l'app : montré tout de suite, remis si l'app le refuse. */
  async function flip(key: 'open_at_login' | 'sync_settings' | 'shortcuts_reminder' | 'interface_sounds', command: string, on: boolean) {
    if (!info) return
    info[key] = on
    try {
      info[key] = await invoke<boolean>(command, { on })
      saved++
    } catch (e) {
      info[key] = !on
      error = String(e)
    }
  }
  async function language(l: AppInfo['language']) {
    try {
      setLang(await invoke<string>('set_language', { language: l }))
      await Promise.all([read(), readShortcuts()])
      saved++
    } catch (e) {
      error = String(e)
    }
  }

  // ── Mises à jour ──────────────────────────────────────────────────────────
  let searching = $state(false)
  async function search(run: () => Promise<unknown> = () => invoke<Update | null>('check_update')) {
    searching = true
    error = ''
    try {
      await run()
    } catch (e) {
      error = String(e)
    } finally {
      searching = false
    }
  }
  async function channel(c: 'stable' | 'beta') {
    if (info) info.channel = c
    saved++
    await search(() => invoke('set_channel', { channel: c }))
  }

  // ── Raccourcis : la liste du cœur ─────────────────────────────────────────
  let texts = $state.raw<ShortcutTexts | null>(null)
  let sheet = $state.raw<ShortcutSheet | null>(null)
  const readShortcuts = () =>
    Promise.all([invoke<ShortcutTexts>('shortcuts_texts').then((x) => (texts = x)), invoke<ShortcutSheet | null>('shortcuts_sheet', {}).then((x) => (sheet = x))]).catch(() => {})
  const lead = $derived(page.mock ? '⌃⌥⌘' : t('shortcuts.mod_pc'))
  /** « Ctrl+Alt+Maj+D » : seule la dernière touche, les autres sont dites au-dessus. */
  const main = $derived(sheet?.sections.flatMap((s) => s.rows).filter((r) => r.keys.startsWith(lead)).map((r) => ({ ...r, key: r.keys.slice(lead.length) })) ?? [])
  const others = $derived(sheet?.sections.map((s) => ({ ...s, rows: s.rows.filter((r) => !r.keys.startsWith(lead)) })).filter((s) => s.rows.length) ?? [])

  // ── Journal ───────────────────────────────────────────────────────────────
  let writing = $state(false)
  async function send() {
    writing = true
    await invoke('share_log').catch((e) => (error = String(e)))
    writing = false
  }

  const name = (id: string) => (id === 'appareil' ? page.here.moi : T(`section.${id}.title`))
  const here = (id: string) => !(id in ABSENT) || available[ABSENT[id as keyof typeof ABSENT]]
  const groups = $derived([{ rubrics: APP.map((r) => ({ ...r, rows: r.rows.filter(here), title: name(r.id) })) }])
  const near = $derived(ps.found.filter((f) => !ps.consoles.some((c) => c.host_id === f.host_id)))
</script>

{#snippet head()}
  <div class="rg-id"><Mark product="link" /><span><b>{T('app.titre')}</b><small>{T('vautApp')}</small></span></div>
{/snippet}
{#snippet body()}
  <div class="rg-corps">
    {#if at === 'comptes'}
      <Accounts {accounts} {info} {signingIn} {signInError} {lastRelay} {onsignin} {oncancelsignin} onsync={(on) => flip('sync_settings', 'set_sync_settings', on)} />
    {:else if at === 'general'}
      <ul class="rg-ls">
        <Row id="langue"><Choice label={T('setting.langue.label')} options={[{ value: 'auto' as const, label: t('settings.like_windows') }, { value: 'fr' as const, label: 'Français' }, { value: 'en' as const, label: 'English' }]} value={info?.language ?? 'auto'} onpick={language} /></Row>
        <Row id="apparence"><Choice label={T('setting.apparence.label')} options={[{ value: 'system' as Appearance, label: t('settings.like_windows') }, { value: 'light' as Appearance, label: T('value.apparence.0') }, { value: 'dark' as Appearance, label: T('value.apparence.1') }]} value={appearance.now} onpick={(a) => (setAppAppearance(a), saved++)} /></Row>
        {#if available.sounds}<Row id="sons" on={!!info?.interface_sounds} onchange={(on) => void flip('interface_sounds', 'set_interface_sounds', on).then(() => (sounds.on = !!info?.interface_sounds))} />{/if}
        <Row id="ouverture" help={t('appsheet.open_at_login_help')} on={!!info?.open_at_login} onchange={(on) => flip('open_at_login', 'set_open_at_login', on)} />
        <Row id="accueil"><Button size="small" onclick={onwelcome}>{T('button.accueil.label')}</Button></Row>
      </ul>
    {:else if at === 'appareil'}
      <ThisPcPage {thisPc} {battery} {onbattery} onsaved={() => saved++} />
    {:else if at === 'manettes'}
      <Gamepads />
    {:else if at === 'raccourcis'}
      <p class="rg-tenez">{page.mock ? T('app.avecT') : t('settings.hold_keys')}</p>
      <ul class="rg-touches">{#each main as r (r.keys)}<li><kbd>{r.key}</kbd><span>{r.action}{#if r.when}<small>{r.when}</small>{/if}</span></li>{/each}</ul>
      {#each others as s (s.id)}
        <h3 class="rg-gt">{s.title}</h3>
        <dl class="rg-dl rg-combi">{#each s.rows as r (r.keys + r.action)}<div><dt>{r.action}{#if r.when}<small>{r.when}</small>{/if}</dt><dd class="mono">{r.keys}</dd></div>{/each}</dl>
      {/each}
      <ul class="rg-ls"><Row id="rappel" on={info?.shortcuts_reminder ?? true} title={texts?.reminder} onchange={(on) => flip('shortcuts_reminder', 'set_shortcuts_reminder', on)} /></ul>
    {:else if at === 'playstation'}
      <ul class="rg-ls">
        <Row id="psn" large>
          <ul class="rg-psn">{#each ps.accounts as a (a.id)}<li><Icon name="accounts" /><b>{a.name ?? a.id}</b><span>{t(a.consoles === 1 ? 'settings.console_one' : 'settings.console_many', { count: a.consoles })}</span></li>{/each}</ul>
          <div class="rg-bts"><Button size="small" icon="plus" onclick={onpsaccount}>{T('app.ajouterPsn')}</Button><Button size="small" kind="bare" onclick={onpshandoff}>{T('app.envoyer')}</Button></div>
        </Row>
        <Row id="consoles" large>
          <ul class="rg-psn">
            {#each ps.consoles as c (c.id)}<li><Icon name="pad" /><b>{c.name}</b><span>{c.model} · {psStatusText(c)}</span><em><Dot state="on" />{T('app.associee')}</em></li>{/each}
            {#each near as f (f.host_id)}<li><Icon name="pad" /><b>{f.name}</b><span>{f.model}{f.state === 'unknown' ? '' : ` · ${psStatusText({ status: f.state === 'ready' ? 'on' : 'standby' })}`}</span><Button size="small" onclick={() => onpair(f)}>{T('app.associer')}</Button></li>{/each}
          </ul>
        </Row>
      </ul>
    {:else if at === 'majapp'}
      <ul class="rg-ls">
        <Row id="versionapp" title="KyberNow Link {info?.version ?? ''}">
          {#if update}
            <span class="o-etat" role="status"><Dot state="waiting" />{progress !== null ? `${progress} %` : T('stationUpdate.dispo', { version: update.version })}</span>
            <Button size="small" kind="primary" disabled={progress !== null} onclick={oninstall}>{t('app.install_relaunch')}</Button>
          {:else}
            {#if !error}<span class="o-etat" role="status"><Dot state="on" />{T('app.derniere')}</span>{/if}
            <Button size="small" aria-disabled={searching} onclick={() => !searching && search()}>{T(searching ? 'stationUpdate.cherche' : 'button.versionapp.label')}</Button>
          {/if}
          {#snippet more()}{#if update?.notes}<pre class="rg-notes">{update.notes}</pre>{/if}{/snippet}
        </Row>
        <Row id="canalapp"><Choice label={T('setting.canalapp.label')} options={(['stable', 'beta'] as const).map((value, i) => ({ value, label: T(`value.canalapp.${i}`) }))} value={info?.channel ?? 'stable'} onpick={channel} /></Row>
      </ul>
    {:else}
      <div class="rg-apr"><Mark product="link" /><p><b>KyberNow Link</b><span class="mono">{[info?.version, thisPc?.os].filter(Boolean).join(' · ')}</span></p></div>
      <ul class="rg-ls"><Row id="journal"><Button size="small" disabled={writing} onclick={send}>{writing ? t('appsheet.log_preparing') : T('button.journal.label')}</Button></Row>{#if available.licences}<Row id="licences"><Button size="small">{T('button.licences.label')}</Button></Row>{/if}</ul>
    {/if}
    {#if error}<p class="p-err" role="alert">{error}</p>{/if}
  </div>
{/snippet}

<Shell app theme={theme.now} tint="spectre" {groups} bind:at {head} {body} {onback} title={name(at)} help={T(`section.${at}.help`)} {saved} />
