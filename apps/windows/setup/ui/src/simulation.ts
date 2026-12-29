// L'installateur imité, pour le développement dans un navigateur : ?maj (une version plus ancienne est là), ?deja (la même),
// ?recente (une version plus récente),
// ?ouverte (l'app est ouverte), ?tetue (elle ne se ferme pas), ?place (disque plein), ?echec.
import type { BackendEvent, Command } from './bridge'

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const has = (k: string) => new URLSearchParams(location.search).has(k)
export const CHECKS: [string, string][] = [
  ['windows', 'Windows 11 · 24H2'],
  ['arch', 'Intel ou AMD (x64)'],
  ['gpu', 'Intel Iris Xe Graphics'],
  ['display', '1920 × 1200 · 60 Hz'],
  ['network', 'Relié'],
  ['webview', 'Déjà présent'],
]

export async function play(c: Command, emit: (e: BackendEvent) => void) {
  if (c.cmd === 'runChecks') {
    for (const [id, value] of CHECKS) {
      await wait(160)
      emit({ type: 'check', id, status: 'ok', value, note: '' })
    }
    emit({ type: 'checksDone', arch: 'x64', existing: has('maj') ? '0.13.5' : has('deja') ? __APP_VERSION__ : has('recente') ? '99.1.0' : null, running: has('ouverte') || has('tetue'), desktop: false, login: true, dir: 'C:\\Users\\Camille\\AppData\\Local\\Programs\\KyberNow', drive: 'C:', free: has('place') ? 64e6 : 80e9, needed: 150e6 })
  } else if (c.cmd === 'install') {
    if (has('tetue')) return void (await wait(900), emit({ type: 'failed', task: 'close', message: '' }))
    let last = 0
    for (const [id, to] of [['files', 84], ['webview', 92], ['shortcuts', 96], ['register', 100]] as const) {
      emit({ type: 'task', id, status: 'running' })
      for (let i = 1; i <= 20; i++) {
        await wait(id === 'files' ? 130 : 25)
        emit({ type: 'progress', percent: last + ((to - last) * i) / 20 })
        if (id === 'files' && i === 9 && has('echec')) return emit({ type: 'failed', task: id, message: 'accès refusé' })
      }
      last = to
      emit({ type: 'task', id, status: 'done' })
    }
    emit({ type: 'done' })
  } else if (c.cmd === 'uninstall') {
    await wait(900)
    emit({ type: 'removed' })
  } else if (c.cmd === 'relayProbe') {
    await wait(500)
    const ok = c.address.includes('.')
    emit({ type: 'relayProbed', input: c.address, address: c.address, ok, version: ok ? '0.90' : null, accounts: !c.address.includes('sans'), error: ok ? null : 'bad_address' })
  }
}
