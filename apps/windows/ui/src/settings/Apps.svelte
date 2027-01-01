<!-- « Applications » : l'app ouverte au début des sessions de chaque appareil, et les titres montrés sur l'accueil. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Icon } from '$cristal'
  import TitleArt from '../cristal/TitleArt.svelte'
  import { titles, type Title } from '../cristal/titles.svelte'
  import { arrows } from './arrows'
  import Dropdown from './Dropdown.svelte'
  import Fold from './Fold.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import { allowed, type AppRef, type StationSettings, type TitleSetting } from './station.svelte'

  let { room, station, onlend }: { room: Room; station: StationSettings; onlend: () => void } = $props()
  const T = page.text
  onMount(() => void station.readApps())
  let chosen = $state<string | null>(null)
  const device = $derived(station.devices.find((d) => d.id === chosen) ?? station.devices[0] ?? null)
  const launch = $derived(device?.launch ?? null)
  // Les deux lanceurs que la maquette met en avant, s'ils sont là ; le reste dans la liste.
  const front = $derived(station.apps.filter((a) => /big picture|playnite/i.test(a.name)).slice(0, 2))
  const rest = $derived(station.apps.filter((a) => !front.includes(a)))
  const same = (a: AppRef) => launch?.kind === a.kind && launch.target === a.target
  const other = $derived(launch && !front.some(same) ? launch.name : null)
  const set = (a: AppRef | null) => device && station.launch(device.id, a && { kind: a.kind, target: a.target, close_at_end: launch?.close_at_end ?? true, skip_desktop: launch?.skip_desktop ?? true })
  const patch = (p: { close_at_end?: boolean; skip_desktop?: boolean }) => device && launch && station.launch(device.id, { ...launch, ...p })
  const icon = (kind: string | null) => (/phone/i.test(kind ?? '') ? 'phone' : /tablet|ipad/i.test(kind ?? '') ? 'tablet' : /tv/i.test(kind ?? '') ? 'tv' : 'laptop')

  // ── Titres ────────────────────────────────────────────────────────────────
  const SOURCES = ['steam', 'epic', 'gog', 'ubisoft', 'app'] as const
  let filter = $state('')
  let everything = $state(false)
  const kinds = $derived(SOURCES.filter((s) => station.titles.some((t) => t.source === s)))
  const found = $derived(station.titles.filter((t) => !filter || t.source === filter))
  const name = (s: string) => (s === 'app' ? T('titles.apps') : { steam: 'Steam', epic: 'Epic', gog: 'GOG', ubisoft: 'Ubisoft' }[s])
  const art = (t: TitleSetting): Title => ({ id: t.id, name: t.name, game: t.kind === 'game', source: t.source, source_text: '', image: t.image, favourite: t.favourite, when: '', drawn: titles.of(room.computer.id).titles.find((x) => x.id === t.id)?.drawn ?? { initials: t.name.slice(0, 1).toUpperCase(), tint: 7, from: '#5F6B2A', to: '#292F10' } })
</script>

{#snippet list(l: TitleSetting[], more: boolean)}
  <ul class="rg-titres" class:suite={more}>
    {#each l as t (t.id)}
      <li class:cache={!t.shown}>
        <span class="rg-jaq"><TitleArt computer={room.computer.id} title={art(t)} /></span>
        <span><b>{t.name}</b><small>{t.source === 'app' ? T('titles.app') : name(t.source)}{t.shown ? '' : ` · ${T('titles.cache')}`}</small></span>
        <button type="button" class="o-ic et" aria-pressed={t.favourite} aria-label={T('titles.fav', { a: t.name })} title={T('titles.fav', { a: t.name })} onclick={() => station.title(t, { favourite: !t.favourite })}><Icon name="etoile" /></button>
        <button type="button" class="o-ic oe" aria-pressed={t.shown} aria-label={T('titles.montre', { a: t.name })} title={T('titles.montre', { a: t.name })} onclick={() => station.title(t, { shown: !t.shown })}><Icon name={t.shown ? 'oeil' : 'oeilnon'} /></button>
      </li>
    {/each}
  </ul>
{/snippet}

<Scene kind="apps" name={room.computer.name} x={{ app: !launch ? 0 : /big picture/i.test(launch.name) ? 1 : /playnite/i.test(launch.name) ? 2 : 3, kind: icon(device?.kind ?? null), dev: device?.name ?? '', t: { apps: { liste: [T('apps.liste.0'), launch?.name ?? '', launch?.name ?? '', launch?.name ?? ''] } } }} />
{#if device}
  <div class="rg-apps">
    <div class="rg-devs" role="radiogroup" tabindex="-1" aria-label={T('apps.pour')} onkeydown={arrows}>
      {#each station.devices as d (d.id)}
        <button type="button" role="radio" aria-checked={d === device} tabindex={d === device ? 0 : -1} onclick={() => (chosen = d.id)}><Icon name={icon(d.kind)} /><span><b>{d.name}</b><small>{d.launch?.name ?? T('apps.liste.0')}</small></span></button>
      {/each}
    </div>
    <ul class="rg-ls">
      <Row id="ouvrir" large>
        <div class="rg-tuiles" role="radiogroup" tabindex="-1" aria-label={T('setting.ouvrir.label')} onkeydown={arrows}>
          <button type="button" role="radio" aria-checked={!launch} tabindex={!launch ? 0 : -1} onclick={() => set(null)}>{T('apps.liste.0')}</button>
          {#each front as a (a.target)}<button type="button" role="radio" aria-checked={same(a)} tabindex={same(a) ? 0 : -1} onclick={() => set(a)}>{a.name}</button>{/each}
          <Dropdown label={T('apps.liste.3')} options={rest.map((a) => a.name)} value={rest.findIndex(same)} onpick={(i) => set(rest[i])} role="radio" on={!!other}>{other ?? T('apps.liste.3')}</Dropdown>
        </div>
      </Row>
      <Row id="fermer" off={!launch || launch.can_close === false} on={launch?.close_at_end ?? true} onchange={(close_at_end) => patch({ close_at_end })} />
      <Row id="saufbureau" off={!launch} on={launch?.skip_desktop ?? true} onchange={(skip_desktop) => patch({ skip_desktop })} />
    </ul>
  </div>
{/if}
{#if station.all?.titles}
  {@const t = station.all.titles}
  <ul class="rg-ls rg-lt">
    <Row id="titres" on={t.show} onchange={(show) => station.put('titles', { show })} />
    {#if station.titles.length}
      <Row id="catalogue" large off={!t.show}>
        <div class="rg-tis">
          <div class="rg-chips" role="radiogroup" tabindex="-1" aria-label={T('titles.filtre')} onkeydown={arrows}>
            <button type="button" role="radio" aria-checked={!filter} tabindex={!filter ? 0 : -1} onclick={() => ((filter = ''), (everything = false))}>{T('titles.tous')}<small>{station.titles.length}</small></button>
            {#each kinds as s (s)}<button type="button" role="radio" aria-checked={filter === s} tabindex={filter === s ? 0 : -1} onclick={() => ((filter = s), (everything = false))}>{name(s)}<small>{station.titles.filter((x) => x.source === s).length}</small></button>{/each}
          </div>
          {@render list(found.slice(0, 8), false)}
          {#if found.length > 8}
            <Fold open={everything}>{@render list(found.slice(8), true)}</Fold>
            <button type="button" class="lien rg-tout" aria-expanded={everything} onclick={() => (everything = !everything)}><span>{everything ? T('titles.moins') : T('titles.tout', { x: found.length })}</span></button>
          {/if}
          <p class="rg-nb" role="status">{T('titles.compte', { x: station.titles.filter((x) => x.shown).length, y: station.titles.length })}</p>
        </div>
      </Row>
    {/if}
    <Row id="titresinv" off={!t.show}><Choice label={T('setting.titresinv.label')} options={(['none', 'favourites', 'home'] as const).map((value, i) => ({ value, label: T(`value.titresinv.${i}`) }))} value={t.guests} onpick={(guests) => station.put('titles', { guests })} /></Row>
    {#if station.all.lend}<Row id="titrespret" help={T('setting.titrespret.help', { a: allowed(station.all.lend).map((a) => a.name).join(', ') || '—' })}><Button size="small" onclick={onlend}>{T('button.titrespret.label')}</Button></Row>{/if}
  </ul>
{/if}
