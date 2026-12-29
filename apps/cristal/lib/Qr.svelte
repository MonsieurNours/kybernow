<!-- Un QR code déjà calculé : `path` dessine ses carrés sur `size` cases. Toujours sombre sur blanc, pour tous les lecteurs. -->
<script lang="ts">
  let { size, path, label }: { size: number; path: string; label?: string } = $props()
</script>

<svg viewBox="-2 -2 {size + 4} {size + 4}" role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : 'true'} shape-rendering="crispEdges"
  ><path fill="#fff" d="M-2-2h{size + 4}v{size + 4}h-{size + 4}z" /><path fill="#05070A" d={path} /></svg
>

<style>
  svg {
    display: block;
  }
</style>
