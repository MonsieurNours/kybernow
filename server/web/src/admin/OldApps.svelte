<!-- Des apps d'avant la 0.90 ont demandé l'accès par code : à mettre à jour d'abord. -->
<script lang="ts">
  import { t } from '../lib/i18n/index.svelte'
  import { app } from '../lib/store.svelte'

  const old = $derived(app.status?.pair_old_apps ?? [])
</script>

<div role="status">
  {#each old as o (o.id)}
    <p class="w-note"><b>{t('cristal.add.oldApp', { appareil: o.name })}</b><br />{t('cristal.add.oldAppText')}</p>
  {/each}
</div>
