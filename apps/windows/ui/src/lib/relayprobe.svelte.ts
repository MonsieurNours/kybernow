// « Un autre relais » : vérifié pendant la frappe, et sa demande d'accès s'il choisit ses appareils
// (docs/relais-prive-et-sso.md). Les réglages et le parcours du compte s'en servent.
import { untrack } from 'svelte'
import { invoke, type AccessRequest, type RelayProbe } from './api'
import { sounds } from './sounds'

export class RelayCheck {
  typed = $state('')
  state = $state.raw<{ checking: boolean; ok: RelayProbe | null; no: string }>({ checking: false, ok: null, no: '' })
  access = $state.raw<AccessRequest | null>(null)
  accessError = $state('')
  asking = $state(false)
  private seq = 0
  private turn = 0

  /** À lire dans un `$effect` : 450 ms après la dernière touche, le relais répond ou non. */
  watch(on = true) {
    const relay = this.typed.trim()
    const n = ++this.seq
    const ask = on && !!relay
    untrack(() => {
      this.drop()
      this.state = { checking: ask, ok: null, no: '' }
    })
    if (!ask) return
    const timer = setTimeout(() => invoke<RelayProbe>('account_probe', { relay }).then((ok) => n === this.seq && (this.state = { checking: false, ok, no: '' }), (e) => n === this.seq && (this.state = { checking: false, ok: null, no: String(e) })), 450)
    return () => clearTimeout(timer)
  }
  drop() {
    this.turn++
    this.access = null
    this.accessError = ''
    this.asking = false
  }
  /** La demande signée par la clé de cet appareil, puis la décision relue toutes les 5 s, dix minutes au plus. */
  async request(relay: string) {
    const n = ++this.turn
    const here = () => n === this.turn
    this.asking = true
    this.accessError = ''
    const until = Date.now() + 600_000
    let said = await invoke<AccessRequest>('account_request_access', { relay }).catch((e) => (here() && (this.accessError = String(e)), null))
    while (here() && said) {
      if (this.access?.status === 'pending' && said.status !== 'pending') void sounds.play(said.status === 'accepted' ? 'key' : 'snag')
      this.access = said
      if (said.status !== 'pending' || Date.now() > until) break
      await new Promise((r) => setTimeout(r, 5000))
      if (!here()) return
      const ask: AccessRequest = said
      // Un relais muet un instant : sa raison se lit, la relecture continue.
      said = await invoke<AccessRequest>('account_access_status', { request: { relay: ask.relay, code: ask.code, status: ask.status } }).then((x) => (here() && (this.accessError = ''), x), (e) => (here() && (this.accessError = String(e)), ask))
    }
    if (here()) this.asking = false
  }
}
