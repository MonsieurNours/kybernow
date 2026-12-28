// Le moteur de Kyber dans la page : reconnaître le moteur corrigé, et Safari sur iPad sans Pointer Lock.
import { describe, expect, it } from 'vitest'
import { detectFixed, ensureExitPointerLock } from './engine'

/** Un module WebAssembly vide qui importe ces fonctions, comme le moteur. */
function moduleImporting(names: string[]): WebAssembly.Module {
  const text = (s: string) => [s.length, ...new TextEncoder().encode(s)]
  const imports = names.flatMap((n) => [...text('wbg'), ...text(n), 0, 0])
  const section = [names.length, ...imports]
  // En-tête, un type de fonction sans argument, puis les importations.
  return new WebAssembly.Module(new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 1, 4, 1, 0x60, 0, 0, 2, section.length, ...section]))
}

describe('moteur corrigé', () => {
  it('se reconnaît aux fonctions du navigateur que son module importe', () => {
    expect(detectFixed(moduleImporting(['__wbg_inputType_bcd41e55', '__wbg_hasAttribute_b009da6c']))).toBe(true)
  })
  it("le moteur d'origine ou illisible ne l'est pas", () => {
    expect(detectFixed(moduleImporting(['__wbg_exitPointerLock_062864']))).toBe(false)
    expect(detectFixed(null)).toBe(false)
  })
})

describe('capture du pointeur absente (Safari sur iPad)', () => {
  it('donne au moteur une fonction vide à appeler', () => {
    const doc: { exitPointerLock?: () => void } = {}
    ensureExitPointerLock(doc)
    expect(() => doc.exitPointerLock!()).not.toThrow()
  })
  it('garde celle du navigateur', () => {
    const own = () => {}
    const doc = { exitPointerLock: own }
    ensureExitPointerLock(doc)
    expect(doc.exitPointerLock).toBe(own)
  })
})
