// Un faux installateur, pour travailler les écrans dans un navigateur (`npm run dev`). Jamais livré : chargé derrière
// import.meta.env.DEV. Dans l'adresse : ?existant, ?ancien (pilote), ?echec, ?redemarrage, ?sans-steam, ?retrait.

import type { Command, Event } from './bridge'

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const has = (name: string) => new URLSearchParams(location.search).has(name)
let ready = false
let watching = false
let answered = false

export async function simulate(c: Command, emit: (e: Event) => void) {
  switch (c.cmd) {
    case 'runChecks': {
      for (const id of ['gpu', 'driver', 'network', 'ports', 'display', 'power', 'audio']) emit({ type: 'check', id, status: 'ok', title: id, detail: 'simulation' })
      await wait(1200)
      const old = has('existant') ? { version: '0.0.0', streamPort: 23456, consolePort: 34567, settings: true, attached: false, removed: false, options: { virtualDisplay: true, gamepads: true, startWithWindows: true } } : null
      emit({ type: 'checksDone', streamPort: 23456, consolePort: 34567, busy: null, lanIp: null, steamSpeakers: !has('sans-steam'), powerNeedsTuning: true, existing: old, blocked: has('ancien') ? { required: '2.0', current: '1.0' } : null, noDriver: false, publicNetwork: false })
      break
    }
    case 'validatePorts':
      await wait(200)
      emit({ type: 'portsValidated', streamError: c.stream < 1024 ? 'simulation' : null, consoleError: c.console < 1024 || c.console === c.stream ? 'simulation' : null })
      break
    case 'install': {
      let percent = 0
      for (const id of ['files', 'cert', 'service', 'firewall', 'vdd', 'gamepad', 'audio', 'micro', 'admin', 'power', 'finish']) {
        emit({ type: 'task', id, status: 'running' })
        for (let i = 0; i < 9; i++) {
          await wait(90)
          emit({ type: 'progress', percent: ++percent })
        }
        if (id === 'vdd' && (has('echec') || has('redemarrage'))) {
          emit({ type: 'task', id, status: 'failed' })
          return emit({ type: 'failed', task: id, message: 'simulation', reboot: has('redemarrage') })
        }
        emit({ type: 'task', id, status: 'done' })
        emit({ type: 'log', line: `${id} : simulation` })
        if (id === 'admin') ready = true
      }
      emit({ type: 'done', lanIp: null, streamPort: c.streamPort, consolePort: c.consolePort, needReboot: false })
      break
    }
    case 'openUrl':
      console.info('ouvrir', c.url)
      break
    case 'relayProbe':
      await wait(500)
      emit({ type: 'relayProbed', input: c.address, address: c.address, ok: c.address.includes('.'), version: '0', accounts: !c.address.includes('sans'), error: c.address.includes('.') ? null : 'bad_address' })
      break
    case 'accountStart':
      while (!ready) await wait(200)
      emit({ type: 'accountPage', url: `https://${c.relay}/simulation`, relay: c.relay, external: false })
      await wait(2500)
      emit({ type: 'accountAttached', relay: c.relay, owner: 'Simulation', email: null, organization: false, accept: true, remoteAccess: true })
      break
    case 'localPassword':
      while (!ready) await wait(200)
      emit({ type: 'passwordSet' })
      break
    case 'deviceWatch':
      watching = c.on
      answered = false
      while (watching && !ready) await wait(200)
      await wait(3000)
      if (watching && !answered) emit({ type: 'deviceRequest', id: 'simulation', name: 'Simulation', code: '123 456' })
      break
    case 'deviceAnswer':
      answered = true
      if (c.accept) emit({ type: 'deviceAdded', name: c.name })
      break
    case 'uninstall':
      await wait(2500)
      emit({ type: 'uninstalled' })
      break
    default:
      console.info(c.cmd)
  }
}
