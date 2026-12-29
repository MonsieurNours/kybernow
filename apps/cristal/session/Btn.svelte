<script lang="ts">
  import Ic from './Ic.svelte'

  let { label, onclick, icon, class: cls = '', disabled = false }: { label: string; onclick: () => void; icon?: string; class?: string; disabled?: boolean } = $props()
</script>

<button type="button" class="ks-bt {cls}" {disabled} {onclick}>{#if icon}<Ic name={icon} />{/if}<span>{label}</span></button>
