<!-- Un QR code : toujours sombre sur blanc, pour tous les lecteurs. -->
<script lang="ts">
  import qrcode from 'qrcode-generator'

  let { text, label }: { text: string; label: string } = $props()
  const code = $derived.by(() => {
    const c = qrcode(0, 'M')
    c.addData(text)
    c.make()
    const n = c.getModuleCount()
    let d = ''
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (c.isDark(y, x)) d += `M${x} ${y}h1v1h-1z`
    return { n, d }
  })
</script>

<svg class="qr" viewBox="-2 -2 {code.n + 4} {code.n + 4}" role="img" aria-label={label} shape-rendering="crispEdges"
  ><path fill="#fff" d="M-2-2h{code.n + 4}v{code.n + 4}h-{code.n + 4}z" /><path fill="#05070A" d={code.d} /></svg
>
