<!-- Les enregistrements (docs/enregistrement.md) : lancer ou arrêter, où ils vont, combien de temps on les garde, et les revoir. -->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Button, Choice, Dot, Icon, Toggle } from '$cristal'
  import { api, type RecordingFile, type RecordingView } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { Generation, poll } from '../lib/poll'
  import { elapsedNow, fileDate, fileDuration, fileSize, freeSpace, recordingClock } from '../lib/recording'
  import { errorText, notify } from '../lib/store.svelte'
  import Confirm from './Confirm.svelte'
  import Row from './Row.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  let view = $state<RecordingView | null>(null)
  let received = $state(Date.now())
  let now = $state(Date.now())
  let busy = $state(false)
  let folder = $state<string | null>(null)
  let input: HTMLInputElement | null = $state(null)
  let playing = $state<string | null>(null)
  let deleting = $state<string | null>(null)
  const active = $derived(!!view?.state?.active)
  const writes = new Generation()

  function show(v: RecordingView) {
    view = v
    received = now = Date.now()
  }
  // Toutes les 3 s pendant un enregistrement, sinon toutes les 10 s ; un changement rend périmé le relevé parti avant lui.
  async function load() {
    const at = writes.current()
    const v = await api.recording()
    if (!busy && writes.fresh(at)) show(v)
  }
  $effect(() => poll(load, active ? 3000 : 10_000, { immediate: false }))
  $effect(() => {
    if (!active) return
    const timer = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(timer)
  })
  onMount(() => void load().catch((e) => notify('error', errorText(e))))

  async function run(call: () => Promise<RecordingView>, done?: string): Promise<boolean> {
    busy = true
    writes.bump()
    try {
      show(await call())
      if (done) notify('ok', done)
      return true
    } catch (e) {
      notify('error', errorText(e))
      return false
    } finally {
      busy = false
    }
  }
  const save = (c: Parameters<typeof api.setRecording>[0]) => run(() => api.setRecording(c), t('store.saved'))
  const record = (on: boolean) => run(async () => (await api.record(on), api.recording()))
  async function saveFolder(f: string) {
    if (await save({ folder: f })) folder = null
  }
  async function remove(f: RecordingFile) {
    if (playing === f.name) playing = null
    if (await run(() => api.deleteRecording(f.name))) deleting = null
  }
  const line = (f: RecordingFile) => [f.duration_ms != null && fileDuration(f.duration_ms), fileSize(f.size), f.in_progress && t('recordings.inProgress')].filter(Boolean).join(' · ')
</script>

<div class="w-corps">
  <Title title={t('recordings.title')} text={t('recordings.intro')} />
  {#if view}
    <div class="w-col">
      {#if view.session || active}
        <h2>{t('recordings.session')}</h2>
        <ul class="w-liste">
          <li>
            <Icon name="recordings" />
            <div><b>{view.session ?? ''}</b><small role="status">{#if active}<Dot state="alert" /> {t('recording.pill', { time: recordingClock(elapsedNow(view.state, received, now)) })}{:else if !view.settings.allowed}{t('recording.disabled')}{/if}</small></div>
            {#if active}<Button size="small" disabled={busy} onclick={() => record(false)}>{t('recordings.stop')}</Button>
            {:else}<Button size="small" disabled={busy || !view.settings.allowed} onclick={() => record(true)}>{t('recordings.recordDevice', { device: view.session ?? '' })}</Button>{/if}
          </li>
        </ul>
      {/if}
      <h2>{t('recordings.files')}</h2>
      {#if view.files.length}
        <ul class="w-liste">
          {#each view.files as f (f.name)}
            <li>
              <Icon name="image" />
              <div>
                <b>{f.modified != null ? fileDate(f.modified) : f.name}</b><small>{line(f)}</small>
                <Confirm open={deleting === f.name} {busy} text={t('recordings.confirmDelete')} yes={a('common.delete')} onyes={() => remove(f)} oncancel={() => (deleting = null)} />
              </div>
              <Button size="small" aria-expanded={playing === f.name} onclick={() => (playing = playing === f.name ? null : f.name)}>{t(playing === f.name ? 'recordings.close' : 'recordings.play')}<span class="kn-sr"> {f.name}</span></Button>
              <Button size="small" kind="bare" icon="telecharger" href={api.recordingFileUrl(f.name, true)} download={f.name}>{t('recordings.download')}</Button>
              <button type="button" class="o-ic" aria-label="{a('common.delete')} {f.name}" disabled={busy || f.in_progress} onclick={() => (deleting = f.name)}><Icon name="corbeille" /></button>
              <!-- svelte-ignore a11y_media_has_caption -->
              {#if playing === f.name}<video class="w-film" controls autoplay preload="metadata" src={api.recordingFileUrl(f.name)}></video>{/if}
            </li>
          {/each}
        </ul>
      {:else}<p class="w-note">{t('recordings.none')}</p>{/if}
      <h2>{t('recordings.settings')}</h2>
      <ul class="w-liste reg">
        <Row title={t('recordings.allow')} text={t('recordings.allowHelp')}><Toggle label={t('recordings.allow')} on={view.settings.allowed} disabled={busy} onchange={(v) => save({ allowed: v })} /></Row>
        <Row title={t('recordings.folder')} text={view.settings.folder} notes={[view.free != null && freeSpace(view.free)]}>
          {#snippet below()}
            {#if folder !== null}
              <form class="w-change" onsubmit={(e) => (e.preventDefault(), folder?.trim() && saveFolder(folder.trim()))}>
                <label class="field"><span class="kn-sr">{t('recordings.folder')}</span><input class="kn-code-text" bind:this={input} bind:value={folder} spellcheck="false" autocomplete="off" /></label>
                <div class="act">
                  <Button type="submit" size="small" disabled={busy || !folder.trim()}>{a('common.save')}</Button>
                  {#if view?.settings.custom_folder}<Button size="small" disabled={busy} onclick={() => saveFolder('')}>{t('recordings.defaultFolder')}</Button>{/if}
                  <Button size="small" kind="bare" onclick={() => (folder = null)}>{a('common.cancel')}</Button>
                </div>
              </form>
            {/if}
          {/snippet}
          {#if folder === null}<Button size="small" disabled={busy} onclick={() => ((folder = view!.settings.folder), tick().then(() => input?.focus()))}>{a('common.edit')}<span class="kn-sr"> : {t('recordings.folder')}</span></Button>{/if}
        </Row>
        <Row title={t('recordings.keep')} text={t('recordings.keepHelp')}>
          <Choice label={t('recordings.keep')} options={[['7', 'days7'], ['30', 'days30'], ['90', 'days90'], ['0', 'forever']].map(([value, k]) => ({ value, label: t(`recordings.${k}`) }))} value={String(view.settings.keep_days)} disabled={busy} onpick={(v) => save({ keep_days: Number(v) })} />
        </Row>
      </ul>
    </div>
  {/if}
</div>
