import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = join(import.meta.dirname, '..')

describe('ce que le client web garde', () => {
  it('passe par kept.ts, qui ne garde rien dans le mode ouvert depuis le relais', () => {
    const direct = ['link', 'lib', 'lib/i18n'].flatMap((dir) =>
      readdirSync(join(src, dir), { recursive: dir === 'link' })
        .map(String)
        .filter((f) => /\.(ts|svelte)$/.test(f) && !/\.test\.ts$/.test(f) && f !== 'kept.ts')
        .filter((f) => /\b(localStorage|sessionStorage|indexedDB|document\.cookie|caches\.open)\b/.test(readFileSync(join(src, dir, f), 'utf8').replace(/\/\*[\s\S]*?\*\/|\/\/.*$|<!--[\s\S]*?-->/gm, '')))
        .map((f) => `${dir}/${f}`),
    )
    expect(direct).toEqual([])
  })
})
