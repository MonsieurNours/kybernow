<!--
  Ce que chaque appareil peut faire (docs/droits.md) : un interrupteur « Appareil de confiance » par appareil ou
  compte, et l'avis d'après la mise à jour, qui demande lesquels garder. La Station décide et vérifie ; ici, on ne
  fait que montrer sa réponse. Minimum fonctionnel : l'aspect neuf vient avec le lot Admin de la refonte.
-->
<script lang="ts">
  import { api, type RightsSubject, type RightsView } from './api'
  import { dateAt, deviceIcon } from './format'
  import { t, tn } from './i18n/index.svelte'
  import Icon from './Icon.svelte'
  import { errorText, notify, refreshStatus } from './store.svelte'
  import Switch from './Switch.svelte'

  let { rights, onchange }: { rights: RightsView; onchange: (r: RightsView) => void } = $props()

  let busy = $state(false)
  /** Ceux qu'on garde de confiance dans l'avis : aucun coché au départ. */
  let kept = $state<string[]>([])

  const waiting = $derived(rights.subjects.filter((s) => s.role === 'legacy' && s.kind !== 'kybernow'))
  const others = $derived(rights.subjects.filter((s) => !waiting.includes(s)))

  async function run(call: () => Promise<RightsView>, done: string) {
    busy = true
    try {
      onchange(await call())
      notify('ok', done)
      refreshStatus()
    } catch (e) {
      notify('error', errorText(e))
      // La liste a pu changer entre-temps : relue telle qu'elle est.
      api.rights().then(onchange).catch(() => {})
    } finally {
      busy = false
    }
  }

  function trust(s: RightsSubject, on: boolean) {
    const question = s.code ? t('devices.rights.confirmCode', { name: s.name, code: s.code }) : t('devices.rights.confirm', { name: s.name })
    if (on && !confirm(question)) return
    // La clé montrée à l'instant : si elle a changé depuis, Admin refuse.
    run(() => api.setRight(s.id, on ? 'trusted' : 'added', on ? s.key : undefined), t(on ? 'devices.rights.given' : 'devices.rights.removed', { name: s.name }))
  }

  function answer() {
    const trusted = kept.filter((id) => waiting.some((s) => s.id === id))
    run(() => api.reviewRights(trusted), t('devices.rights.reviewed'))
  }

  /** « Compte KyberNow », « Compte lea, utilisé par Mac et iPad »… */
  function what(s: RightsSubject): string {
    if (s.kind === 'invited') return s.until ? t('devices.rights.invitedUntil', { date: dateAt(s.until) }) : t('devices.rights.invited')
    if (s.kind === 'kybernow') {
      const key = !s.admin ? 'kybernowNoRight' : s.key_changed ? 'keyChanged' : s.code ? 'kybernow' : 'kybernowNoKey'
      return t(`devices.rights.${key}`, { account: s.account, code: s.code ?? '' })
    }
    if (s.kind === 'device') return t('devices.rights.device')
    const used = s.devices.length ? t('devices.rights.usedBy', { names: s.devices.join(', ') }) : t('devices.rights.unused')
    return `${t(s.kind === 'install' ? 'devices.rights.install' : 'devices.rights.account', { account: s.account })} ${used}`
  }
</script>

<section id="droits" aria-labelledby="t-rights" class="card">
  <div class="card-head">
    <div>
      <h2 id="t-rights">{t('devices.rights.title')}</h2>
      <span class="sub">{t('devices.rights.help')}</span>
    </div>
  </div>

  {#if rights.notice}
    <div class="notice warn" role="status">
      <Icon name="warning" size={16} />
      <span>{t(`devices.rights.notice.${rights.notice}`)}</span>
      {#if rights.notice === 'damaged'}<button type="button" class="ghost small" disabled={busy} onclick={answer}>{t('devices.rights.notice.ok')}</button>{/if}
    </div>
  {/if}

  {#if waiting.length}
    <div class="review" role="group" aria-labelledby="t-review">
      <h3 id="t-review">{t('devices.rights.reviewTitle')}</h3>
      <p>{t('devices.rights.reviewText')}</p>
      {#each waiting as s (s.id)}
        <label>
          <input type="checkbox" value={s.id} bind:group={kept} disabled={busy} />
          <Icon name={deviceIcon(s.device_kind ?? 'other')} size={18} />
          <span><b>{s.name}</b><small>{what(s)}</small></span>
        </label>
      {/each}
      <button type="button" class="primary" disabled={busy} onclick={answer}>
        {kept.length ? tn('devices.rights.keep', kept.length) : t('devices.rights.keepNone')}
      </button>
    </div>
  {/if}

  {#each others as s (s.id)}
    <div class="set">
      <div>
        <h3>{s.name}</h3>
        <p>{what(s)}</p>
      </div>
      <div class="act">
        {#if s.kind === 'kybernow' && s.role === 'legacy'}
          <button type="button" class="ghost small" disabled={busy} onclick={() => trust(s, false)}>{t('devices.rights.connectOnly')}</button>
        {/if}
        {#if s.can_trust || s.role === 'trusted'}
          <Switch label={t('devices.rights.switch', { name: s.name })} checked={s.role === 'trusted'} disabled={busy} onchange={(v) => trust(s, v)} />
        {/if}
      </div>
    </div>
  {:else}
    {#if !waiting.length}<p class="empty">{t('devices.rights.empty')}</p>{/if}
  {/each}
</section>

<style>
  .act {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }

  .review {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
    padding: 16px 0;
  }

  .review h3 {
    font-size: 15px;
    font-weight: 600;
  }

  .review p {
    max-width: 68ch;
    font-size: 13.5px;
    line-height: 1.55;
    color: var(--text-2);
  }

  label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    cursor: pointer;
  }

  label span {
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }

  small {
    font-size: 12.5px;
    color: var(--faint);
  }

  input {
    width: 18px;
    height: 18px;
    accent-color: var(--signal-strong);
  }

  .empty {
    font-size: 13.5px;
    color: var(--faint);
  }
</style>
