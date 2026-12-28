// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
export type Route = 'computer' | 'console' | 'asleep'
export type Stage = 'preparing' | 'connecting' | 'first_images' | 'restarting'
export type Label = 'display' | 'connect' | 'frames' | 'restarting' | 'consolewake' | 'consoleconnect' | 'consoleframes'
export type Row = {
  now: number; done: number; plasterAccent: number; plasterFill: number; crystalAccent: number; crystalFill: number; line: number; light: number; from: number; to: number
  noteAlpha: number; state: 'todo' | 'now' | 'done'; label: Label; note: Label
}
export type View = { rows: Row[]; count: number; current: number; restarting: boolean; next: number }
export const SPOKEN_KEY: string
export function labelKey(label: Label): string
export function noteKey(label: Label): string
export function light(now: number): number
export class Steps {
  constructor(route?: Route, reduced?: boolean)
  setReduced(on: boolean): void
  at(stage: Stage): void
  picture(): void
  tick(now: number): View
}
export function run(steps: Steps, draw: (view: View) => void): { wake(): void; stop(): void }
export function stepMark(doc?: Document): SVGSVGElement
export function paintMark(svg: SVGSVGElement, row: Row): void
