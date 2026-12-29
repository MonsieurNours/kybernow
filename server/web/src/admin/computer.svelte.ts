// Les réglages de l'ordinateur que Link règle aussi (`/api/computer`, docs/droits.md) : mêmes routes, mêmes règles.
import { api, type ComputerSettings } from '../lib/api'
import { errorText, notify } from '../lib/store.svelte'

export const computer = $state<{ now: ComputerSettings | null; busy: boolean }>({ now: null, busy: false })

export async function readComputer() {
  try {
    computer.now = await api.computer()
  } catch {
    // Station d'avant : la partie ne se montre pas.
  }
}

/** Change un réglage ; en cas de refus, la page revient à ce que dit l'ordinateur. */
export async function change(call: () => Promise<Partial<ComputerSettings>>): Promise<boolean> {
  computer.busy = true
  try {
    const changed = await call()
    if (computer.now) computer.now = { ...computer.now, ...changed }
    return true
  } catch (e) {
    notify('error', errorText(e))
    await readComputer()
    return false
  } finally {
    computer.busy = false
  }
}
