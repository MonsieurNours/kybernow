<!-- Une liste de valeurs dans une ligne de réglage. -->
<script lang="ts">
  import { tick } from 'svelte'

  let { label, options, value, onpick, disabled = false }: { label: string; options: { value: string; label: string }[]; value: string; /** Rend sa promesse : la liste attend la réponse de la Station. */ onpick: (v: string) => unknown; disabled?: boolean } = $props()
  /** Refusée par la Station, la valeur choisie ne reste pas dans la liste : elle montre celle qui sert. */
  async function pick(list: HTMLSelectElement) {
    await onpick(list.value)
    await tick()
    list.value = value
  }
</script>

<label class="w-sel"><span class="kn-sr">{label}</span><select {value} {disabled} onchange={(e) => pick(e.currentTarget)}>{#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}</select></label>
