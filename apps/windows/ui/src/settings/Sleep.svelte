<!--
  « Veille et réveil » : ouverte même quand l'ordinateur dort, c'est de là qu'on le réveille. Le réveil ne se vante
  pas : une demande envoyée n'est pas une réussite ; seul l'ordinateur, en répondant, dit qu'il est en ligne.
-->
<script lang="ts">
  import { Button, Choice, Dot } from '$cristal'
  import { tx } from '$cristal/texts'
  import { invoke, type Computer } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Fold from './Fold.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import type { StationSettings } from './station.svelte'

  let { room, station, others, silent, onwake, onadmin, closed }: {
    room: Room
    station: StationSettings
    /** Vos autres ordinateurs : ceux qui peuvent l'appeler, ou qu'il peut appeler. */
    others: Computer[]
    /** Deux minutes sans réponse, par ordinateur. */
    silent: Record<string, boolean>
    onwake: (c: Computer) => void
    onadmin: () => void
    /** Éteint : ce qui se règle sur lui attend son retour. */
    closed: import('svelte').Snippet
  } = $props()
  const T = page.text
  const c = $derived(room.computer)
  const asleep = $derived(c.online === false)
  const ready = $derived((c.wake?.length ?? 0) > 0)
  const w = $derived(station.all?.waking ?? null)
  type State = 'repos' | 'envoi' | 'attente' | 'rien' | 'ligne'
  const stateOf = (x: Computer): State => (x.waking ? (x.wake_note ? 'attente' : 'envoi') : x.online === false && silent[x.id] ? 'rien' : 'repos')

  // ── Il dort : qui l'appelle ───────────────────────────────────────────────
  type Pick = { by: string | null; pending: boolean; text: string | null; computers: { id: string; name: string }[] }
  let pick = $state.raw<Pick | null>(null)
  $effect(() => {
    if (asleep) void invoke<Pick | null>('wake_choice', { id: c.id }).then((p) => (pick = p), () => {})
  })
  const up = $derived(others.filter((o) => o.online))
  const caller = $derived(pick?.computers.find((o) => o.id === pick?.by)?.name ?? up.at(-1)?.name ?? '')

  // ── Il est allumé : il en appelle un autre, pour essayer ──────────────────
  let trying = $state<string | null>(null)
  let error = $state('')
  const sleeper = $derived(others.find((o) => o.id === trying) ?? (w?.others !== false ? others.find((o) => o.online === false && (o.wake?.length ?? 0) > 0) : undefined))
  const trial = $derived<State | null>(!sleeper || trying !== sleeper.id ? null : sleeper.online ? 'ligne' : stateOf(sleeper))
  async function attempt(id: string) {
    trying = id
    error = ''
    await invoke('wake_from', { id, by: c.id }).catch((e) => ((error = String(e)), (trying = null)))
  }
</script>

{#snippet report(x: Computer, s: State, par: string, mine: boolean)}
  {@const v = { c: x.name, par }}
  <!-- Les mots du cœur : qui a envoyé la demande, puis la suite. -->
  {@const said = (x.wake_note ?? '').split(/(?<=\.)\s/)}
  {@const going = s === 'envoi' || s === 'attente'}
  <div class="rg-rev e-{s}">
    <div role="status">
      <Dot state={s === 'ligne' ? 'on' : going ? 'waiting' : 'off'} />
      <h4>{s === 'attente' ? said[0].replace(/\.$/, '') : T(`wake.${s}`, v)}</h4>
      <p>{s === 'repos' ? (par ? T('wake.reposT', v) : ready ? '' : T('wake.aucun')) : s === 'ligne' ? T('wake.ligneT', v) : s === 'attente' ? said.slice(1).join(' ') : s === 'rien' && said.length > 1 ? said[0] : ''}</p>
    </div>
    <Fold open={s === 'rien'}><ul class="rg-pis">{#each [0, 1, 2] as i (i)}<li>{T(`wake.pistes.${i}`)}</li>{/each}</ul></Fold>
    {#if mine && ready && s !== 'ligne'}<div class="rg-bts" class:is-off={going} inert={going}><Button kind="primary" onclick={() => onwake(x)}>{T(s === 'rien' ? 'wake.encore' : 'wake.bouton')}</Button></div>{/if}
  </div>
{/snippet}

<Scene
  kind="veille"
  name={c.name}
  here={String(page.names.moi)}
  v={{ eveille: station.all?.awake?.session === false ? 0 : 1 }}
  x={{ hors: asleep, rv: stateOf(c), nom: c.name, par: caller, t: { rev: { ligne: T('wake.ligne', { c: c.name }) } } }}
/>
{#if asleep}
  {@render report(c, stateOf(c), caller, true)}
  {#if pick?.computers.length}
    <ul class="rg-ls rg-seul">
      <Row id="reveilpar" large>
        <Choice label={T('setting.reveilpar.label')} options={[{ value: '', label: T('value.reveilpar.0') }, ...pick.computers.map((x) => ({ value: x.id, label: x.name }))]} value={pick.by ?? ''} onpick={(v) => invoke<Pick>('wake_choose', { id: c.id, by: v || null }).then((p) => (pick = p))} />
        {#if pick.text}<p class="rg-eff1">{pick.text}</p>{/if}
      </Row>
    </ul>
  {/if}
  {@render closed()}
{/if}
{#if !asleep || station.all}
  <ul class="rg-ls" class:is-off={asleep} inert={asleep}>
    <Row id="reveil"><span class="o-etat"><Dot state={ready ? 'on' : 'off'} />{t(ready ? 'settings.allowed' : 'settings.not_allowed')}</span><Button size="small" onclick={onadmin}>{T('button.reveil.label')}</Button></Row>
    {#if w && !asleep}
      <Row id="reveilpar" large><Choice label={T('setting.reveilpar.label')} options={[{ value: '', label: T('value.reveilpar.0') }, ...w.computers.map((x) => ({ value: x.id, label: x.name }))]} value={w.by ?? ''} onpick={(v) => station.put('wake/by', { computer: v || null })} /></Row>
    {/if}
    {#if w}<Row id="reveille" on={w.others} onchange={(enabled) => station.put('wake/others', { enabled })} />{/if}
    {#if sleeper && !asleep}
      <Row id="essaireveil" help={T('setting.essaireveil.help', { c: sleeper.name })} off={trial === 'attente' || trial === 'envoi'}>
        <Button size="small" onclick={() => attempt(sleeper.id)}>{T('button.essaireveil.label', { c: sleeper.name })}</Button>
        {#snippet more()}
          <Fold open={!!trial && trial !== 'repos'}>{#if trial && sleeper}{@render report(sleeper, trial, c.name, false)}{/if}</Fold>
          {#if error}<p class="rg-av" role="alert">{error}</p>{/if}
        {/snippet}
      </Row>
    {/if}
    {#if station.all?.awake}<Row id="eveille" on={station.all.awake.session} onchange={(session) => station.put('awake', { session })} />{/if}
    {#if station.all?.idle}{@const i = station.all.idle}<Row id="inactif"><Choice label={T('setting.inactif.label')} options={(i.choices ?? [0, 15, 30, 60]).map((value) => ({ value, label: value ? tx('admin', 'features.inactif.min', { n: value }) : tx('admin', 'features.inactif.choix.0') }))} value={i.minutes} onpick={(minutes) => station.put('idle', { minutes })} /></Row>{/if}
    {#if station.all?.startup}<Row id="demarrer" on={station.all.startup.with_computer} onchange={(with_computer) => station.put('startup', { with_computer })} />{/if}
  </ul>
{/if}
