<!-- Une liste de valeurs dans une ligne de réglage. -->
<script lang="ts">
  let { label, options, value, onpick, disabled = false }: { label: string; options: { value: string; label: string }[]; value: string; onpick: (v: string) => void; disabled?: boolean } = $props()
</script>

<label class="w-sel"><span class="kn-sr">{label}</span><select {value} {disabled} onchange={(e) => onpick(e.currentTarget.value)}>{#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}</select></label>
