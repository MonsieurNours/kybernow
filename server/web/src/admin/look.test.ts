// Ce qu'Admin écrit d'un appareil, d'un moment et d'un créneau.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { AccountAccess, Device } from '../lib/api'
import { setLangChoice } from '../lib/i18n/index.svelte'
import { accessLine, deviceLine, eventTime, family, friendLine, loanLine, people, slotText, typedHour } from './look'

const at = (d: number, h: number, m = 0) => new Date(2026, 11, d, h, m).getTime() / 1000
const device = (name: string, kind: string, os: string, last_seen: number) => ({ id: name, name, kind, os, last_seen }) as Device
const access = (patch: Partial<AccountAccess>) => ({ id: 'a', account: 'a', device: 'd', name: 'Inès', device_name: 'iPad', rights: ['session'], first_seen: at(1, 8), last_seen: at(27, 9), via: 'lan', blocked: null, account_blocked: false, owner: false, ...patch }) as AccountAccess

beforeEach(() => {
  vi.useFakeTimers({ now: at(30, 21) * 1000 }) // un mercredi
  setLangChoice('fr')
})
afterEach(() => vi.useRealTimers())

describe('un appareil', () => {
  it('dit sa famille, sauf quand son nom la porte', () => {
    expect(family(device('x', 'tablet', 'iPadOS 26.1', 0))).toBe('iPad')
    expect(family(device('x', 'other', 'Windows 11 Pro', 0))).toBe('Windows')
    expect(deviceLine(device('Portable', 'mac', 'macOS 26', at(29, 20)), false)).toBe('Mac · Vu hier')
    expect(deviceLine(device('iPhone de Camille', 'phone', 'iOS 26', at(30, 19)), false)).toBe('Vu il y a 2 h')
  })
  it('accorde une télé et une tablette, et dit « en session »', () => {
    expect(deviceLine(device('Cuisine', 'tablet', 'iPadOS 26', at(27, 9)), false)).toBe('iPad · Vue dimanche')
    expect(deviceLine(device('Salon', 'tv', 'tvOS 26', at(27, 9)), true)).toBe('Apple TV · En session')
    setLangChoice('en')
    expect(deviceLine(device('Kitchen', 'tablet', 'iPadOS 26', at(27, 9)), false)).toBe('iPad · Seen on Sunday')
  })
})

it('un moment : l’heure, puis hier, le jour, la date', () => {
  expect([at(30, 20, 41), at(29, 21, 56), at(26, 3, 27), at(3, 9, 5)].map(eventTime)).toEqual(['20:41', 'Hier, 21:56', 'Samedi, 03:27', '3 décembre, 09:05'])
  expect(eventTime(at(30, 21) - 5)).toBe('À l’instant')
})

it('un créneau, dans les deux langues', () => {
  const slot = { days: [4, 2], start: '20:00', end: '22:30' }
  expect(slotText(slot)).toBe('le mardi et le jeudi, 20\u00a0h – 22\u00a0h\u00a030')
  setLangChoice('en')
  expect(slotText(slot)).toBe('on Tuesdays and Thursdays, 20:00 to 22:30')
})

describe('les comptes', () => {
  it('un compte se montre une fois, le propriétaire d’abord, un ami coupé jamais', () => {
    const account = { owner: { kind: 'person', id: 'o', name: 'Camille' } } as Parameters<typeof people>[0]
    const list = people(account, [access({ owner: true, account: 'o' }), access({}), access({ id: 'b' })], [{ id: 's', name: 'Sam', login: 'sam', steam: 'friend', slots: [], enabled: false, last_used: null }])
    expect(list.map((p) => p.name)).toEqual(['Camille', 'Inès'])
  })
  it('un accès dit son droit le plus large, puis s’il est bloqué', () => {
    expect(accessLine(access({ rights: ['share', 'session'] }))).toBe('Ouvrir le bureau · dimanche')
    expect(accessLine(access({ rights: ['share'], blocked: at(28, 9) }))).toBe('Rejoindre vos partages · bloqué')
  })

  it('écrit un ami et ses prêts', () => {
    const slots = [{ days: [4, 2], start: '20:00', end: '22:00' }]
    const friend = { id: 'n', name: 'Nadia', login: 'nadia', steam: 'friend', slots, enabled: true, last_used: null } as const
    expect(friendLine({ ...friend })).toBe('Mardi et jeudi, 20\u00a0h – 22\u00a0h · jamais emprunté')
    expect(friendLine({ ...friend, slots: [] })).toBe('Sans créneau\u202f: il vous demande à chaque fois')
    const loan = { name: 'Sam', kind: 'friend', friend: 's', app: 'web', since: at(29, 14, 3), end: at(29, 18), reason: 'slot_end' } as const
    expect(loanLine(loan)).toBe('Sam · hier, 14\u00a0h\u00a003 à 18\u00a0h')
    expect(loanLine({ ...loan, name: '', kind: 'code', since: at(12, 14), end: at(12, 16) })).toBe('Code pour une séance · le 12, 2\u00a0h')
  })

  it('lit une heure tapée', () => {
    for (const [typed, hour] of [['14', '14:00'], ['14h30', '14:30'], ['14 h 05', '14:05'], ['1430', '14:30'], ['9:5', '09:05'], ['08:00', '08:00']]) expect(typedHour(typed)).toBe(hour)
    for (const typed of ['25', '14:75', 'midi', '']) expect(typedHour(typed)).toBe(typed)
  })
})
