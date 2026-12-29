// Un code que le relais n'a pas encore pris (partage, prêt) : son lien « hors de chez vous » est attendu dix secondes
// au plus, le temps de ne pas copier celui du réseau ; au-delà, il est dit injoignable.
type Relay = { state: 'connecting' | 'joined' | 'unreachable' } | null | undefined
const WAIT = 10_000

export function relayed(get: () => { code: string; relay?: Relay } | null | undefined) {
  let since = $state(0)
  let clock = $state(Date.now())
  const connecting = $derived(get()?.relay?.state === 'connecting' ? get()!.code : null)
  $effect(() => {
    if (!connecting) return
    since = clock = Date.now()
    const timer = setInterval(() => (clock = Date.now()), 500)
    return () => clearInterval(timer)
  })
  return {
    get now(): 'waiting' | 'joined' | 'unreachable' | null {
      const s = get()?.relay?.state ?? null
      return s !== 'connecting' ? s : clock - since < WAIT ? 'waiting' : 'unreachable'
    },
  }
}
