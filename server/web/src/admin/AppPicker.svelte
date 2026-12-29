<!--
  Choisir une app de l'ordinateur sans rien taper : les suggestions, les apps installées avec leurs icônes, et un
  explorateur limité à quelques dossiers. `device` : l'app ouverte au début de ses sessions. `onpick` : une app à
  ajouter à une liste (les apps permises d'un prêt).
-->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Icon } from '$cristal'
  import { api, type Browse, type Catalogue, type Device, type Launch } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import { a } from './text'

  let { device = null, onclose, onsaved = () => {}, onpick }: { device?: Device | null; onclose: () => void; onsaved?: (devices: Device[]) => void; onpick?: (l: Launch) => void } = $props()

  let box: HTMLDialogElement
  let catalogue = $state<Catalogue | null>(null)
  let busy = $state(false)
  let search = $state('')
  // Le réglage en cours, au moment où la fenêtre s'ouvre.
  // svelte-ignore state_referenced_locally
  let draft = $state<Launch | null>(device?.launch && !onpick ? { ...device.launch } : null)
  let folder = $state<Browse | null>(null)

  async function run(call: () => Promise<void>) {
    busy = true
    try {
      await call()
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }
  onMount(() => {
    box.showModal()
    run(async () => void (catalogue = await api.apps()))
  })
  const found = <T extends { name: string }>(l: T[] = []) => l.filter((x) => x.name.toLowerCase().includes(search.trim().toLowerCase()))
  const apps = $derived(found(catalogue?.apps))
  const suggestions = $derived(found(catalogue?.suggestions))
  const chosen = (kind: string, target: string) => draft?.kind === kind && draft.target === target
  const open = (path?: string) => run(async () => void (folder = await api.appsBrowse(path)))

  function choose(l: Pick<Launch, 'kind' | 'target' | 'name'> & Partial<Launch>) {
    // Fermer l'app à la fin : d'office quand on sait la fermer proprement, sinon comme c'était réglé.
    draft = { icon: null, exe: null, close: null, ...l, close_at_end: draft?.close_at_end ?? !!l.close, skip_desktop: draft?.skip_desktop ?? false }
  }
  /** L'app choisie sait-elle se fermer proprement ? La même règle que la Station. */
  const canClose = $derived(!!draft && (!!draft.close || !!draft.exe || draft.kind !== 'uri'))

  const ROOTS = ['programs', 'programs86', 'desktop', 'userPrograms']
  async function save(l: Launch | null) {
    if (onpick) {
      if (l) onpick({ ...l, close_at_end: true, skip_desktop: false })
      return box.close()
    }
    await run(async () => {
      onsaved((await api.setLaunch(device!.id, l)).devices)
      notify('ok', l ? t('devices.launch.saved', { app: l.name, name: device!.name }) : t('devices.launch.cleared', { name: device!.name }))
      box.close()
    })
  }
</script>

{#snippet picture(icon: string | null | undefined, size: number)}{#if icon}<img src={api.appIconUrl(icon)} alt="" width={size} height={size} loading="lazy" />{:else}<Icon name="apps" />{/if}{/snippet}

<dialog class="w-choisir kn-slab" bind:this={box} aria-labelledby="t-app" {onclose} onclick={(e) => e.target === box && box.close()}>
  <div>
    <header>
      <h2 id="t-app">{onpick ? t('lend.apps.add') : t('devices.launch.title', { name: device?.name ?? '' })}</h2>
      <button type="button" class="o-ic" aria-label={a('common.close')} onclick={() => box.close()}><Icon name="non" /></button>
      <p>{t(onpick ? 'lend.apps.pickIntro' : 'devices.launch.intro')}</p>
    </header>
    {#if folder}
      <div class="w-filtres">
        {#if folder.path}<Button size="small" disabled={busy} onclick={() => open(folder?.parent ?? undefined)}>{t('devices.launch.up')}</Button><span class="kn-code-text w-adr">{folder.path}</span>
        {:else}<Button size="small" onclick={() => (folder = null)}>{t('devices.launch.backToList')}</Button><span class="w-aide">{t('devices.launch.otherHint')}</span>{/if}
      </div>
      <ul class="w-dossier">
        {#each folder.roots ?? [] as r (r.id)}<li><button type="button" disabled={busy} onclick={() => open(r.path)}><b>{ROOTS.includes(r.id) ? t(`devices.launch.roots.${r.id}`) : r.id}</b><small>{r.path}</small><Icon name="suite" /></button></li>{/each}
        {#each folder.folders ?? [] as f (f.path)}<li><button type="button" disabled={busy} onclick={() => open(f.path)}><b>{f.name}</b><Icon name="suite" /></button></li>{/each}
        {#each folder.files ?? [] as f (f.path)}<li><button type="button" aria-pressed={chosen('path', f.path)} onclick={() => choose({ kind: 'path', target: f.path, name: f.name.replace(/\.(exe|lnk)$/i, ''), exe: /\.exe$/i.test(f.name) ? f.path : null })}><Icon name="apps" /><b>{f.name}</b></button></li>{/each}
      </ul>
      {#if !folder.roots && !folder.folders?.length && !folder.files?.length}<p class="w-note">{t('devices.launch.emptyFolder')}</p>{/if}
    {:else}
      <div class="w-filtres">
        <label class="w-cher"><Icon name="chercher" /><span class="kn-sr">{t('devices.launch.search')}</span><input type="search" placeholder={t('devices.launch.search')} bind:value={search} autocomplete="off" /></label>
        <Button size="small" disabled={busy} onclick={() => run(async () => void (catalogue = await api.appsRefresh()))}>{t('devices.launch.refresh')}</Button>
        <Button size="small" disabled={busy} onclick={() => open()}>{t('devices.launch.other')}</Button>
      </div>
      {#if catalogue?.error}<p class="w-note" role="alert">{t('devices.launch.readFailed', { error: catalogue.error })}</p>{/if}
      {#if !catalogue}<p class="w-note" role="status">{t('devices.launch.loading')}</p>
      {:else}
        {#if suggestions.length}
          <h3>{t('devices.launch.suggestions')}</h3>
          <div class="w-grille">{#each suggestions as s (s.id)}<button type="button" aria-pressed={chosen(s.kind, s.target)} onclick={() => choose({ kind: s.kind, target: s.target, name: s.name, icon: s.icon, exe: s.exe, close: s.close })}>{@render picture(s.icon, 40)}<span>{s.name}</span></button>{/each}</div>
        {/if}
        <h3>{catalogue.user ? t('devices.launch.allOf', { user: catalogue.user }) : t('devices.launch.all')}</h3>
        {#if apps.length}<div class="w-grille">{#each apps as x (x.id)}<button type="button" aria-pressed={chosen('app', x.id)} onclick={() => choose({ kind: 'app', target: x.id, name: x.name, icon: x.icon, exe: x.exe })}>{@render picture(x.icon, 40)}<span>{x.name}</span></button>{/each}</div>
        {:else}<p class="w-note">{t(catalogue.apps.length ? 'devices.launch.noMatch' : 'devices.launch.emptyCatalogue')}</p>{/if}
      {/if}
    {/if}
    <footer>
      <p role="status">
        {#if draft}{@render picture(draft.icon, 28)}<span><b>{draft.name}</b>{#if !onpick}<small>{t(canClose ? 'devices.launch.closeHint' : 'devices.launch.noCloseHint')} {t('devices.launch.optionsHint')}</small>{/if}</span>
        {:else}<span><b>{t('devices.launch.none')}</b>{#if !onpick}<small>{t('devices.launch.noneHint')}</small>{/if}</span>{/if}
      </p>
      <div class="act">
        <Button kind="primary" disabled={busy || !draft} onclick={() => save($state.snapshot(draft))}>{onpick ? t('lend.apps.add') : t('devices.launch.save')}</Button>
        <Button kind="bare" onclick={() => box.close()}>{a('common.cancel')}</Button>
        {#if device?.launch && !onpick}<Button kind="bare" disabled={busy} onclick={() => save(null)}>{t('devices.launch.clear')}</Button>{/if}
      </div>
    </footer>
  </div>
</dialog>
