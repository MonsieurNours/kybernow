// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
export type Direction = 1 | -1
export type Items = string | Iterable<Element>
export type Origin = Element | { left: number; top: number; right: number; bottom: number }
export type Area = { x: number; y: number; width: number; height: number }
export type Resume = { distance: number; fromEnd: boolean }
export type Plan = { width: number; height: number; chamfer: number; fromEnd: boolean; start: number; end: number; duration: number; curve: number[] }
export const V: Record<string, any>
export function curve(c: number[], x: number): number
export function origin(width: number, height: number, command?: Area): { fromEnd: boolean; start: number }
export function planOpen(o: { width: number; height: number; chamfer?: number; command?: Area; resume?: Resume; duration?: number }): Plan
export function planClose(o: { width: number; height: number; chamfer?: number; command?: Area; resume?: Resume }): Plan
export function planItem(plan: Plan, area: Area): { delay: number; duration: number; shift: number }
export function cascadeDelay(index: number, delay?: number): number
export function clip(fromEnd: boolean, chamfer: number, distance: string): string
export function setup(nonce?: string): void
export function isCalm(): boolean
export function open(el: HTMLElement, o?: { from?: Origin | null; chamfer?: number; items?: Items; duration?: number }): Promise<unknown>
export function close(el: HTMLElement, o?: { to?: Origin | null; chamfer?: number }): Promise<unknown>
export function swap(el: HTMLElement, render: () => void, o?: { direction?: Direction; items?: Items }): void
export function expand(el: HTMLElement, open: boolean): Promise<unknown>
export function marker(group: HTMLElement, el: HTMLElement, exact?: boolean): void
export function cascade(items: Iterable<Element>, o?: { direction?: Direction; shift?: number; delay?: number }): void
