// Ce qu'on écrit d'un appareil, d'une personne, d'un moment, avec les mots des écrans.
import type { IconName } from '$cristal'
import type { AccountAccess, AccountRight, AccountView, Device, LendFriend, LendPast, LendSlot, PairRequest } from '../lib/api'
import { ago, capital, hhmm, sinceText } from '../lib/format'
import { i18n, list, locale, t } from '../lib/i18n/index.svelte'
import { a } from './text'

export function kindIcon(kind: string | null | undefined): IconName {
  return ({ mac: 'laptop', tv: 'tv', phone: 'phone', tablet: 'tablet', browser: 'navigateur' } as Record<string, IconName>)[kind ?? ''] ?? 'laptop'
}

/** « Apple TV », « iPad », « Mac », « Windows » : la famille, sans numéro de version. */
export function family(d: Pick<Device | PairRequest, 'kind' | 'os'>): string {
  const os = d.os ?? ''
  if (/tvos/i.test(os)) return 'Apple TV'
  if (/ipados/i.test(os) || (/^ios/i.test(os) && d.kind === 'tablet')) return 'iPad'
  if (/^ios/i.test(os)) return 'iPhone'
  if (/^mac/i.test(os)) return 'Mac'
  if (/webos/i.test(os)) return 'LG'
  return os.replace(/\s+[\d.]+.*$/, '') || (d.kind === 'browser' ? t('cristal.browser') : '')
}

const DAY = 86_400_000
const daysAgo = (seconds: number) => Math.round((new Date(new Date().toDateString()).getTime() - new Date(new Date(seconds * 1000).toDateString()).getTime()) / DAY)
const weekday = (seconds: number) => new Date(seconds * 1000).toLocaleDateString(locale(), { weekday: 'long' })

/** « il y a 2 h », « hier », « dimanche », « le 12 octobre ». `alone` : sans « on » en anglais, quand rien ne précède. */
function lately(seconds: number, alone = false): string {
  const d = daysAgo(seconds)
  return d > 1 && d < 7 ? (alone ? weekday(seconds) : t('cristal.on', { day: weekday(seconds) })) : ago(seconds)
}

/** « Apple TV · En session », « Vu il y a 2 h » : la famille ne se redit pas quand le nom la porte. */
export function deviceLine(d: Device, live: boolean): string {
  const f = family(d)
  const known = f && !d.name.toLowerCase().includes(f.toLowerCase()) ? f : ''
  // En français, une tablette ou une télé est « vue ».
  const seen = Date.now() / 1000 - d.last_seen < 120 ? t('cristal.justNow') : t(['tv', 'tablet'].includes(d.kind) ? 'cristal.seenF' : 'cristal.seen', { when: lately(d.last_seen) })
  return [known, live ? t('cristal.inSession') : seen].filter(Boolean).join(' · ')
}

/** « 20:41 », « Hier, 21:56 », « Samedi, 03:27 ». */
export function eventTime(seconds: number): string {
  const d = daysAgo(seconds)
  if (Date.now() / 1000 - seconds < 60) return t('cristal.justNow')
  if (d <= 0) return hhmm(seconds)
  const day = d === 1 ? t('format.yesterday') : d < 7 ? weekday(seconds) : new Date(seconds * 1000).toLocaleDateString(locale(), { day: 'numeric', month: 'long' })
  return `${capital(day)}, ${hhmm(seconds)}`
}

const hour = (s: string) => (i18n.lang === 'fr' ? s.replace(/^0/, '').replace(':00', '\u00a0h').replace(':', '\u00a0h\u00a0') : s)
const dayName = (n: number) => {
  // Le 5 janvier 2026 est un lundi.
  const name = new Date(2026, 0, 4 + n).toLocaleDateString(locale(), { weekday: 'long' })
  return i18n.lang === 'fr' ? name : `${name}s`
}
/** « le mercredi, 14 h – 18 h ». */
export function slotText(s: LendSlot): string {
  return t('cristal.slot', { days: list([...s.days].sort().map((d) => (i18n.lang === 'fr' ? `le ${dayName(d)}` : dayName(d)))), start: hour(s.start), end: hour(s.end) })
}

export type Person = { id: string; name: string; detail: string; path: string }

/** « Comptes » : le propriétaire, les personnes entrées avec leur compte KyberNow, les amis du prêt. */
export function people(account?: AccountView, access: AccountAccess[] = [], friends: LendFriend[] = []): Person[] {
  const owner = account?.owner
  const others = new Map<string, AccountAccess>()
  for (const e of access) if (!e.owner && !others.has(e.account)) others.set(e.account, e)
  return [
    ...(owner ? [{ id: 'owner', name: owner.name || owner.email || owner.id, detail: t('account.access.owner'), path: 'acces/compte' }] : []),
    ...[...others.values()].map((e) => ({ id: e.account, name: e.name || e.email || e.account, detail: t(e.blocked !== null ? 'cristal.personBlocked' : 'cristal.personAccount'), path: 'acces/compte' })),
    ...friends.filter((f) => f.enabled).map((f) => ({ id: f.id, name: f.name, detail: f.slots.length ? t('cristal.friendSlot', { slot: slotText(f.slots[0]) }) : t('cristal.friend'), path: 'acces/pret' })),
  ]
}

/** « 3 décembre 2026 ». */
export const longDate = (seconds: number) => new Date(seconds * 1000).toLocaleDateString(locale(), { day: 'numeric', month: 'long', year: 'numeric' })

/** Ce que ce compte peut faire ici, en un mot : le droit le plus large. */
const RIGHTS: [AccountRight, string][] = [
  ['admin', 'cristal.right.admin'],
  ['session', 'cristal.right.session'],
  ['lend', 'cristal.right.lend'],
  ['share', 'cristal.right.share'],
]
/** « Propriétaire · hier », « Ouvrir le bureau · dimanche », « Rejoindre vos partages · bloqué ». */
export function accessLine(e: AccountAccess): string {
  const right = e.owner ? t('account.access.owner') : t(RIGHTS.find(([r]) => e.rights.includes(r))?.[1] ?? 'account.access.noRights')
  if (e.blocked !== null) return `${right} · ${t('cristal.blocked')}`
  const fresh = Date.now() / 1000 - e.first_seen < 24 * 3600
  return [right, fresh && t('account.access.newDevice'), e.via === 'relay' && t('account.access.relay'), lately(e.last_seen, true)].filter(Boolean).join(' · ')
}

/** « 20 s », puis « 3 min ». */
export const short = (seconds: number) => (seconds < 60 ? t('cristal.seconds', { n: Math.max(1, Math.round(seconds)) }) : sinceText(seconds))

/** « Hier à 21:12 », « Samedi à 03:27 », « À 14:03 ». */
export function momentText(seconds: number): string {
  const d = daysAgo(seconds)
  const day = d <= 0 ? t('cristal.today') : d === 1 ? t('format.yesterday') : d < 7 ? weekday(seconds) : new Date(seconds * 1000).toLocaleDateString(locale(), { day: 'numeric', month: 'long' })
  return capital(t('cristal.at', { day, time: hhmm(seconds) }))
}

/** Le titre d'un jour : « Aujourd'hui », « Hier », « Samedi », « 12 décembre ». */
export function dayTitle(seconds: number): string {
  const d = daysAgo(seconds)
  if (d <= 0) return a('eventList.today')
  if (d === 1) return a('eventList.yesterday')
  return capital(d < 7 ? weekday(seconds) : new Date(seconds * 1000).toLocaleDateString(locale(), { day: 'numeric', month: 'long' }))
}

/** « 14 h 03 » ou « 14:03 ». */
const hourOf = (seconds: number) => hour(new Date(seconds * 1000).toTimeString().slice(0, 5))
const plainDay = (n: number) => new Date(2026, 0, 4 + n).toLocaleDateString(locale(), { weekday: 'long' })

/** « Mercredi, 14 h – 18 h · a joué hier », « Sans créneau : il vous demande à chaque fois ». */
export function friendLine(f: LendFriend, loans: LendPast[] = []): string {
  const slots = f.slots.map((s) => `${capital(list([...s.days].sort().map(plainDay)))}, ${hour(s.start)} – ${hour(s.end)}`).join(' · ')
  const last = loans.find((p) => p.friend === f.id)?.end ?? f.last_used
  if (!f.slots.length) return [t('cristal.lend.noSlot'), last && t('cristal.lend.played', { when: lately(last) })].filter(Boolean).join(' · ')
  return `${slots} · ${last ? t('cristal.lend.played', { when: lately(last) }) : t('cristal.lend.never')}`
}

/** « Sam · hier, 14 h 03 à 18 h », « Code pour une séance · le 12, 2 h ». */
export function loanLine(p: LendPast): string {
  const d = daysAgo(p.since)
  const n = new Date(p.since * 1000).getDate()
  if (!p.name) return `${t('cristal.lend.code')} · ${t('cristal.lend.onThe', { n: n + ordinal(n) })}, ${lasted(p.end - p.since)}`
  const day = d <= 0 ? t('cristal.today') : d === 1 ? t('format.yesterday') : d < 7 ? weekday(p.since) : `${weekday(p.since)} ${n}`
  return `${p.name} · ${t('cristal.lend.range', { day, start: hourOf(p.since), end: hourOf(p.end) })}`
}
/** « 2 h », « 1 h 20 ». */
const lasted = (seconds: number) => (seconds >= 3600 && seconds % 3600 < 60 ? t('cristal.hours', { n: Math.floor(seconds / 3600) }) : sinceText(seconds))
const ordinal = (n: number) => (i18n.lang === 'fr' ? '' : n % 100 > 10 && n % 100 < 14 ? 'th' : (['th', 'st', 'nd', 'rd'][n % 10] ?? 'th'))

/** Une heure tapée, sur 24 heures : « 14 », « 14h30 », « 1430 » donnent « 14:00 », « 14:30 ». Ce qui n'en est pas une reste tel quel. */
export function typedHour(text: string): string {
  const m = /^\s*(\d{1,2})\s*(?:[:h.]\s*(\d{1,2})?|(\d{2}))?\s*$/i.exec(text)
  const [h, min] = [Number(m?.[1]), Number(m?.[2] ?? m?.[3] ?? 0)]
  return m && h < 24 && min < 60 ? `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}` : text.trim()
}
