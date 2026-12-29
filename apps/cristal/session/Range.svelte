<!-- Un curseur sur le verre ; `onslide` pendant le geste, `ondone` à la fin. -->
<script lang="ts">
  let {
    label,
    value,
    min,
    max,
    step,
    text,
    part,
    onslide,
    ondone,
  }: { label: string; value: number; min: number; max: number; step: number; text: string; part: number; onslide?: (v: number) => void; ondone: (v: number) => void } = $props()
</script>

<input
  type="range"
  {min}
  {max}
  {step}
  {value}
  aria-label={label}
  aria-valuetext={text}
  style:--p="{part}%"
  oninput={(e) => onslide?.(+e.currentTarget.value)}
  onchange={(e) => ondone(+e.currentTarget.value)}
/>
