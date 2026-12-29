<!-- La vitre : à gauche de la coupe l'image de l'ordinateur, à droite celle que vous recevez. La coupe se glisse. -->
<script lang="ts">
  import { paint, paintUpscaled, type Look } from './glass'

  let { width, height, look = null, upscale = null, picture, text, name, here, label, beam, hdr = false }: {
    width: number
    height: number
    look?: Look | null
    /** L'agrandissement, au lieu du réglage de l'image. */
    upscale?: { on: boolean; sharpness: number } | null
    picture: string | null
    /** Du texte au lieu de l'image, dans la langue de l'app. */
    text: string[] | null
    name: string
    here: string
    label: string
    /** L'épaisseur du trait suit le débit. */
    beam: number
    hdr?: boolean
  } = $props()

  const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
  let at = $state<number | null>(null)
  const cut = $derived(clamp(at ?? (width + height) * 0.47, 30, width + height - 30))
  const mid = $derived(cut - height / 2)
  let theirs: HTMLCanvasElement
  let yours: HTMLCanvasElement
  let box: HTMLElement
  let image = $state.raw<HTMLImageElement | null>(null)
  $effect(() => {
    const url = picture
    image = null
    if (!url) return
    const i = new Image()
    i.crossOrigin = 'anonymous'
    i.src = url
    let here = true
    i.decode().then(() => here && (image = i), () => {})
    return () => (here = false)
  })
  let turn = 0
  $effect(() => {
    const n = ++turn
    const [l, u, i, w] = [look, upscale, image, text]
    const go = () => {
      if (n !== turn) return
      if (u) paintUpscaled(theirs, yours, u.on, u.sharpness, i, w)
      else if (l) void paint(theirs, yours, l, i, w, () => n === turn)
    }
    void document.fonts.ready.then(go)
  })
  let held = false
  const move = (e: PointerEvent) => {
    const r = box.getBoundingClientRect()
    const k = r.width / width
    at = (e.clientX - r.left) / k + (e.clientY - r.top) / k
  }
  function key(e: KeyboardEvent) {
    const d = { ArrowRight: 20, ArrowDown: 20, ArrowLeft: -20, ArrowUp: -20 }[e.key]
    if (!d) return
    e.preventDefault()
    at = cut + d
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="vitre"
  class:hdr
  bind:this={box}
  style:width="{width}px"
  style:height="{height}px"
  style:--ep="{beam.toFixed(2)}px"
  onpointerdown={(e) => ((held = true), box.setPointerCapture(e.pointerId), move(e))}
  onpointermove={(e) => held && move(e)}
  onpointerup={() => (held = false)}
  onpointercancel={() => (held = false)}
>
  <canvas bind:this={theirs} width={width * 2} height={height * 2}></canvas>
  <canvas bind:this={yours} width={width * 2} height={height * 2} class="v-ici" style:clip-path="polygon({cut + 1000}px -1000px,{cut - 1000}px 1000px,{cut + 1000}px 1000px)"></canvas>
  <span class="v-a">{name}</span><span class="v-b">{here}</span>
  <div class="v-ligne" style:transform="translate({cut}px,0) rotate(135deg)" style:width="{height * Math.SQRT2}px"><i></i></div>
  <button
    type="button"
    role="slider"
    class="v-main"
    aria-label={label}
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={Math.round((cut / (width + height)) * 100)}
    style:transform="translate({clamp(mid, 6, width - 6) - 22}px,{height / 2 - 22 + (mid < 6 ? mid - 6 : mid > width - 6 ? mid - width + 6 : 0)}px)"
    onkeydown={key}
  ></button>
</div>
