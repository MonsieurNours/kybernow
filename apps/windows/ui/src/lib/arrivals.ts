// Une demande attend deux minutes, un préavis aussi. La Station les date à son heure, qui n'est pas toujours celle de ce
// PC : le décompte part du moment où l'app les a vus.
const WAIT = 120
const seen = new Map<string, number>()

/** Jusqu'à quand répondre, à l'heure de ce PC (secondes). La même demande garde la même fin, à l'accueil comme en session. */
export function answerBy(key: string, now = Date.now() / 1000) {
  const at = seen.get(key) ?? now
  seen.set(key, at)
  return at + WAIT
}
/** La fin d'un préavis : l'heure de la Station tant qu'elle est plausible ici, sinon deux minutes après l'avoir vu. */
export function noticeBy(key: string, at: number, now = Date.now() / 1000) {
  const end = answerBy(key, now)
  return at >= end - WAIT && at <= end ? at : end
}
