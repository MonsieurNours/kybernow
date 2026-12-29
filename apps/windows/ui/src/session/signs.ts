// Les témoins et les chiffres épinglés, dessinés une fois avec les polices de la page, à la définition de
// l'écran de la session, puis posés par l'app dans l'image (overlay.rs). Mêmes cotes que `.ks-temoins` et
// `.ks-epingle` (session.css).

import { ICONS, mark } from '../../../../../brand/v3/produits/web/symboles.js'

export type Sign = { icon: string; tone?: 'rec' | 'averti'; label: string; time?: string }
export type Pixels = { width: number; height: number; margin: [number, number]; pixels: string }

const TEXT = '#E3EDF0'
const GLASS = 'rgb(9 13 18 / 0.88)'
const ARCHIVO = (size: number, weight: number) => `${weight} ${size}px Archivo`
const MONO = (size: number, weight = 400) => `${weight} ${size}px 'Martian Mono'`

/** Attend que les polices soient là : une toile dessine sinon avec celle du système. */
const fonts = () => Promise.all([document.fonts.load(ARCHIVO(14, 560)), document.fonts.load(MONO(12)), document.fonts.load(MONO(12, 500))])

function canvas(width: number, height: number, scale: number) {
  const c = new OffscreenCanvas(Math.max(1, Math.ceil(width * scale)), Math.max(1, Math.ceil(height * scale)))
  const x = c.getContext('2d', { willReadFrequently: true })!
  x.scale(scale, scale)
  x.textBaseline = 'alphabetic'
  return { c, x }
}
/** RVBA multipliés par leur opacité, en base 64. */
function pixels(c: OffscreenCanvas, x: OffscreenCanvasRenderingContext2D, margin: [number, number]): Pixels {
  const d = x.getImageData(0, 0, c.width, c.height).data
  for (let i = 0; i < d.length; i += 4) {
    const a = d[i + 3] / 255
    d[i] = Math.round(d[i] * a)
    d[i + 1] = Math.round(d[i + 1] * a)
    d[i + 2] = Math.round(d[i + 2] * a)
  }
  let s = ''
  for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode(...d.subarray(i, i + 0x8000))
  return { width: c.width, height: c.height, margin, pixels: btoa(s) }
}

type Run = { text: string; font: string; spacing: number }
const measure = (x: OffscreenCanvasRenderingContext2D, r: Run) => {
  x.font = r.font
  x.letterSpacing = `${r.spacing}px`
  return x.measureText(r.text).width
}
/** La ligne de base d'un texte centré dans une hauteur, comme le navigateur le pose. */
const base = (x: OffscreenCanvasRenderingContext2D, height: number) => {
  const m = x.measureText('x')
  return (height + m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 2
}

export async function drawSigns(signs: Sign[], scale: number): Promise<Pixels> {
  await fonts()
  const probe = canvas(1, 1, 1).x
  const size = 13.5
  const pad = size * 0.7
  const gap = size * 0.45
  const time = MONO(size * 0.84, 500)
  const boxes = signs.map((s) => {
    const rec = s.tone === 'rec'
    const icon = size * (rec ? 0.85 : 1) * 1.34
    const label = rec ? measure(probe, { text: s.label, font: ARCHIVO(size, 560), spacing: 0 }) : 0
    const space = s.time ? measure(probe, { text: ' ', font: ARCHIVO(size, 560), spacing: 0 }) : 0
    const clock = s.time ? measure(probe, { text: s.time, font: time, spacing: size * 0.84 * -0.035 }) : 0
    return { s, rec, icon, label, space, clock, width: pad * 2 + icon + (rec ? gap + label + space + clock : 0) }
  })
  const width = boxes.reduce((a, b) => a + b.width, 0) + 6 * (boxes.length - 1)
  const { c, x } = canvas(width, 32, scale)
  let left = 0
  for (const b of boxes) {
    x.fillStyle = GLASS
    x.beginPath()
    x.roundRect(left, 0, b.width, 32, 6)
    x.fill()
    x.save()
    x.translate(left + pad, (32 - b.icon) / 2)
    x.scale(b.icon / 24, b.icon / 24)
    const path = new Path2D(b.rec ? ICONS.rond : ICONS.micro)
    if (b.rec) {
      x.fillStyle = '#FF6B6B'
      x.fill(path)
    } else {
      x.strokeStyle = TEXT
      x.lineWidth = 1.6
      x.stroke(path)
    }
    x.restore()
    if (b.rec) {
      x.fillStyle = TEXT
      x.font = ARCHIVO(size, 560)
      x.letterSpacing = '0px'
      const y = base(x, 32)
      const at = left + pad + b.icon + gap
      x.fillText(b.s.label, at, y)
      if (b.s.time) {
        x.font = time
        x.letterSpacing = `${size * 0.84 * -0.035}px`
        x.fillText(b.s.time, at + b.label + b.space, y)
      }
    }
    left += b.width + 6
  }
  return pixels(c, x, [14, 14])
}

/** Les couleurs du symbole en session, toujours sur l'encre (kybernow.css, thème sombre). */
const MARK = { spectre: { sheath: '#6D5BFF', core: '#F4F1FF' }, glacier: { sheath: '#1F9CC4', core: '#F4F1FF' } }

export type Face = { plates: Omit<Pixels, 'margin'>[]; mark: Omit<Pixels, 'margin'> }

/** Le bouton flottant : la plaque vue, survolée, éclairée, son coin coupé en bas à droite puis en haut à gauche ; le symbole. */
export async function drawButton(tint: 'spectre' | 'glacier', scale: number): Promise<Face> {
  const size = 48
  const cut = 13
  const plate = (fill: string, edge: string, glow: string | null, turned: boolean) => {
    const { c, x } = canvas(size, size, scale)
    if (turned) {
      x.translate(size, size)
      x.rotate(Math.PI)
    }
    const shape = new Path2D()
    shape.roundRect(0, 0, size, size, 9)
    x.beginPath()
    x.moveTo(0, 0)
    x.lineTo(size, 0)
    x.lineTo(size, size - cut)
    x.lineTo(size - cut, size)
    x.lineTo(0, size)
    x.closePath()
    x.clip()
    x.fillStyle = fill
    x.fill(shape)
    // Le filet d'un point, dedans.
    x.strokeStyle = 'rgb(227 237 240 / 0.3)'
    x.lineWidth = 1
    x.beginPath()
    x.roundRect(0.5, 0.5, size - 1, size - 1, 8.5)
    x.stroke()
    // Le coin coupé : un trait, qui s'éclaire quand on la tient ou que la barre est ouverte.
    if (glow) {
      x.shadowColor = glow
      x.shadowBlur = 8 * scale
    }
    x.strokeStyle = edge
    x.lineWidth = 2
    x.beginPath()
    x.moveTo(size - cut - 1, size + 1)
    x.lineTo(size + 1, size - cut - 1)
    x.stroke()
    return pixels(c, x, [0, 0])
  }
  const glow = MARK[tint].sheath
  const looks: [string, string, string | null][] = [
    [GLASS, 'rgb(227 237 240 / 0.45)', null],
    ['rgb(24 32 40 / 0.92)', 'rgb(227 237 240 / 0.45)', null],
    ['rgb(32 41 50 / 0.96)', '#F4F1FF', glow],
  ]
  const plates = looks.flatMap(([a, b, g]) => [plate(a, b, g, false), plate(a, b, g, true)])

  const svg = mark('link', tint)
    .replaceAll('var(--kn-plaster)', TEXT)
    .replaceAll('var(--kn-sheath)', MARK[tint].sheath)
    .replaceAll('var(--kn-core)', MARK[tint].core)
    .replace('<svg ', '<svg xmlns="http://www.w3.org/2000/svg" ')
    .replace(/width="1em" height="1em"/, `width="${27 * scale}" height="${27 * scale}"`)
  const image = new Image()
  image.src = `data:image/svg+xml,${encodeURIComponent(svg)}`
  await image.decode()
  const { c, x } = canvas(size, size, scale)
  x.drawImage(image, (size - 27) / 2, (size - 27) / 2, 27, 27)
  return { plates, mark: pixels(c, x, [0, 0]) }
}

/** Les signes accolés au bouton : des carreaux de 28 × 30, un point entre eux. */
export function drawButtonSigns(signs: Sign[], scale: number): Pixels {
  const names: Record<string, keyof typeof ICONS> = { rond: 'rond', stats: 'sessionStats', micro: 'micro', cam: 'cam' }
  const width = signs.length * 29 - 1
  const { c, x } = canvas(width, 30, scale)
  x.beginPath()
  x.roundRect(0, 0, width, 30, 6)
  x.clip()
  signs.forEach((s, i) => {
    x.fillStyle = GLASS
    x.fillRect(i * 29, 0, 28, 30)
    x.save()
    const size = 13 * 1.34
    x.translate(i * 29 + (28 - size) / 2, (30 - size) / 2)
    x.scale(size / 24, size / 24)
    const colour = s.tone === 'rec' ? '#FF7A7A' : s.tone === 'averti' ? '#F5B841' : TEXT
    const path = new Path2D(ICONS[names[s.icon] ?? 'rond'])
    if (s.icon === 'rond') {
      x.fillStyle = colour
      x.fill(path)
    } else {
      x.strokeStyle = colour
      x.lineWidth = 1.6
      x.stroke(path)
    }
    x.restore()
  })
  return pixels(c, x, [0, 0])
}

export async function drawPinned(items: string[], scale: number): Promise<Pixels> {
  await fonts()
  const probe = canvas(1, 1, 1).x
  const size = 15
  const font = MONO(size * 0.84)
  const spacing = size * 0.84 * -0.035
  const widths = items.map((text) => measure(probe, { text, font, spacing }))
  const gap = size * 1.1
  const height = size * 0.45 * 2 + size * 1.35
  const { c, x } = canvas(size * 1.6 + widths.reduce((a, b) => a + b, 0) + gap * (items.length - 1), height, scale)
  x.fillStyle = GLASS
  x.beginPath()
  x.roundRect(0, 0, c.width / scale, height, 6)
  x.fill()
  x.fillStyle = TEXT
  x.font = font
  x.letterSpacing = `${spacing}px`
  const y = base(x, height)
  let left = size * 0.8
  items.forEach((t, i) => {
    x.fillText(t, left, y)
    left += widths[i] + gap
  })
  return pixels(c, x, [12, 12])
}
