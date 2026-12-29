<!--
  Au-dessus d'une page au dessin d'avant : les autres pages de la Station, que la barre ne nomme pas encore, et ce que
  l'ancienne colonne de gauche portait (langue, comptes acceptés). Part avec la dernière de ces pages.
-->
<script lang="ts">
  import { Choice, Toggle } from '$cristal'
  import { api } from '../lib/api'
  import { i18n, setLangChoice, t, type LangChoice } from '../lib/i18n/index.svelte'
  import { errorText, notify } from '../lib/store.svelte'
  import { data, put, watch } from './data.svelte'
  import { href } from './nav.svelte'
  import type { Page } from './routes'

  let { page }: { page: Page } = $props()
  const LINKS: [page: Page, path: string, text: string][] = [
    ['help', 'depannage', 'app.spaces.system'],
    ['image', 'depannage/image', 'app.spaces.imageSound'],
    ['videos', 'depannage/videos', 'app.spaces.recordings'],
    ['share', 'partage', 'cristal.before.share'],
  ]
  const current = $derived(['station', 'log', 'advanced'].includes(page) ? 'help' : page)

  watch(['account'])
  let busy = $state(false)
  async function accept(on: boolean) {
    busy = true
    try {
      put('account', await api.setAccount({ accept: on }))
      notify('ok', t(on ? 'account.accept.on' : 'account.accept.off'))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }
</script>

{#if page === 'security'}
  {#if data.account?.attached}
    <div class="a-avant">
      <p><b>{t('account.accept.title')}</b><small>{t('account.accept.help')}</small></p>
      <Toggle label={t('account.accept.title')} on={data.account.accept} disabled={busy} onchange={accept} />
    </div>
  {/if}
{:else if LINKS.some(([p]) => p === current)}
  <div class="a-avant">
    <nav aria-label={t('cristal.before.pages')}>{#each LINKS as [p, path, text] (p)}<a href={href(path)} aria-current={p === current ? 'page' : undefined}>{t(text)}</a>{/each}</nav>
    <Choice label={t('common.language')} options={[{ value: 'auto', label: t('common.langAuto') }, { value: 'fr', label: t('common.langFr') }, { value: 'en', label: t('common.langEn') }]} value={i18n.choice} onpick={(v) => setLangChoice(v as LangChoice)} />
  </div>
{/if}
