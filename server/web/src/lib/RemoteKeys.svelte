<!--
  Clés d'Admin à distance (STWIN-17 ; docs/comptes.md, « Admin depuis KyberNow Share », et docs/relais.md, « Clé
  d'Admin à distance ») : sous l'interrupteur « Admin à distance », la liste des clés (une passkey par appareil qui
  l'a ajoutée), « Retirer », et « Ajouter une clé » : le mot de passe d'Admin, puis un QR code du lien d'ajout, à scanner avec le téléphone qui
  gardera la clé, ou à ouvrir sur cet appareil ; il sert une fois, pendant 10 minutes. Une clé ajoutée attend
  « Confirmer », ici, avant de servir (docs/ouvrir-dans-le-navigateur.md, « Les clés »). Seulement avec un Admin qui
  connaît les clés (`remote_keys` de `GET /api/relay`, 0.11.8) ; l'ajout se fait sur le réseau, jamais par le relais.
-->
<script lang="ts">
  import { api, type RelayStatus } from './api'
  import { dayOf, hhmm } from './format'
  import { t } from './i18n/index.svelte'
  import Qr from './Qr.svelte'
  import { errorText, notify } from './store.svelte'

  let { relay, onchange, reload }: { relay: RelayStatus; onchange: (r: RelayStatus) => void; reload: () => void } = $props()

  const keys = $derived(relay.remote_keys ?? [])
  /** L'ajout se fait sur place, de bout en bout prêt (sinon Admin répond `409 not_ready` ou `403 network_only`). */
  const canAdd = $derived(!relay.via_relay && relay.remote_tls?.state === 'ready')
  /** Le lien d'ajout montré (QR code), le temps de la fenêtre. */
  let adding = $state<string | null>(null)
  let busy = $state(false)
  /** Le mot de passe d'Admin, demandé avant le lien d'ajout ; jamais gardé. */
  let asking = $state(false)
  let password = $state('')
  /** Ajoutées, pas encore confirmées : l'hôte vérifie pour qui, l'appareil, l'heure, et le code que cet appareil affiche. */
  const waiting = $derived((relay.screen?.keys ?? []).filter((k) => k.usage === 'admin' && !k.confirmed))

  async function add(e: SubmitEvent) {
    e.preventDefault()
    busy = true
    try {
      adding = (await api.addRemoteKey(password)).url
      asking = false
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      password = ''
      busy = false
    }
  }

  async function confirm(id: string) {
    busy = true
    try {
      onchange(await api.confirmRemoteKey(id))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }

  async function remove(id: string) {
    busy = true
    try {
      onchange(await api.removeRemoteKey(id))
    } catch (e) {
      notify('error', errorText(e))
    } finally {
      busy = false
    }
  }

  /** « Terminé » : le QR code se ferme, la liste est relue (la clé ajoutée sur le téléphone y paraît). */
  function done() {
    adding = null
    reload()
  }

  /** « iPhone de Léa · ajoutée le 27 novembre · utilisée le 28 novembre (autre relais) ». */
  function line(k: NonNullable<RelayStatus['remote_keys']>[number]): string {
    let s = t('devices.away.keys.added', { device: k.name, date: dayOf(k.added) })
    if (k.used) s += t('devices.away.keys.used', { date: dayOf(k.used) })
    if (k.detached) s += ` ${t('devices.away.keys.detached')}`
    else if (!k.current) s += ` ${t('devices.away.keys.otherRelay')}`
    return s
  }
</script>

<div class="keys">
  <h4>{t('devices.away.keys.title')}</h4>
  <p>{t('devices.away.keys.help')}</p>
  {#if waiting.length}
    <ul>
      {#each waiting as k (k.id)}
        <li>
          <span>
            {t('devices.away.keys.waiting', { device: k.name, person: k.person || t('devices.away.keys.anyone'), time: hhmm(k.added) })}
            {#if k.code}<b class="code">{t('devices.away.keys.code', { code: k.code })}</b>{/if}
          </span>
          <span class="acts">
            <button type="button" class="primary small" disabled={busy || relay.via_relay} onclick={() => confirm(k.id)}>{t('devices.away.keys.confirm')}</button>
            <button type="button" class="ghost small" disabled={busy} onclick={() => remove(k.id)}>{t('devices.away.keys.remove')}</button>
          </span>
        </li>
      {/each}
    </ul>
    <p class="muted">{t('devices.away.keys.confirmHelp')}</p>
  {/if}
  {#if keys.length}
    <ul>
      {#each keys as k (k.id)}
        <li>
          <span>{line(k)}</span>
          <button type="button" class="ghost small" disabled={busy} onclick={() => remove(k.id)}>{t('devices.away.keys.remove')}</button>
        </li>
      {/each}
    </ul>
  {:else if relay.remote_admin && !waiting.length}
    <p class="muted">{t('devices.away.keys.none')}</p>
  {/if}
  {#if adding}
    <div class="adding">
      <Qr text={adding} label={t('devices.away.keys.add')} />
      <div>
        <p>{t('devices.away.keys.scan')}</p>
        <a class="ghost small" href={adding} target="_blank" rel="noopener">{t('devices.away.keys.openHere')}</a>
        <button type="button" class="primary small" onclick={done}>{t('devices.away.keys.done')}</button>
      </div>
    </div>
  {:else if asking}
    <form onsubmit={add}>
      <label>
        {t('devices.away.keys.password')}
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" autocomplete="current-password" autofocus required bind:value={password} />
      </label>
      <button type="submit" class="primary small" disabled={busy || !password}>{t('devices.away.keys.continue')}</button>
      <button type="button" class="ghost small" onclick={() => ((asking = false), (password = ''))}>{t('system.password.cancel')}</button>
    </form>
  {:else}
    <button type="button" class="ghost small" disabled={busy || !canAdd} onclick={() => (asking = true)}>{t('devices.away.keys.add')}</button>
  {/if}
</div>

<style>
  .keys {
    margin-top: 14px;
    display: grid;
    gap: 8px;
  }

  h4 {
    margin: 0;
    font-size: 14px;
  }

  p {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .code {
    display: block;
    font-variant-numeric: tabular-nums;
  }

  .acts {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  form {
    display: flex;
    align-items: end;
    flex-wrap: wrap;
    gap: 10px;
  }

  label {
    display: grid;
    gap: 4px;
  }

  .adding {
    display: flex;
    gap: 16px;
    align-items: flex-start;
    flex-wrap: wrap;
  }

  .adding div {
    display: grid;
    gap: 10px;
    max-width: 320px;
  }

  .keys > button,
  .adding a,
  .adding button {
    justify-self: start;
  }
</style>
