<!-- Un picto de la 0.90 : 24 × 24, trait de 1,6, bouts droits (brand/v3). -->
<script lang="ts">
  import { ICONS, type IconName } from '../../../brand/v3/produits/web/symboles.js'

  let { name, class: cls = '' }: { name: IconName; class?: string } = $props()
</script>

<svg class="kn-pic {cls}" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[name]} /></svg>
