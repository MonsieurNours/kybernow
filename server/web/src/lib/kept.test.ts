import { describe, expect, it } from 'vitest'

const files = import.meta.glob<string>(['../link/**/*.{ts,svelte}', './**/*.{ts,svelte}', '!./kept.ts', '!**/*.test.ts', '!../link/vitrine.ts'], { query: '?raw', import: 'default', eager: true })

describe('ce que le client web garde', () => {
  it('passe par kept.ts, qui ne garde rien dans le mode ouvert depuis le relais', () => {
    expect(Object.keys(files).length).toBeGreaterThan(60)
    const direct = Object.entries(files)
      .filter(([, text]) => /\b(localStorage|sessionStorage|indexedDB|document\.cookie|caches\.open)\b/.test(text.replace(/\/\*[\s\S]*?\*\/|\/\/.*$|<!--[\s\S]*?-->/gm, '')))
      .map(([file]) => file)
    expect(direct).toEqual([])
  })
})
