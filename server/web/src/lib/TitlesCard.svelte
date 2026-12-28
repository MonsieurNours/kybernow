<!--
  Jeux et apps à l'accueil de KyberNow Link (docs/titres.md) : les montrer ou non, ce que voient les invités, et pour
  chaque titre le favori et l'œil. Les mêmes routes que les appareils de confiance (`/api/computer/titles`). Minimum
  fonctionnel : l'aspect neuf vient avec le lot Admin de la refonte.
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { api, type HomeTitle, type TitlesGuests, type TitlesSettings } from './api'
  import { t } from './i18n/index.svelte'
  import Icon from './Icon.svelte'
  import Segmented from './Segmented.svelte'
  import { errorText, notify } from './store.svelte'
  import Switch from './Switch.svelte'

  const FEW = 8
  const SOURCES = ['steam', 'epic', 'gog', 'ubisoft', 'app'] as const

  let settings = $state<TitlesSettings | null>(null)
  let busy = $state(false)
  let open = $state(false)
  let query = $state('')

  const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '')
  const source = (s: string) => t(`devices.titles.sources.${(SOURCES as readonly string[]).includes(s) ? s : 'app'}`)
  const found = $derived((settings?.titles ?? []).filter((x) => plain(`${x.name} ${source(x.source)}`).includes(plain(query.trim()))))
  const list = $derived(open || query.trim() ? found : found.slice(0, FEW))

  onMount(() => {
    let left = 20
    let timer: ReturnType<typeof setTimeout> | undefined
    const load = async () => {
      try {
        settings = await api.titles()
      } catch {
        // Hors ligne : la page le dit déjà.
      }
      // La première lecture des bibliothèques prend quelques secondes.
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

  const again = () =>
    run(async () => {
      await api.appsRefresh()
      return api.titles()
    })
  const star = (x: HomeTitle) => run(() => api.setTitle(x.id, { favourite: !x.favourite }))
  const eye = (x: HomeTitle) => run(() => api.setTitle(x.id, { shown: !x.shown }))
</script>

{#if settings}
  <section id="titres" aria-labelledby="t-titles" class="card">
    <div class="card-head">
      <div>
        <h2 id="t-titles">{t('devices.titles.title')}</h2>
        <span class="sub">{t('devices.titles.help')}</span>
      </div>
    </div>

    <div class="set">
      <div>
        <h3>{t('devices.titles.show')}</h3>
        <p>{t('devices.titles.showHelp')}</p>
      </div>
      <Switch label={t('devices.titles.show')} checked={settings.show} disabled={busy} onchange={(v) => run(() => api.setTitles({ show: v }))} />
    </div>

    {#if settings.show}
      <div class="set">
        <div>
          <h3>{t('devices.titles.guests')}</h3>
          <p>{t('devices.titles.guestsHelp')}</p>
        </div>
        <Segmented
          label={t('devices.titles.guests')}
          value={settings.guests}
          disabled={busy}
          options={(['none', 'favourites', 'home'] as TitlesGuests[]).map((value) => ({ value, label: t(`devices.titles.guest.${value}`) }))}
          onchange={(guests) => run(() => api.setTitles({ guests }))}
        />
      </div>

      <div class="found">
        <div class="bar">
          <h3>{t('devices.titles.found')}</h3>
          <span class="count" role="status">{settings.reading ? t('devices.titles.reading') : t('devices.titles.count', { x: settings.shown, y: settings.found })}</span>
          {#if settings.found > FEW}
            <input type="search" bind:value={query} placeholder={t('devices.titles.search')} aria-label={t('devices.titles.search')} />
          {/if}
        </div>
        <ul>
          {#each list as x (x.id)}
            <li class:hidden={!x.shown}>
              <span class="art" class:cover={x.image?.endsWith('.jpg')}>
                {#if x.image}<img src={api.titleImageUrl(x.image)} alt="" loading="lazy" />{:else}<b aria-hidden="true">{x.name.slice(0, 1).toUpperCase()}</b>{/if}
              </span>
              <span class="name"><b>{x.name}</b><small>{source(x.source)}{x.shown ? '' : ` · ${t('devices.titles.hidden')}`}</small></span>
              <button type="button" class="tool" class:on={x.favourite} aria-pressed={x.favourite} disabled={busy} title={t('devices.titles.favourite', { name: x.name })} aria-label={t('devices.titles.favourite', { name: x.name })} onclick={() => star(x)}>
                <Icon name="star" />
              </button>
              <button type="button" class="tool" class:on={x.shown} aria-pressed={x.shown} disabled={busy} title={t('devices.titles.showOne', { name: x.name })} aria-label={t('devices.titles.showOne', { name: x.name })} onclick={() => eye(x)}>
                <Icon name="eye" />
              </button>
            </li>
          {:else}
            {#if !settings.reading}<li class="none">{query.trim() ? t('devices.titles.noMatch', { q: query.trim() }) : t('devices.titles.empty')}</li>{/if}
          {/each}
        </ul>
        {#if settings.cut > 0}<p class="note">{settings.cut === 1 ? t('devices.titles.cutOne') : t('devices.titles.cut', { n: settings.cut })}</p>{/if}
        {#if settings.left_out > 0}
          <p class="note">{t('devices.titles.outside')}</p>
          <button type="button" class="ghost small" disabled={busy} onclick={again}>{t('devices.titles.refresh')}</button>
        {/if}
        {#if !query.trim() && found.length > FEW}
          <button type="button" class="ghost small" aria-expanded={open} onclick={() => (open = !open)}>{open ? t('devices.titles.less') : t('devices.titles.all', { x: found.length })}</button>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  .found {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
    padding-top: 16px;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    width: 100%;
  }

  .bar h3 {
    font-size: 15px;
    font-weight: 600;
  }

  .note {
    font-size: 13.5px;
    color: var(--faint);
  }

  .count {
    font-size: 13px;
    color: var(--faint);
  }

  .bar input {
    flex: 1 1 180px;
    max-width: 280px;
    margin-left: auto;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
    gap: 4px 24px;
    width: 100%;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 60px;
  }

  li.hidden .art,
  li.hidden .name {
    opacity: 0.5;
  }

  li.none {
    font-size: 13.5px;
    color: var(--faint);
  }

  .art {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 52px;
    overflow: hidden;
    border-radius: 6px;
    background: var(--ink-3);
    color: var(--muted);
  }

  .art img {
    width: 24px;
    height: 24px;
    object-fit: contain;
  }

  .art.cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .name {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name b {
    font-size: 14px;
    font-weight: 500;
  }

  small {
    font-size: 12.5px;
    color: var(--faint);
  }

  .tool {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ghost);
  }

  .tool:hover:not(:disabled) {
    background: var(--ink-3);
    color: var(--text);
  }

  .tool.on {
    color: var(--signal-light);
  }
</style>
