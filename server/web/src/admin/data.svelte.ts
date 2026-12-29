// Ce que les pages montrent, lu une fois et gardé d'une page à l'autre. Une écriture (`put`) rend périmés les
// relevés partis avant elle (WEB-04) ; un relevé raté laisse la valeur d'avant.
import { untrack } from 'svelte'
import { api, type AccountAccess, type AccountView, type ActivityEvent, type Device, type InvitesView, type LendFriend, type LendPast, type NearConsent, type Pairing, type RelayStatus, type RightsView, type UpdateStatus, type User } from '../lib/api'
import { Generation, poll } from '../lib/poll'

type Known = {
  devices: Device[]
  rights: RightsView
  account: AccountView
  access: AccountAccess[]
  friends: LendFriend[]
  loans: LendPast[]
  events: ActivityEvent[]
  relay: RelayStatus
  invites: InvitesView
  near: NearConsent[]
  update: UpdateStatus
  users: User[]
  pairing: Pairing
}
type Key = keyof Known

const READ: { [K in Key]: () => Promise<Known[K]> } = {
  devices: () => api.devices().then((r) => r.devices),
  rights: () => api.rights(),
  account: () => api.account(),
  access: () => api.accountAccess().then((r) => r.entries),
  friends: () => api.lendFriends(),
  loans: () => api.lendHistory(),
  events: () => api.events(200).then((r) => r.events),
  relay: () => api.relay(),
  invites: () => api.invites(),
  near: () => api.nearConsents().then((r) => r.consents),
  update: () => api.update(),
  users: () => api.users().then((r) => r.users),
  pairing: () => api.pairing(),
}

export const data = $state<Partial<Known>>({})
const writes = Object.fromEntries(Object.keys(READ).map((k) => [k, new Generation()])) as Record<Key, Generation>

export async function read<K extends Key>(key: K) {
  const at = writes[key].current()
  try {
    const v = await READ[key]()
    if (writes[key].fresh(at)) (data as Record<Key, unknown>)[key] = v
  } catch {
    // Session finie : traitée partout (`setUnauthorizedHandler`). Une Station d'avant n'a pas tout : la partie ne se montre pas.
  }
}

/** Une réponse d'Admin après un changement : montrée tout de suite. */
export function put<K extends Key>(key: K, value: Known[K]) {
  writes[key].bump()
  ;(data as Record<Key, unknown>)[key] = value
}

/** À la création d'une page : lit `keys`, puis les relit toutes les `ms` tant qu'elle est là et visible. */
export function watch(keys: Key[], ms = 8000) {
  $effect(() => untrack(() => poll(() => Promise.all(keys.map(read)), ms)))
}
