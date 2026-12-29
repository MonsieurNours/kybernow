<!-- « Invités » : le partage en cours, puis ce que l'ordinateur permet. Un partage s'ouvre depuis une session. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, CodeTiles, Dot, Icon } from '$cristal'
  import { invoke, type ShareRole } from '../lib/api'
  import { t } from '../lib/i18n/index.svelte'
  import Dropdown from './Dropdown.svelte'
  import { from } from './guests'
  import type { Room } from './model.svelte'
  import { page } from './page.svelte'
  import Row from './Row.svelte'
  import Scene from './Scene.svelte'
  import type { StationSettings } from './station.svelte'

  let { room, station, inSession }: { room: Room; station: StationSettings; inSession: boolean } = $props()
  const T = page.text
  // Un droit de plus que la maquette : manettes, clavier et souris ensemble.
  const ROLES: ShareRole[] = ['spectator', 'player', 'kbm', 'player_kbm']
  const role = (r: string) => (r === 'player_kbm' ? t('settings.role_all') : T(`guests.roles.${Math.max(0, ROLES.indexOf(r as ShareRole))}`))
  let copied = $state(false)
  let busy = $state(false)
  const share = $derived(station.share?.open ? station.share : null)
  const guests = $derived(share?.guests ?? [])
  const enabled = $derived(!!station.all?.share?.enabled)

  onMount(() => {
    void station.readShare()
    // Une demande, une arrivée, un départ : relus tant que la page est ouverte et le partage aussi.
    const timer = setInterval(() => share && document.visibilityState === 'visible' && void station.readShare(), 3000)
    return () => clearInterval(timer)
  })
  async function open() {
    busy = true
    try {
      await invoke('share_open', { id: room.computer.id })
      await station.readShare()
    } catch (e) {
      station.error = String(e)
    } finally {
      busy = false
    }
  }
  async function copy() {
    await invoke('copy_text', { text: share?.web || share?.link || '' }).then(() => (copied = true), (e) => (station.error = String(e)))
  }
</script>

<Scene kind="invites" name={room.computer.name} v={{ partage: share ? 1 : 0 }} x={{ gens: guests.filter((g) => !g.pending).slice(0, 3).map((g) => [g.name, Math.min(2, ROLES.indexOf(g.role as ShareRole))]), t: { inv: { roles: [0, 1, 2].map((i) => T(`guests.roles.${i}`)), personne: T('guests.personne') } } }} />
{#if share}
  <div class="rg-part">
    <div class="rg-code">
      <h4>{T('guests.code')}</h4>
      <CodeTiles code={(share.code ?? '').replace(/^(\d{3})(\d{3})$/, '$1 $2')} />
      <p>{T('guests.aide')}</p>
      <div class="rg-bts">
        <Button size="small" icon={copied ? 'ok' : undefined} onclick={copy}>{T(copied ? 'guests.copie' : 'guests.copier')}</Button>
        <Button size="small" kind="bare" onclick={() => ((copied = false), void station.shareCall('POST', 'share/code'))}>{T('guests.nouveau')}</Button>
      </div>
    </div>
    <ul class="rg-gens">
      {#each guests.filter((g) => g.pending) as g (g.id)}
        <li class="rg-dem">
          <Dot state="waiting" /><span><b>{t('settings.wants_to_join', { name: g.name })}</b><small>{from(g)}</small></span>
          <Button size="small" kind="primary" onclick={() => station.shareCall('POST', `share/guest/${encodeURIComponent(g.id)}/accept`)}>{T('guests.accepter')}</Button>
          <Button size="small" kind="bare" onclick={() => station.shareCall('POST', `share/guest/${encodeURIComponent(g.id)}/refuse`)}>{T('guests.refuser')}</Button>
        </li>
      {/each}
      {#each guests.filter((g) => !g.pending) as g (g.id)}
        <li>
          <span><b>{g.name}</b><small>{from(g, true)}</small></span>
          <Dropdown class="rg-sel" label={T('guests.role', { p: g.name })} options={ROLES.map(role)} value={ROLES.indexOf(g.role as ShareRole)} onpick={(i) => station.shareCall('POST', `share/guest/${encodeURIComponent(g.id)}`, { role: ROLES[i] })}>{role(g.role)}</Dropdown>
          <button type="button" class="o-ic" aria-label="{T('guests.retirer')} {g.name}" title={T('guests.retirer')} onclick={() => station.shareCall('DELETE', `share/guest/${encodeURIComponent(g.id)}`)}><Icon name="non" /></button>
        </li>
      {/each}
      <li class="rg-fin"><Button size="small" onclick={() => station.shareCall('DELETE', 'share')}>{T('guests.arreter')}</Button></li>
    </ul>
  </div>
{:else}
  <div class="rg-appel" class:is-off={!enabled} inert={!enabled}>
    <Button kind="primary" size="large" disabled={!inSession || busy} onclick={open}>{T('guests.partager')}</Button>
    <p>{t(inSession ? 'settings.share_note' : 'settings.share_in_session')}</p>
  </div>
{/if}
<ul class="rg-ls">
  <Row id="partage" on={enabled} onchange={(on) => station.put('share', { enabled: on })} />
  <Row id="parler" off={!share} on={!!share?.guests_speak} onchange={(guests_speak) => station.shareCall('PUT', 'share', { guests_speak })} />
</ul>
