<!-- Un texte où `{c}` devient les touches de la manette, dessinées. Pressées, elles se remplissent (`held`). -->
<script lang="ts">
  let { text, keys = ['L1', 'R1', 'Start', 'Select'], held = [] }: { text: string; keys?: string[]; held?: number[] } = $props()
  const parts = $derived(text.split('{c}'))
</script>

{parts[0]}{#if parts.length > 1}<span class="ks-combo" role="img" aria-label={keys.join(' + ')}
    >{#each keys as k, i (k)}{#if i}<u>+</u>{/if}<i class="c{i}" class:presse={held.includes(i)}>{k}</i>{/each}</span
  >{parts[1]}{/if}
