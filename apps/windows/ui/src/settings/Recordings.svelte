<!-- « Enregistrements » : ce que l'ordinateur garde, et ses dernières vidéos. Une vidéo se télécharge, puis se lit. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Icon } from '$cristal'
  import { lang } from '$cristal/texts'
  import { duration, invoke, listen } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import type { StationSettings, Video } from './station.svelte'

  let { room, station, readonly = false }: { room: Room; station: StationSettings; readonly?: boolean } = $props()
  const T = page.text
  const DAYS = [7, 30, 90, 0]
  const r = $derived(station.all?.recordings ?? null)
  const files = $derived(station.videos?.files ?? null)
  let removing = $state<string | null>(null)
  let choosing = $state(false)
  /** Une vidéo en chemin : sa part, de 0 à 1 ; `null` : le réseau est coupé, elle reprendra. */
  let going = $state<{ name: string; part: number; waiting: boolean } | null>(null)
  let there = $state<string[]>([])
  const size = (b: number) => (b >= 1e9 ? `${(b / 1e9).toLocaleString(lang(), { maximumFractionDigits: 1 })} ${t('settings.gb')}` : `${Math.max(1, Math.round(b / 1e6))} ${t('settings.mb')}`)

  /** « Hier, 21:14 », « 20 décembre, 15:02 ». */
  function title(at: number) {
    const d = new Date(at * 1000)
    const days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86_400_000)
    const l = lang() === 'en' ? 'en-GB' : 'fr'
    const day = days < 2 ? new Intl.RelativeTimeFormat(l, { numeric: 'auto' }).format(-days, 'day') : d.toLocaleDateString(l, { day: 'numeric', month: 'long' })
    return `${day}, ${d.toLocaleTimeString(l, { hour: '2-digit', minute: '2-digit' })}`.replace(/^./, (x) => x.toUpperCase())
  }
  /** « Aujourd'hui », dans les mots du système. */
  const today = $derived(new Intl.RelativeTimeFormat(lang(), { numeric: 'auto' }).format(0, 'day').replace(/^./, (x) => x.toUpperCase()))

  onMount(() => {
    void station.readVideos()
    void invoke<string[]>('recordings_here', { id: room.computer.id }).then((l) => (there = l), () => {})
    const off = listen<{ id: string; name: string; part: number; waiting: boolean }>('recording-progress', (p) => {
      if (p.id === room.computer.id && going?.name === p.name) going = p
    })
    return () => void off.then((f) => f())
  })
  async function download(v: Video) {
    going = { name: v.name, part: 0, waiting: false }
    try {
      if (await invoke<boolean>('recording_download', { id: room.computer.id, name: v.name })) there = [...there, v.name]
      station.error = ''
    } catch (e) {
      station.error = String(e)
      void station.readVideos()
    } finally {
      going = null
    }
  }
  const read = (v: Video) => invoke('recording_open', { id: room.computer.id, name: v.name }).catch((e) => (station.error = String(e)))
</script>

{#if r}
  <Scene kind="videos" name={room.computer.name} here={String(page.names.moi)} v={{ gardervid: Math.max(0, DAYS.indexOf(r.keep_days)), enreg: r.allowed ? 1 : 0 }} x={{ s: { jours: today }, t: { v: { gardervid: [0, 1, 2, 3].map((i) => T(`value.gardervid.${i}`)) } } }} />
  {#if room.codec === 'pyrowave' || room.codec === 'av1'}<p class="rg-av bloc-av">{T('videos.format')}</p>{/if}
  <ul class="rg-ls" class:is-off={readonly} inert={readonly}>
    <Row id="enreg" on={r.allowed} onchange={(allowed) => station.put('recordings', { allowed })} />
    <Row id="gardervid"><Choice label={T('setting.gardervid.label')} options={DAYS.map((value, i) => ({ value, label: T(`value.gardervid.${i}`) }))} value={r.keep_days} onpick={(keep_days) => station.put('recordings', { keep_days })} /></Row>
    <Row id="dossier" help={!r.custom_folder && station.videos?.free != null ? T('setting.dossier.help', { place: size(station.videos.free) }) : [r.folder, station.videos?.free != null && t('settings.free_space', { size: size(station.videos.free) })].filter(Boolean).join(' · ')}>
      {#if choosing}
        <!-- svelte-ignore a11y_autofocus -->
        <form onsubmit={(e) => (e.preventDefault(), (choosing = false), void station.put('recordings', { folder: new FormData(e.currentTarget).get('folder') }))}>
          <input class="kn-field mono" name="folder" aria-label={T('setting.dossier.label')} value={r.custom_folder ? r.folder : ''} placeholder={r.folder} autocomplete="off" spellcheck="false" autofocus />
          <Button size="small" type="submit">{t('common.ok')}</Button>
        </form>
      {:else}<Button size="small" onclick={() => (choosing = true)}>{T('button.dossier.label')}</Button>{/if}
    </Row>
  </ul>
  <h3 class="rg-gt">{T('videos.titre')}</h3>
  <ul class="rg-vids">
    {#each files ?? [] as v (v.name)}
      <li>
        {#if removing === v.name}
          <span>{T('videos.confirme')}</span>
          <Button size="small" onclick={() => ((removing = null), void station.removeVideo(v.name))}>{T('videos.supprimer')}</Button>
          <Button size="small" kind="bare" onclick={() => (removing = null)}>{T('videos.annuler')}</Button>
        {:else}
          <i class="rg-min"><Icon name="recordings" /></i>
          <span>
            <b title={v.name}>{v.modified ? title(v.modified) : v.name.replace(/\.mp4$/i, '')}</b>
            <small role={going?.name === v.name ? 'status' : undefined}>
              {#if going?.name === v.name}{going.waiting ? t('settings.waiting_network') : `${Math.round(going.part * 100)} %`}
              {:else}{[v.in_progress ? t('settings.recording_now') : v.duration_ms && duration(Math.round(v.duration_ms / 1000)), size(v.size)].filter(Boolean).join(' · ')}{/if}
            </small>
          </span>
          {#if going?.name === v.name}
            <Button size="small" onclick={() => invoke('recording_stop', { id: room.computer.id })}>{T('videos.annuler')}</Button>
          {:else if !v.in_progress}
            {#if there.includes(v.name)}<button type="button" class="o-ic" aria-label="{T('videos.lire')}, {v.name}" title={T('videos.lire')} onclick={() => read(v)}><Icon name="lire" /></button>
            {:else}<button type="button" class="o-ic" disabled={!!going} aria-label="{T('videos.telecharger')}, {v.name}" title={T('videos.telecharger')} onclick={() => download(v)}><Icon name="telecharger" /></button>{/if}
            <button type="button" class="o-ic" disabled={readonly} aria-label="{T('videos.supprimer')}, {v.name}" title={T('videos.supprimer')} onclick={() => (removing = v.name)}><Icon name="corbeille" /></button>
          {/if}
        {/if}
      </li>
    {:else}{#if files}<li class="d2">{T('videos.vide')}</li>{/if}{/each}
  </ul>
{/if}
