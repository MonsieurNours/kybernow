<!-- Jeux et apps à l'accueil de Link (docs/titres.md) : les montrer ou non, ce que voient les invités, l'étoile et l'œil de chacun. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Choice, Icon, Toggle } from '$cristal'
  import { api, type HomeTitle, type TitlesGuests, type TitlesSettings } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import Row from './Row.svelte'

  const FEW = 8
  const SOURCES = ['steam', 'epic', 'gog', 'ubisoft', 'app']
  let settings = $state<TitlesSettings | null>(null)
  let busy = $state(false)
  let open = $state(false)
  let query = $state('')
  const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
  const source = (s: string) => t(`devices.titles.sources.${SOURCES.includes(s) ? s : 'app'}`)
  const found = $derived((settings?.titles ?? []).filter((x) => plain(`${x.name} ${source(x.source)}`).includes(plain(query.trim()))))
  const list = $derived(open || query.trim() ? found : found.slice(0, FEW))

  onMount(() => {
    // La première lecture des bibliothèques prend quelques secondes.
    let left = 20
    let timer: ReturnType<typeof setTimeout> | undefined
    const load = async () => {
      settings = await api.titles().catch(() => settings)
      if (settings?.reading && left-- > 0) timer = setTimeout(load, 2000)
    }
    load()
    return () => clearTimeout(timer)
  })
  async function run(call: () => Promise<TitlesSettings>) {
    busy = true
    try {
      settings = await call()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }
  const set = (x: HomeTitle, patch: { favourite?: boolean; shown?: boolean }) => run(() => api.setTitle(x.id, patch))
</script>

{#if settings}
  <h2>{t('devices.titles.title')}</h2>
  <p class="w-aide">{t('devices.titles.help')}</p>
  <ul class="w-liste reg">
    <Row title={t('devices.titles.show')} text={t('devices.titles.showHelp')}><Toggle label={t('devices.titles.show')} on={settings.show} disabled={busy} onchange={(v) => run(() => api.setTitles({ show: v }))} /></Row>
    {#if settings.show}
      <Row title={t('devices.titles.guests')} text={t('devices.titles.guestsHelp')}>
        <Choice label={t('devices.titles.guests')} options={(['none', 'favourites', 'home'] as TitlesGuests[]).map((value) => ({ value, label: t(`devices.titles.guest.${value}`) }))} value={settings.guests} disabled={busy} onpick={(v) => run(() => api.setTitles({ guests: v as TitlesGuests }))} />
      </Row>
    {/if}
  </ul>
  {#if settings.show}
    <div class="w-filtres">
      <p class="w-aide" role="status">{settings.reading ? t('devices.titles.reading') : t('devices.titles.count', { x: settings.shown, y: settings.found })}</p>
      {#if settings.found > FEW}<label class="w-cher"><Icon name="chercher" /><span class="kn-sr">{t('devices.titles.search')}</span><input type="search" placeholder={t('devices.titles.search')} bind:value={query} /></label>{/if}
    </div>
    {#if list.length}
      <ul class="w-liste titres">
        {#each list as x (x.id)}
          <li class:off={!x.shown}>
            <span class="w-jaq" class:jeu={x.image?.endsWith('.jpg')}>{#if x.image}<img src={api.titleImageUrl(x.image)} alt="" loading="lazy" />{:else}<b aria-hidden="true">{x.name.slice(0, 1).toUpperCase()}</b>{/if}</span>
            <div><b>{x.name}</b><small>{source(x.source)}{x.shown ? '' : ` · ${t('devices.titles.hidden')}`}</small></div>
            <button type="button" class="o-ic et" aria-pressed={x.favourite} disabled={busy} aria-label={t('devices.titles.favourite', { name: x.name })} onclick={() => set(x, { favourite: !x.favourite })}><Icon name="etoile" /></button>
            <button type="button" class="o-ic oe" aria-pressed={x.shown} disabled={busy} aria-label={t('devices.titles.showOne', { name: x.name })} onclick={() => set(x, { shown: !x.shown })}><Icon name={x.shown ? 'oeil' : 'oeilnon'} /></button>
          </li>
        {/each}
      </ul>
    {:else if !settings.reading}<p class="w-note">{query.trim() ? t('devices.titles.noMatch', { q: query.trim() }) : t('devices.titles.empty')}</p>{/if}
    {#if settings.cut > 0}<p class="w-aide">{settings.cut === 1 ? t('devices.titles.cutOne') : t('devices.titles.cut', { n: settings.cut })}</p>{/if}
    {#if settings.left_out > 0}<p class="w-aide">{t('devices.titles.outside')}</p>{/if}
    <div class="act">
      {#if !query.trim() && found.length > FEW}<Button size="small" aria-expanded={open} onclick={() => (open = !open)}>{open ? t('devices.titles.less') : t('devices.titles.all', { x: found.length })}</Button>{/if}
      {#if settings.left_out > 0}<Button size="small" kind="bare" disabled={busy} onclick={() => run(async () => (await api.appsRefresh(), api.titles()))}>{t('devices.titles.refresh')}</Button>{/if}
    </div>
  {/if}
{/if}
