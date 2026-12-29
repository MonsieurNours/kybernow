<!-- « Ouvrir dans le navigateur » : le client web, dans un nouvel onglet. -->
<script lang="ts">
  import { Button } from '$cristal'
  import { a } from './text'

  let { computer, primary = false }: { computer: string; primary?: boolean } = $props()
</script>

<Button href="/link/" target="_blank" rel="noopener" kind={primary ? 'primary' : 'outline'} icon="navigateur" end="biais" class="web">{a('features.web.ouvre')}<span class="kn-sr"> : {a('features.web.onglet', { n: computer })}</span></Button>
