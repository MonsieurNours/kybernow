// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
export type Place = { x: number; y: number; side: number }
export type Rect = { x: number; y: number; width: number; height: number }
export type Shape = 'block' | 'stele'
export type Tint = 'spectre' | 'glacier' | 'rubis'
export type Phase = 'rest' | 'lighting' | 'waiting' | 'opening' | 'inside' | 'handing' | 'gone' | 'closing' | 'dimming'
export type Look = { shape?: Shape; tint?: Tint; dark?: boolean; place: Place }
export type Frame = { n: Float32Array; width: number; height: number; fade: number; cover: number; program: 'live' | 'pictures' | 'still'; phase: Phase; capture: boolean; moving: boolean }
export function homeAt(first: boolean, ms: number): { opacity: number; shift: number }
export const EDGE_MOVE: number
export function edgePlace(edge: 'left' | 'right', width: number, height: number): Place
export const THUMBNAIL: number
export function textureNames(program: 'live' | 'pictures', look: { shape: Shape; tint: Tint; dark: boolean }): Record<string, string>
export function thumbnail(url: (name: string) => string, look?: { shape?: Shape; tint?: Tint; dark?: boolean; alive?: boolean }): HTMLImageElement
export class Block {
  constructor(look: Look)
  readonly phase: Phase
  readonly place: Place
  readonly program: 'live' | 'pictures' | 'still'
  /** De 0, fermé, à 1, entièrement ouvert. */
  readonly opening: number
  setSurface(width: number, height: number, scale: number): void
  setReduced(on: boolean): void
  setDark(dark: boolean): void
  setLook(shape: Shape, tint: Tint): void
  setVeil(veil: number): void
  setFixed(on: boolean): void
  setPictures(on: boolean): void
  setStill(on: boolean): void
  setStage(area: Rect | null): void
  setPicture(size: [number, number] | null): void
  setPlace(place: Place): void
  moveTo(place: Place, ms: number): void
  setAlive(on: boolean): void
  setLife(life: number, ms: number): void
  ajar(share: number, ms: number): void
  setPart(part: number, ms: number): void
  pointer(x: number | null, y?: number): boolean
  lean(x: number, y: number, now?: boolean): boolean
  step(n: number, of: number): void
  beam(share: number, ms: number): void
  open(): void
  videoReady(): void
  close(to?: Place): void
  pose(beam: number, opening: number): void
  startup(kind: 'normal' | 'first' | 'title', from: Place, to: Place): void
  rendered(ms: number): boolean
  tick(now: number): Frame
}
export class BlockView {
  constructor(el: HTMLElement, options: Look & { url: (name: string) => string; veil?: number; fixed?: boolean; pictures?: boolean; still?: boolean })
  readonly block: Block
  readonly canvas: HTMLCanvasElement
  readonly ready: Promise<void>
  onphase?: (phase: Phase) => void
  onframe?: (frame: Frame) => void
  picture(source: string | HTMLImageElement | HTMLVideoElement | ImageBitmap | null): Promise<void>
  follow(el?: HTMLElement): this
  draw(): void
  destroy(): void
}
