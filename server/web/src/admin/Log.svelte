<!--
  Le journal : ce qui s'est passé, en clair (le fil d'Admin, à la seconde), ou les lignes brutes des fichiers de la
  Station. « Télécharger » rassemble les fichiers des quatre sources en un seul.
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { Button, Choice, Icon } from '$cristal'
  import { api, type ActivityEvent, type LogFile } from '../lib/api'
  import { locale, t } from '../lib/i18n/index.svelte'
  import { poll } from '../lib/poll'
  import { errorText, field, kyber, loadKyber, notify, setValues, value } from '../lib/store.svelte'
  import { data, watch } from './data.svelte'
  import { kindOf, type Kind } from './events'
  import { dayTitle } from './look'
  import Pick from './Pick.svelte'
  import { a } from './text'
  import Title from './Title.svelte'

  watch(['events'], 5000)
  loadKyber()

  const SOURCES: { kinds: Kind[]; file: (n: string) => boolean }[] = [
    { kinds: ['connection', 'access', 'loan'], file: (n) => n.startsWith('kyber/') && /controller/i.test(n) },
    { kinds: ['image'], file: (n) => n.startsWith('kyber/') && /(avserver|kyav|txproto)/i.test(n) },
    { kinds: ['input'], file: (n) => n.startsWith('kyber/') && /(input|kynput)/i.test(n) },
    { kinds: ['admin'], file: (n) => n.startsWith('kybernow/') },
  ]
  let source = $state(-1)
  let raw = $state(false)
  let query = $state('')
  const match = (s: string) => s.toLowerCase().includes(query.trim().toLowerCase())

  const time = (e: ActivityEvent) => new Date(e.at * 1000).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  const lines = $derived((data.events ?? []).filter((e) => (source < 0 || SOURCES[source].kinds.includes(kindOf(e))) && match(e.text)).reverse())
  // Le plus récent en bas, comme dans un journal : on y arrive en l'ouvrant, et on y reste tant qu'on n'est pas remonté.
  let list: HTMLOListElement | null = $state(null)
  let away = false
  $effect.pre(() => {
    void lines
    away = !!list && list.scrollTop + list.clientHeight < list.scrollHeight - 20
  })
  $effect(() => {
    void lines
    if (list && !away) list.scrollTop = list.scrollHeight
  })

  // Les fichiers.
  let files = $state<LogFile[]>([])
  let file = $state('')
  let text = $state('')
  let follow = $state(true)
  let pre: HTMLPreElement | null = $state(null)
  const mine = $derived(source < 0 ? files : files.filter((f) => SOURCES[source].file(f.name)))
  $effect(() => {
    if (!mine.some((f) => f.name === file)) file = mine[0]?.name ?? ''
  })
  onMount(() =>
    poll(async () => {
      files = (await api.logs()).files
    }, 15_000),
  )
  let reading = false
  /** Une lecture à la fois ; la réponse d'un fichier quitté entre-temps est jetée (WEB-04). */
  async function tail() {
    if (!file) return void (text = '')
    if (reading) return
    const name = file
    reading = true
    try {
      const bottom = !pre || pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 20
      const got = (await api.logTail(name, 500)).text
      if (name !== file) return
      text = got
      await tick()
      if (bottom) pre?.scrollTo({ top: pre.scrollHeight })
    } catch (e) {
      if (name === file) text = errorText(e)
    } finally {
      reading = false
      if (name !== file) tail()
    }
  }
  $effect(() => {
    if (!raw) return
    void file
    untrack(tail)
    if (follow) return poll(tail, 2000, { immediate: false })
  })
  const shown = $derived(query.trim() ? text.split('\n').filter(match).join('\n') : text)

  let busy = $state(false)
  async function download() {
    busy = true
    try {
      const newest = SOURCES.flatMap((s) => files.find((f) => s.file(f.name)) ?? [])
      const parts = await Promise.all(newest.map(async (f) => `===== ${f.name}\n${(await api.logTail(f.name, 5000)).text}`))
      const url = URL.createObjectURL(new Blob([parts.join('\n\n')], { type: 'text/plain' }))
      const link = document.createElement('a')
      link.href = url
      link.download = `kybernow-station-${new Date().toISOString().slice(0, 10)}.log`
      link.click()
      setTimeout(() => URL.revokeObjectURL(url), 10_000)
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }

  const LEVELS = ['logs.controller', 'logs.avserver', 'logs.inputserver']
  const level = $derived.by(() => {
    const v = LEVELS.map((id) => value<string>(id))
    return v.every((x) => x === v[0]) ? v[0] : null
  })
  const levels = $derived([
    ...(level === 'error' ? [{ value: 'error', label: t('system.logs.levels.error') }] : []),
    { value: 'info', label: a('log.levels.0') },
    { value: 'debug', label: a('log.levels.1') },
  ])
</script>

<div class="w-corps">
  <Title title={a('log.log')} text={a('log.attachItToYourMessage')}><Button kind="primary" icon="telecharger" disabled={busy || !files.length} onclick={download}>{a('log.downloadTheLog')}</Button></Title>
  <div class="w-col plein">
    <div class="w-filtres">
      <div class="w-puces" role="group" aria-label={a('log.log')}>
        {#each SOURCES as _, i (i)}<button type="button" aria-pressed={source === i} onclick={() => (source = source === i ? -1 : i)}>{a(`log.sources.${i}`)}</button>{/each}
      </div>
      <label class="w-cher"><Icon name="chercher" /><span class="kn-sr">{a('log.searchTheLog')}</span><input type="search" placeholder={a('log.searchTheLog')} bind:value={query} /></label>
    </div>
    {#if raw}
      {#if shown.trim()}<!-- svelte-ignore a11y_no_noninteractive_tabindex --><pre class="w-code log" tabindex="0" bind:this={pre}>{shown}</pre>{:else}<p class="w-note">{a('log.nothingToShowForThis')}</p>{/if}
    {:else if lines.length}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <ol class="w-log defile" tabindex="0" aria-label={a('log.log')} bind:this={list}>{#each lines as e, i (`${e.at}-${i}`)}{#if i ? dayTitle(e.at) !== dayTitle(lines[i - 1].at) : dayTitle(e.at) !== a('eventList.today')}<li class="jour"><b>{dayTitle(e.at)}</b></li>{/if}<li class:al={e.kind === 'warn'}><time class="kn-code-text" datetime={new Date(e.at * 1000).toISOString()}>{time(e)}</time><span>{e.text}</span></li>{/each}</ol>
    {:else if data.events}<p class="w-note">{a('log.nothingToShowForThis')}</p>{/if}
    <div class="act">
      <Button size="small" onclick={() => (raw = !raw)}>{a(raw ? 'log.viewInPlainWords' : 'log.viewTheRawLines')}</Button>
      {#if raw && mine.length > 1}
        <Pick label={t('system.logs.file')} options={mine.map((f) => ({ value: f.name, label: f.name.split('/').pop()! }))} value={file} onpick={(v) => (file = v)} />
        <Button size="small" kind="bare" aria-pressed={follow} onclick={() => (follow = !follow)}>{t(follow ? 'cristal.log.pause' : 'system.logs.follow')}</Button>
      {/if}
    </div>
    {#if kyber.loaded && field(LEVELS[0])}
      <div class="w-niv">
        <div><b>{a('log.levelOfDetail')}</b><small>{a('log.switchToDetailedWhileYou')}</small></div>
        <Choice label={a('log.levelOfDetail')} options={levels} value={level} onpick={(v) => setValues(Object.fromEntries(LEVELS.map((id) => [id, v])))} />
      </div>
    {/if}
  </div>
</div>
