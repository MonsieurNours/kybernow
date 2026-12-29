<!--
  Après la mise à jour qui apporte les rôles (docs/droits.md) : lesquels de vos appareils sont de confiance ? Et
  l'avis d'un registre abîmé ou illisible. Les comptes KyberNow qui règlent l'ordinateur se décident ici aussi.
-->
<script lang="ts">
  import { Button, Dot, Icon } from '$cristal'
  import { api, type RightsView } from '../lib/api'
  import { t, tn } from '../lib/i18n/index.svelte'
  import { errorText, notify, refreshStatus } from '../lib/store.svelte'
  import { put, read } from './data.svelte'
  import { kindIcon } from './look'
  import { what } from './rights'

  let { rights }: { rights: RightsView } = $props()
  let busy = $state(false)
  /** Ceux qu'on garde de confiance : aucun coché au départ. */
  let kept = $state<string[]>([])
  const waiting = $derived(rights.subjects.filter((s) => s.role === 'legacy' && s.kind !== 'kybernow'))

  async function answer() {
    busy = true
    try {
      put('rights', await api.reviewRights(kept.filter((id) => waiting.some((s) => s.id === id))))
      notify('ok', t('devices.rights.reviewed'))
      refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
      read('rights')
    } finally {
      busy = false
    }
  }
</script>

{#if rights.notice}
  <div class="w-band muet" role="status">
    <Dot state="alert" />
    <p>{t(`devices.rights.notice.${rights.notice}`)}</p>
    {#if rights.notice === 'damaged'}<Button size="small" disabled={busy} onclick={answer}>{t('devices.rights.notice.ok')}</Button>{/if}
  </div>
{/if}
{#if waiting.length}
  <section class="kn-slab a-revue" aria-labelledby="t-revue">
    <h2 id="t-revue">{t('devices.rights.reviewTitle')}</h2>
    <p>{t('devices.rights.reviewText')}</p>
    {#each waiting as s (s.id)}
      <label class="w-coche">
        <input type="checkbox" value={s.id} bind:group={kept} disabled={busy} /><i><Icon name="ok" /></i>
        <span><b>{s.name}</b><small>{what(s)}</small></span><Icon name={kindIcon(s.device_kind)} />
      </label>
    {/each}
    <div class="act"><Button kind="primary" disabled={busy} onclick={answer}>{kept.length ? tn('devices.rights.keep', kept.length) : t('devices.rights.keepNone')}</Button></div>
  </section>
{/if}
