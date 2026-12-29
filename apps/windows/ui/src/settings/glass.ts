// La vitre des réglages : la même image des deux côtés de la coupe, la vôtre passée par le réglage choisi. Un exemple
// simulé, dessiné ici : ni la vraie image, ni une mesure (docs/refonte-0.90/REGLAGES.md). Le calcul se fait une fois
// par réglage, jamais en boucle.

export type Look = { quality: number; sharp: boolean; scale: number }
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))

/** `bits` : bits par pixel, à la valeur d'un HEVC ; `scale` : la définition reçue, comparée à cet écran. */
export const lookOf = (bits: number, sharp: boolean, scale: number): Look => ({ quality: clamp(-0.03 + Math.log2(Math.max(0.006, bits) / 0.006) * 0.125, 0.03, 0.98), sharp, scale })

function source(w: number, h: number, picture: HTMLImageElement | null, text: string[] | null) {
  const c = document.createElement('canvas')
  const k = text ? 0.62 : 1
  const W = (c.width = Math.round(w * k))
  const H = (c.height = Math.round(h * k))
  const x = c.getContext('2d', { willReadFrequently: true })!
  if (!text) {
    if (picture?.naturalWidth) {
      // Un détail de l'image, agrandi : la différence se voit.
      const z = Math.min(1, picture.naturalWidth / 1600)
      const sw = Math.min(picture.naturalWidth, W * 1.7 * z)
      const sh = Math.min(picture.naturalHeight, H * 1.7 * z)
      x.drawImage(picture, Math.min(330 * z, picture.naturalWidth - sw), Math.min(470 * z, picture.naturalHeight - sh), sw, sh, 0, 0, W, H)
    } else {
      const g = x.createLinearGradient(0, 0, W, H)
      g.addColorStop(0, '#2b3742')
      g.addColorStop(0.5, '#6d5bff')
      g.addColorStop(1, '#5cc8e8')
      x.fillStyle = g
      x.fillRect(0, 0, W, H)
    }
    return c
  }
  x.fillStyle = '#10151c'
  x.fillRect(0, 0, W, H)
  x.fillStyle = '#1a212b'
  x.fillRect(0, 0, W, 24)
  x.font = '600 10.5px Archivo,Arial'
  x.textBaseline = 'top'
  const ink = ['#ff5a5a', '#5cc8e8', '#ffd166', '#ff7ad9', '#7dff9a', '#ff8a5a', '#9a8cff']
  const sums = ['v3', '12 400', '3 850', '1 200', '2 600', '20 050', '4 950']
  sums.forEach((n, i) => {
    const y = 27 + i * 15.5
    x.fillStyle = ink[i]
    x.fillText(text[i], 8, y)
    x.fillStyle = i === 5 ? '#ffffff' : i ? '#e3edf0' : '#8a99a3'
    x.fillText(`  ${n}`, W * 0.42, y)
  })
  x.fillStyle = '#7a1f3d'
  x.fillRect(W * 0.7, 24, W * 0.3, H)
  x.fillStyle = '#ff4d6d'
  x.font = '700 14px Archivo,Arial'
  text.slice(7).forEach((m, i) => x.fillText(m, W * 0.73, 31 + i * 20))
  return c
}

const put = (to: HTMLCanvasElement, from: CanvasImageSource) => {
  const x = to.getContext('2d')!
  x.imageSmoothingQuality = 'high'
  x.drawImage(from, 0, 0, to.width, to.height)
}

/** Dessine les deux côtés. Rend faux si une autre demande est passée entre-temps (`current`). */
export async function paint(theirs: HTMLCanvasElement, yours: HTMLCanvasElement, look: Look, picture: HTMLImageElement | null, text: string[] | null, current: () => boolean) {
  const s = source(theirs.width / 2, theirs.height / 2, picture, text)
  const { width: W, height: H } = s
  put(theirs, s)
  let r = s
  if (look.scale < 0.97) {
    r = document.createElement('canvas')
    r.width = W
    r.height = H
    const small = document.createElement('canvas')
    const k = look.scale * (text ? 1 : 0.8)
    small.width = Math.max(20, W * k)
    small.height = Math.max(14, H * k)
    small.getContext('2d')!.drawImage(s, 0, 0, small.width, small.height)
    r.getContext('2d')!.drawImage(small, 0, 0, W, H)
  }
  const px = r.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, W, H)
  const D = px.data
  const n = W * H
  const [Y, B, R] = [new Float32Array(n), new Float32Array(n), new Float32Array(n)]
  for (let i = 0, k = 0; i < n; i++, k += 4) {
    Y[i] = 0.2126 * D[k] + 0.7152 * D[k + 1] + 0.0722 * D[k + 2]
    B[i] = D[k + 2] - Y[i]
    R[i] = D[k] - Y[i]
  }
  // Couleurs réduites de moitié (4:2:0), davantage quand le débit manque.
  const step = look.quality < 0.2 ? 6 : look.quality < 0.45 ? 4 : look.sharp ? 1 : 2
  if (step > 1)
    for (const C of [B, R])
      for (let y = 0; y < H; y += step)
        for (let x = 0; x < W; x += step) {
          let sum = 0
          let k = 0
          for (let v = y; v < Math.min(H, y + step); v++) for (let u = x; u < Math.min(W, x + step); u++, k++) sum += C[v * W + u]
          sum /= k
          for (let v = y; v < Math.min(H, y + step); v++) for (let u = x; u < Math.min(W, x + step); u++) C[v * W + u] = sum
        }
  let L: Float32Array = Y
  if (look.quality < 0.9) {
    const g = document.createElement('canvas')
    g.width = W
    g.height = H
    const x = g.getContext('2d', { willReadFrequently: true })!
    const grey = x.createImageData(W, H)
    for (let i = 0, k = 0; i < n; i++, k += 4) {
      grey.data[k] = grey.data[k + 1] = grey.data[k + 2] = Y[i]
      grey.data[k + 3] = 255
    }
    x.putImageData(grey, 0, 0)
    const blob = await new Promise<Blob | null>((ok) => g.toBlob(ok, 'image/jpeg', look.quality))
    if (!blob || !current()) return
    const bitmap = await createImageBitmap(blob)
    if (!current()) return bitmap.close()
    x.drawImage(bitmap, 0, 0)
    bitmap.close()
    const e = x.getImageData(0, 0, W, H).data
    L = new Float32Array(n)
    for (let i = 0; i < n; i++) L[i] = e[i * 4]
  }
  for (let i = 0, k = 0; i < n; i++, k += 4) {
    const a = L[i] + R[i]
    const c = L[i] + B[i]
    D[k] = a
    D[k + 2] = c
    D[k + 1] = (L[i] - 0.2126 * a - 0.0722 * c) / 0.7152
  }
  const f = document.createElement('canvas')
  f.width = W
  f.height = H
  f.getContext('2d')!.putImageData(px, 0, 0)
  put(yours, f)
}

/** La même petite image, étirée d'un côté, agrandie et plus nette de l'autre. `sharpness` : de 0 à 100. */
export function paintUpscaled(left: HTMLCanvasElement, right: HTMLCanvasElement, on: boolean, sharpness: number, picture: HTMLImageElement | null, text: string[] | null) {
  const s = source(left.width / 2, left.height / 2, picture, text)
  const { width: W, height: H } = left
  const k = text ? 0.8 : 0.5
  const small = document.createElement('canvas')
  small.width = s.width * k
  small.height = s.height * k
  const q = small.getContext('2d')!
  q.imageSmoothingQuality = 'high'
  q.drawImage(s, 0, 0, small.width, small.height)
  for (const [c, z] of [[left, 'low'], [right, on ? 'high' : 'low']] as const) {
    const x = c.getContext('2d', { willReadFrequently: c === right })!
    x.imageSmoothingQuality = z
    x.drawImage(small, 0, 0, W, H)
  }
  if (!on) return
  const x = right.getContext('2d')!
  const i = x.getImageData(0, 0, W, H)
  const D = i.data
  const S = new Uint8ClampedArray(D)
  const m = 0.35 + (sharpness / 100) * 2.6
  const L = W * 4
  for (let y = 3; y < H - 3; y++)
    for (let u = 12; u < L - 12; u++) {
      if ((u & 3) === 3) continue
      const o = y * L + u
      D[o] = S[o] + m * (S[o] - (S[o - 12] + S[o + 12] + S[o - 3 * L] + S[o + 3 * L] + S[o - 4] + S[o + 4] + S[o - L] + S[o + L]) / 8)
    }
  x.putImageData(i, 0, 0)
}
