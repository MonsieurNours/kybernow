<!-- « Ce Mac est relié par », le choix que la maquette ajoute pour montrer les trois réseaux. Vitrine seulement. -->
<script lang="ts">
  import { Choice } from '$cristal'
  import { page } from './page.svelte'

  let { link, onpick }: { link: string; onpick: (v: 'wifi' | 'cable' | 'relay') => void } = $props()
  const T = page.text
</script>

<div class="rg-res">
  <span>{T('reseau.label')}</span>
  <Choice label={T('reseau.label')} options={(['wifi', 'cable', 'relay'] as const).map((value) => ({ value, label: T(`reseau.${value === 'relay' ? 'relais' : value}`) }))} value={link as 'wifi'} onpick={onpick} />
  <em>{page.mock?.note}</em>
</div>
