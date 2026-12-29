<!-- Le chemin : ordinateur, relais, appareil. Un trait entre chaque, coupé quand le chemin l'est ; la connexion directe passe dessous. -->
<script lang="ts">
  import { Icon } from '$cristal'
  import { BlockThumb } from '$cristal/thumb'
  import crystal from '../../../../brand/v3/produits/plongee/images/m-deux-spectre.webp?url'
  import { t } from '../lib/i18n/index.svelte'
  import { a } from './text'

  let {
    size,
    computer,
    relay,
    device,
    away,
    joined,
    direct,
  }: { size: 'mini' | 'grand'; computer: string; relay: string; device: string; /** « Accès hors de chez vous » est allumé. */ away: boolean; joined: boolean; /** Absent : pas de connexion directe sur cette Station. */ direct?: boolean } = $props()
  const label = $derived(t('cristal.path') + (size === 'grand' ? ` : ${[direct ? a('features.direct.chemin') : '', joined ? a('features.direct.relais') : ''].filter(Boolean).join(', ')}` : ''))
</script>

<div class="a-ch {size}" role="img" aria-label={label}>
  <span><BlockThumb /><small>{computer}</small></span><i class="tr" class:mort={!away}></i>
  <span><img src={crystal} alt="" class:off={!joined} /><small>{relay}</small></span><i class="tr" class:mort={!joined}></i>
  <span><Icon name="phone" /><small>{device}</small></span>
  {#if size === 'grand' && direct !== undefined}
    <svg class="a-dir" class:la={direct} viewBox="0 0 744 160" aria-hidden="true"><path d="M110 76L178 144H564L632 76" /></svg><em class:la={direct}>{a('features.direct.chemin')}</em>
  {/if}
</div>
