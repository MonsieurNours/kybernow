// Ce que ce navigateur et cet écran savent faire.

import { t } from '../lib/i18n/index.svelte'

export interface Mode {
  width: number
  height: number
  refresh: number
}

export const isTouch = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches && !matchMedia('(pointer: fine)').matches

/** Un écran tactile, même à côté d'une souris ou d'un pavé (iPad avec Magic
 * Keyboard, portable tactile) : la couche tactile traduit les doigts. */
export const hasTouchScreen = isTouch || (typeof matchMedia === 'function' && matchMedia('(any-pointer: coarse)').matches)

export const hasWebTransport = typeof (globalThis as any).WebTransport === 'function'

/** Safari et tous les navigateurs d'iPhone et d'iPad : leur WebTransport ne
 * vérifie pas un certificat par son empreinte, l'image passe par WebSocket. */
export const isWebKit = /AppleWebKit/.test(navigator.userAgent) && !/Chrome|Chromium|Edg\/|OPR\//.test(navigator.userAgent)

/** Mac, iPhone, iPad : un clavier d'Apple a sa touche ⌘, qui part comme ⌘
 * face à une Station Mac ; pas de « Ctrl agit comme ⌘ » (docs/link-ui.md). */
export const isAppleDevice = /Macintosh|iPhone|iPad/.test(navigator.userAgent)

/** Firefox : image par WebSocket et en H.264 par défaut (`plan.ts`). */
export const isFirefox = /Firefox\//.test(navigator.userAgent)

/** Chrome, Edge et les autres Chromium sous Windows : 100 px par cran de molette (`wheel.ts`). */
export const isWindowsChromium = /Windows NT.*Chrome\//.test(navigator.userAgent)

export const isIsolated = (globalThis as any).crossOriginIsolated === true && !(import.meta.env.DEV && /vitrine=web\.iso/.test(location.search))
export const hasKeyboardLock = typeof (navigator as any).keyboard?.lock === 'function'
export const canFullscreen = typeof document.documentElement.requestFullscreen === 'function'

/** Installée sur l'écran d'accueil (plein écran sans barre du navigateur). */
export const isStandalone = typeof matchMedia === 'function' && matchMedia('(display-mode: standalone)').matches

export function deviceKind(): 'phone' | 'tablet' | 'browser' {
  if (!isTouch) return 'browser'
  return Math.min(screen.width, screen.height) < 600 ? 'phone' : 'tablet'
}

function browserName(ua: string): string {
  if (/Edg\//.test(ua)) return 'Edge'
  if (/OPR\//.test(ua)) return 'Opera'
  if (/Firefox\//.test(ua)) return 'Firefox'
  if (/Chrome\//.test(ua)) return 'Chrome'
  if (/Safari\//.test(ua)) return 'Safari'
  return t('web.device.browser')
}

function systemName(ua: string): string {
  if (/iPhone/.test(ua)) return 'iPhone'
  if (/iPad/.test(ua) || (/Macintosh/.test(ua) && isTouch)) return 'iPad'
  if (/Android/.test(ua)) return 'Android'
  if (/CrOS/.test(ua)) return 'ChromeOS'
  if (/Windows/.test(ua)) return 'Windows'
  if (/Macintosh/.test(ua)) return 'Mac'
  if (/Linux/.test(ua)) return 'Linux'
  return ''
}

/** « Chrome sur Windows », pour la liste des appareils de la console : dans
 * la langue de ce client au moment de l'envoi. */
export function deviceName(): { name: string; os: string; app: string } {
  const ua = navigator.userAgent
  const browser = browserName(ua)
  const os = systemName(ua)
  return { name: os ? t('web.device.name', { browser, os }) : browser, os, app: `${browser} · KyberNow Link web` }
}

/** « Définition » (docs/link-ui.md) : comme cet écran, 4K au plus, ou sur mesure. */
export type Size = 'match' | 'max4k' | 'custom'
export interface SizeChoice {
  /** null : jamais choisie. Comme cet écran, sauf au-delà de la 4K. */
  size: Size | null
  custom: { width: number; height: number } | null
}

/** Paire, dans les limites de l'écran virtuel et de ce qu'un navigateur décode. */
export const fit = (width: number, height: number) => ({
  width: Math.min(7680, Math.max(640, Math.round(width) || 1920)) & ~1,
  height: Math.min(4320, Math.max(360, Math.round(height) || 1080)) & ~1,
})

const over4k = (w: number, h: number) => Math.max(w, h) > 3840 || Math.min(w, h) > 2160

/** Le choix qui vaut, pour la page des réglages. */
export function sizeChosen(c: SizeChoice): Size {
  if (c.size === 'custom' && !c.custom) return 'match'
  const own = screenMode(60, { size: 'match', custom: null })
  return c.size ?? (over4k(own.width, own.height) ? 'max4k' : 'match')
}

/** La taille à demander à l'ordinateur, en pixels réels et en nombres pairs. */
export function screenMode(refresh: number, c: SizeChoice): Mode {
  if (c.size === 'custom' && c.custom) return { ...fit(c.custom.width, c.custom.height), refresh }
  const dpr = window.devicePixelRatio || 1
  let w = Math.round(screen.width * dpr)
  let h = Math.round(screen.height * dpr)
  // Écran tourné : la largeur suit l'orientation actuelle.
  const landscape = typeof matchMedia === 'function' && matchMedia('(orientation: landscape)').matches
  if (landscape !== w >= h) [w, h] = [h, w]
  const scale = c.size === 'match' ? 1 : Math.min(1, 3840 / Math.max(w, h), 2160 / Math.min(w, h))
  w = Math.round((w * scale) / 2) * 2
  h = Math.round((h * scale) / 2) * 2
  return { width: w, height: h, refresh }
}

const RATES = [50, 60, 75, 90, 100, 120, 144, 165, 240]

/** Fréquence de l'écran, mesurée sur une demi-seconde d'images. */
export function measureRefresh(): Promise<number> {
  // KYBERNOW_VITRINE : l'horloge du banc n'a pas de cadence ; absent des livraisons.
  if (import.meta.env.DEV && 'vitrineCodecs' in globalThis) return Promise.resolve(60)
  return new Promise((resolve) => {
    const times: number[] = []
    const step = (t: number) => {
      times.push(t)
      if (times.length < 32) requestAnimationFrame(step)
      else {
        const deltas = times.slice(1).map((v, i) => v - times[i]).sort((a, b) => a - b)
        const median = deltas[Math.floor(deltas.length / 2)] || 16.7
        const hz = 1000 / median
        resolve(RATES.reduce((best, r) => (Math.abs(r - hz) < Math.abs(best - hz) ? r : best), 60))
      }
    }
    requestAnimationFrame(step)
    // Onglet en arrière-plan : pas d'images, 60 Hz.
    setTimeout(() => times.length < 32 && resolve(60), 1500)
  })
}
