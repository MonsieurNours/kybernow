// Où ranger un événement du fil d'Admin : par sa clé (`events.*`), jamais par son texte.
import type { ActivityEvent } from '../lib/api'

export type Kind = 'connection' | 'access' | 'loan' | 'image' | 'input' | 'admin'
const RULES: [RegExp, Kind][] = [
  [/^lend/, 'loan'],
  [/^(paired|pairRefused|account|access|invite|password|rights|restartedFor|restartWaiting|relayLocked)/, 'access'],
  [/^(display|screens|record|micro|camera|startFailed|startedAfter|hdr|launch|encoder)/, 'image'],
  [/^(gamepad|pad|pen|keyboard)/, 'input'],
  [/^(connected|takeover|disconnected|endRequested|interrupted|share|relay|remoteAdmin|connectionsCut)/, 'connection'],
]
export function kindOf(e: ActivityEvent): Kind {
  const key = (e.key ?? '').replace(/^events\./, '')
  return RULES.find(([r]) => r.test(key))?.[1] ?? 'admin'
}
