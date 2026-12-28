<script lang="ts">
  import Ic from './Ic.svelte'

  let { icon, title }: { icon: string; title: string } = $props()
</script>

<h3 class="ks-effet"><Ic name={icon} />{title}</h3>
