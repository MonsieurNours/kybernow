<!-- Un texte des catalogues où `*mot*` est en gras. -->
<script lang="ts">
  import { strong } from './format'

  let { text }: { text: string } = $props()
</script>

{#each strong(text) as s, i (i)}{#if s.bold}<b>{s.part}</b>{:else}{s.part}{/if}{/each}
