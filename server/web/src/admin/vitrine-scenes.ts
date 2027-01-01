// KYBERNOW_VITRINE : les réponses d'Admin qui donnent les écrans des maquettes, et ce qu'on y fait. Développement seulement.
type Json = Record<string, any>
type Tools = { click: (text: string | RegExp, scope?: string) => Promise<void>; type: (label: string, value: string) => Promise<void>; settle: () => Promise<void>; /** Écran de téléphone ; bas de la page. */ tel: boolean; low: boolean }
type Scene = { path?: string; api?: (d: Json) => Json; then?: (tools: Tools) => unknown; /** L'anneau du focus est dans la maquette. */ focus?: boolean }

/** Le mercredi 30 décembre 2026, 21 h 06 : « hier », « dimanche » et « samedi » tombent comme dans les maquettes. */
export const NOW = new Date(2026, 11, 30, 21, 6).getTime()
/** Une demande ou une clé qui vient d'arriver n'écoute pas tout de suite (places.ts) : rien ne le montre. */
const heard = () => new Promise((ok) => setTimeout(ok, 800))
const at = (d: number, h: number, m = 0) => new Date(2026, 11, d, h, m).getTime() / 1000
const now = NOW / 1000

const W = {
  fr: { events: ['{tv} s’est connectée', '{friend} a rendu l’ordinateur', 'Ordinateur prêté à {friend}', 'Enregistrement terminé, 42 min', 'Accès hors de chez vous bloqué 10 min après trop d’essais', '{tablet} a reçu son accès'], laptop: 'Portable', name: 'Portable de Léo' },
  en: { events: ['{tv} connected', '{friend} gave back the computer', 'Computer lent to {friend}', 'Recording saved, 42 min', 'Access away from home blocked for 10 min after too many tries', '{tablet} was given access'], laptop: 'Laptop', name: 'Léo’s laptop' },
}

/** Les réglages de Kyber que ces écrans montrent, comme les décrit son schéma. */
function kyberFields(lang: 'fr' | 'en') {
  const L = lang === 'fr' ? ['Automatique', 'Processeur', 'Duplication du bureau'] : ['Automatic', 'Processor', 'Desktop duplication']
  const field = (id: string, kind: Json, value: unknown) => ({ id, group: '', kind, default: value, label: id, help: '', details: '', advice: '' })
  const choice = (...o: [string, string][]) => ({ type: 'enum', options: o.map(([value, label]) => ({ value, label })) })
  const level = choice(['error', 'error'], ['info', 'info'], ['debug', 'debug'])
  return [
    field('video.encoder', choice(['auto', `${L[0]} (NVIDIA)`], ['nvenc', 'NVIDIA'], ['qsv', 'Intel'], ['x264', L[1]]), 'auto'),
    field('video.backend', choice(['auto', L[0]], ['dxgi', L[2]], ['wgc', 'Windows Graphics Capture']), 'auto'),
    field('video.minimum_bitrate', { type: 'integer' }, 10_000_000),
    field('video.pyrowave', { type: 'bool' }, true),
    field('network.port', { type: 'integer' }, 31847),
    ...['controller', 'avserver', 'inputserver'].map((x) => field(`logs.${x}`, level, 'info')),
  ]
}

export function answers(d: Json, lang: 'fr' | 'en'): Json {
  const w = W[lang]
  const name = Object.fromEntries(d.appareils.map((x: Json) => [x.id, x.name]))
  const say = (i: number) => w.events[i].replace('{tv}', name.tv).replace('{tablet}', name.tablet).replace('{friend}', d.gens.friend)
  const device = (id: string, kind: string, os: string, last_seen: number, user = id) => ({ id, name: name[id], kind, os, app: null, user, first_seen: at(3, 10), last_seen, sessions: 0, last_mode: null, latency_ms: null, own_account: true, launch: null })
  const live = { device_id: 'tv', name: name.tv, kind: 'tv', user: 'tv', started_at: now - 25 * 60, mode: null, profile: null, latency_ms: null, end_requested: false }
  const relay = { server: 'share.kybernow.app', remote_access: true, id: 'x', state: 'joined', reason: null, transport: 'quic', locked_until: null, sessions: [], remote_admin: false, remote_admin_ready: true, remote_keys: [] }
  const devices = [device('tv', 'tv', 'tvOS 26.1', now), device('phone', 'phone', 'iOS 26.1', now - 7200), device('laptop', 'mac', 'macOS 26', at(29, 20)), device('tablet', 'tablet', 'iPadOS 26', at(27, 11))]
  const subject = (id: string, role: string) => ({ id: `c-${id}`, kind: 'device', name: name[id], device_kind: null, account: id, role, devices: [name[id]], changeable: true, can_trust: true })
  const access = (id: string, who: string, device_name: string, rights: string[], last_seen: number, blocked: number | null = null) => ({ id, account: who, device: id, name: who, device_name, rights, first_seen: at(3, 10), last_seen, via: 'lan', blocked, account_blocked: false, owner: who === d.gens.owner })
  return {
    '/api/session': { configured: true, authenticated: true, setup_code_file: '', hostname: d.ordinateurs[0].nom, platform: 'windows', kybernow_login: true },
    '/api/status': {
      hostname: d.ordinateurs[0].nom,
      admin_version: d.version,
      service: { state: 'running', simulated: false },
      controller: { port: 31847, reachable: true },
      restart_pending: false,
      pending_access: [],
      gpu: null,
      activity: { live, last: null },
      update_available: null,
      pair_requests: [{ id: 'r', code: '482913', name: name.tablet, kind: 'tablet', os: 'iPadOS 26', app: null, address: '', expires_at: now + 280 }],
      share: null,
      lend: null,
    },
    '/api/devices': { devices: devices.slice(0, 3) },
    '/api/rights': { review: 0, notice: null, subjects: ['tv', 'phone', 'laptop'].map((x) => subject(x, 'trusted')).concat(subject('tablet', 'added')) },
    '/api/account': { attached: true, relay: 'share.kybernow.app', owner: { kind: 'person', id: 'o', name: d.gens.owner }, keys: [], pinned_at: at(3, 10), accept: true, test: false, station: 'x', console: 'https://share.kybernow.app/', can_attach: true, attaching: false },
    '/api/account/access': { entries: [] },
    '/api/lend/friends': [{ id: 'sam', name: d.gens.friend, login: 'sam', steam: 'friend', slots: [{ days: [3], start: '14:00', end: '18:00' }], enabled: true, last_used: null }],
    '/api/lend/history': [],
    '/api/events': { events: [{ at: at(30, 20, 41), text: say(0) }, { at: at(30, 18), text: say(1) }, { at: at(30, 14, 3), text: say(2) }, { at: at(29, 21, 56), text: say(3) }, { at: at(26, 3, 27), text: say(4) }] },
    '/api/relay': relay,
    '/api/invites': { invites: [], max: 5, days: [1, 7, 30], relay: { set: true, remote_access: true } },
    '/api/update': { checked_seconds_ago: 120, rollback: '0.13.5' },
    '/api/users': { users: [{ username: 'camille', insecure_default: false, device: null }, { username: 'lea', insecure_default: false, device: null }] },
    '/api/pairing': { link: 'kybernow://add?host=pc-du-bureau.local&port=31847', hostname: 'pc-du-bureau.local', address: '', port: 31847, fingerprint: 'sha256:924F0C7A1EB358D0' + '0'.repeat(48) },
    '/api/schema': { groups: [], fields: kyberFields(lang) },
    '/api/config': { values: [{ id: 'video.pyrowave', value: true, explicit: false }] },
    '/api/micro': { state: 'ready', device: 'CABLE Output (VB-Audio Virtual Cable)' },
    '/api/stream/info': { pyrowave: { available: true } },
    '/api/logs': { files: [] },
    '/api/lend/settings': { enabled: true, apps: [], steam: true },
    '/api/computer': {
      awake: { session: true },
      startup: { with_computer: true },
      idle: { minutes: 0 },
      pads: { driver: 'dualsense' },
      waking: {
        others: true,
        by: null,
        forgotten: [],
        computers: [2, 1].map((i) => ({ id: d.ordinateurs[i].id, name: d.ordinateurs[i].nom, allowed: true, online: i === 1, from_here: true, wakes_this: true, code: null })),
        last: { id: d.ordinateurs[2].id, name: d.ordinateurs[2].nom, by: name.phone, at: at(29, 21, 12), back_after: 18 },
      },
    },
    _: { live, relay, devices, say, access, w, name },
  }
}

export function scenes(d: Json, lang: 'fr' | 'en'): Record<string, Scene> {
  const T = (fr: string, en: string) => (lang === 'fr' ? fr : en)
  /** Un nombre et son unité ne se séparent pas, comme dans les maquettes. */
  const tied = (s: string) => s.replace(/(\d) (%|×|Hz|Mbit|min|s\b)/g, '$1\u00a0$2').replace(/× (\d)/g, '×\u00a0$1')
  const status = (x: Json, patch: Json) => ({ '/api/status': { ...x['/api/status'], ...patch } })
  /** La tablette vient d'être acceptée. */
  const paired = (x: Json, live: Json | null = x._.live) => ({
    ...status(x, { pair_requests: [], activity: { live, last: null } }),
    '/api/devices': { devices: x._.devices },
    '/api/events': { events: [{ at: now - 5, text: x._.say(5) }, ...x['/api/events'].events.slice(0, 3)] },
  })
  /** Rien ne demande l'accès, la tablette n'est pas là. */
  const quiet = (x: Json) => status(x, { pair_requests: [] })
  const browser = (x: Json) => ({ ...x._.live, device_id: 'web', name: T('Navigateur', 'Browser'), kind: 'browser', started_at: now })
  const relay = (x: Json, patch: Json) => ({ '/api/relay': { ...x._.relay, ...patch } })
  const session = (patch: Json) => () => ({ '/api/session': { configured: true, authenticated: false, setup_code_file: '', hostname: d.ordinateurs[0].nom, platform: 'windows', kybernow_login: true, ...patch } })
  const entry = (view: string) => session({ configured: view !== 'premiere' })
  const account = (patch: Json) => (x: Json) => ({ ...quiet(x), '/api/account': { ...x['/api/account'], ...patch }, '/api/account/access': { entries: [
    x._.access('a', d.gens.owner, x._.w.laptop, ['admin'], at(29, 20)),
    x._.access('b', 'Inès', 'iPad', ['session'], at(27, 11)),
    x._.access('c', 'Hugo', 'Windows', ['share'], at(20, 11), at(21, 11)),
  ] } })
  const users = (x: Json) => ({ ...quiet(x), '/api/devices': { devices: x._.devices.map((e: Json) => (['tv', 'laptop'].includes(e.id) ? { ...e, user: 'camille', own_account: false } : e)) } })
  const invited = (x: Json) => ({ ...quiet(x), '/api/invites': { ...x['/api/invites'], password: 'volet-prune-carton-42', remote_access_turned_on: false, invite: { id: 'i', name: x._.w.name, code: '615208', created: now, expires: new Date(2027, 0, 4, 12).getTime() / 1000, devices: [], max_devices: 5, last_used: null, link: 'kybernow://join?code=615208', relay: { state: 'joined' } } } })
  const refused = (body: Json) => (x: Json) => ({ ...entry('connexion')(), '/api/login': { __status: body.seconds ? 429 : 401, error: '', ...body } })
  const wrong = async (t: Tools) => {
    await t.type(T('Mot de passe d’Admin', 'Admin password'), 'azertyuiop')
    await t.click(T('Ouvrir Admin', 'Open Admin'), 'form')
    await t.settle()
    await t.settle()
  }

  const computer = (x: Json, patch: Json) => ({ ...quiet(x), '/api/computer': { ...x['/api/computer'], ...patch } })
  const waking = (x: Json, patch: Json) => computer(x, { waking: { ...x['/api/computer'].waking, ...patch } })
  const network = (patch: Json) => (x: Json) => ({ ...quiet(x), ...relay(x, { direct: false, ...patch }) })
  /** Le réveil : demandé, puis (`back`) en ligne. */
  const woken = (back: boolean) => (x: Json) => {
    const w = x['/api/computer'].waking
    const [attic, studio] = w.computers
    return {
      ...network({})(x),
      '/api/wake/computers/attic': (table: Json) => {
        if (back) table['/api/computer'] = { ...table['/api/computer'], waking: { ...w, computers: [{ ...attic, online: true }, studio], last: { ...w.last, by: 'Admin', at: now, back_after: 2 } } }
        return {}
      },
    }
  }
  const wake = async (t: Tools) => (await t.click(/^(Réveiller|Wake)/), await t.settle(), await t.settle())
  const key = (id: string, name: string, added: number, used: number | null) => ({ id, name, added, used, current: true })
  const KEYS = [key('k1', d.appareils.find((x: Json) => x.id === 'phone').name, at(3, 10), at(29, 9)), key('k2', T('Trousseau du Portable', 'Laptop keychain'), new Date(2026, 10, 28, 9).getTime() / 1000, null)]
  const keys = (list: Json[], more: (x: Json) => Json = () => ({})) => (x: Json) => ({ ...quiet(x), ...relay(x, { remote_admin: true, remote_tls: { state: 'ready' }, remote_keys: list }), ...more(x) })
  /** Le mot de passe d'Admin d'abord, puis le QR code. */
  const askKey = async (t: Tools) => {
    await t.click(T('Ajouter une clé', 'Add a key'))
    await t.type(T('Mot de passe d’Admin', 'Admin password'), 'cheval agrafe')
    await t.click(T('Continuer', 'Continue'))
  }
  const held = (id: string, name: string, person: string | null, code: string) => ({ id, name, added: now - 60, usage: 'admin', confirmed: false, person, code })
  const screen = (patch: Json) => (x: Json) => { const d = keys(KEYS)(x); return { ...d, '/api/relay': { ...d['/api/relay'], screen: { suspended: null, certificates: [], keys: [], ...patch } } } }
  /** Les clés d'écran, et les navigateurs qui l'ont ouvert. */
  const people = { people: [{ account: 'c1', name: d.gens.owner }, { account: 'c2', name: d.gens.friend }], partial: true }
  const browser2 = (id: string, person: string, name: string, patch: Json = {}) => ({ id, account: `c-${person}`, person, name, last: at(29, 9), blocked: false, account_blocked: false, open: false, ...patch })
  const away = (x: Json) => {
    const v = screen({ keys: [{ ...held('k5', 'iPhone', d.gens.friend, ''), usage: 'screen', confirmed: true, code: null, used: at(29, 9), current: true }], browsers: [browser2('n1', d.gens.owner, 'Safari · Mac', { open: true }), browser2('n2', d.gens.friend, 'Chrome · Windows'), browser2('n3', 'Hugo', 'Firefox · Linux', { blocked: true })] })(x)
    v['/api/relay'].remote_keys = [{ ...KEYS[0], person: d.gens.owner }, KEYS[1]]
    return { ...v, '/api/relay/people': people }
  }
  const addKey = { '/api/relay/keys': { url: 'https://share.kybernow.app/admin/ajout', expires: now + 583 } }
  const friends = (x: Json) => {
    const f = (id: string, name: string, slots: Json[]) => ({ id, name, login: id, steam: 'friend', slots, enabled: true, last_used: null })
    const loan = (name: string, friend: string | undefined, a: number, b: number, reason: string) => ({ name, friend, kind: friend ? 'friend' : 'code', app: 'web', since: a, end: b, reason })
    const sam = d.gens.friend
    return {
      ...quiet(x),
      '/api/lend/friends': [f('sam', sam, [{ days: [3], start: '14:00', end: '18:00' }]), f('leo', 'Léo', []), f('nadia', 'Nadia', [{ days: [2, 4], start: '20:00', end: '22:00' }])],
      '/api/lend/history': [loan(sam, 'sam', at(29, 14, 3), at(29, 18), 'slot_end'), loan('Léo', undefined, at(26, 21, 10), at(26, 23, 40), 'left'), loan(sam, 'sam', at(16, 14), at(16, 16, 20), 'taken_back'), loan('', undefined, at(12, 14), at(12, 16), 'time_up')],
      '/api/lend/friends/sam/invite': { link: 'kybernow://join?p=7KD2M9QX', web: 'https://share.kybernow.app/p/7KD2M9QX' },
    }
  }
  /** La fenêtre défilée comme dans la maquette : `selector` à `y` points du haut. */
  const place = (selector: string, y: number) => scrollBy({ top: document.querySelector(selector)!.getBoundingClientRect().top - y, behavior: 'instant' })
  const slot = async (t: Tools, end: string) => {
    const input = document.querySelector<HTMLInputElement>('#a-0')!
    input.value = end
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await t.settle()
  }
  const log = (x: Json) => {
    const sec = (h: number, m: number, s: number) => new Date(2026, 11, 30, h, m, s).getTime() / 1000
    const tv = x._.name.tv
    const e = (t: number, key: string, fr: string, en: string, kind = 'info') => ({ at: t, key: `events.${key}`, kind, text: tied(T(fr, en)) })
    return {
      ...quiet(x),
      '/api/events': {
        events: [
          e(sec(20, 52, 49), 'displayRate', 'Débit remonté à 80 Mbit/s', 'Bitrate back up to 80 Mbit/s'),
          e(sec(20, 52, 31), 'displayRate', 'Le réseau a perdu 2 % des paquets pendant 4 s : débit baissé à 55 Mbit/s', 'The network lost 2% of packets for 4 s: bitrate lowered to 55 Mbit/s', 'warn'),
          e(sec(20, 41, 9), 'gamepad', 'Manette DualSense reconnue', 'DualSense controller recognised'),
          e(sec(20, 41, 8), 'encoder', 'Image envoyée en HEVC, 80 Mbit/s', 'Picture sent in HEVC, 80 Mbit/s'),
          e(sec(20, 41, 8), 'display', 'Écran virtuel créé en 3840 × 2160 à 120 Hz', 'Virtual display created at 3840 × 2160, 120 Hz'),
          e(sec(20, 41, 7), 'connected', `${tv} s’est connectée par le réseau local`, `${tv} connected over the local network`),
        ],
      },
      '/api/logs': { files: [{ name: 'kyber/controller.log', size: 1, modified: 1 }] },
      '/api/logs/kyber%2Fcontroller.log': {
        text: ['20:41:07 INFO kycontroller: session start client=appletv via=lan', '20:41:08 INFO vdd: mode 3840x2160@120 hdr=1', '20:41:08 INFO kyavserver: encoder=hevc_nvenc bitrate=80000', '20:41:09 INFO kynput: gamepad dualsense attached slot=0', '20:52:31 WARN kymux: loss=2.1% rate 80000->55000', '20:52:49 INFO kymux: loss=0.0% rate 55000->80000'].join('\n'),
      },
    }
  }
  const events = (patch: (x: Json) => Json = () => ({})) => (x: Json) => {
    const n = x._.name
    const e = (t: number, key: string, fr: string, en: string, more: Json = {}) => ({ at: t, key: `events.${key}`, kind: 'info', text: tied(T(fr, en)), ...more })
    const sam = d.gens.friend
    return {
      ...quiet(x),
      '/api/events': {
        events: [
          e(at(30, 20, 41), 'connected', `${n.tv} s’est connectée`, `${n.tv} connected`),
          e(at(30, 18), 'lendEnded', `${sam} a rendu l’ordinateur`, `${sam} gave the computer back`),
          e(at(30, 14, 3), 'lendStarted', `Ordinateur prêté à ${sam}`, `Computer lent to ${sam}`),
          e(at(29, 21, 56), 'recordEnded', 'Enregistrement terminé, 42 min', 'Recording finished, 42 min'),
          e(at(29, 19, 20), 'remoteAdmin', `${n.phone} a ouvert Admin à distance`, `${n.phone} opened Admin remotely`),
          e(at(29, 9, 12), 'updated', `KyberNow Station mise à jour en ${d.version}`, `KyberNow Station updated to ${d.version}`),
          e(at(26, 3, 27), 'relayLocked', 'Accès hors de chez vous bloqué 10 min après trop d’essais', 'Access away from home blocked for 10 min after too many tries', { kind: 'warn', detail: T('Dix mots de passe faux depuis l’adresse 203.0.113.24. Si ce n’était pas vous, il n’y a rien à faire : personne n’est entré.', 'Ten wrong passwords from the address 203.0.113.24. If it wasn’t you, there is nothing to do: nobody got in.') }),
          e(at(26, 10, 12), 'paired', `${n.tablet} a reçu son accès`, `${n.tablet} was given access`),
          e(at(5, 10), 'connected', `${n.tv} s’est connectée`, `${n.tv} connected`),
        ],
      },
      ...patch(x),
    }
  }

  return {
    'admin.reseau': { path: 'reseau', api: network({}) },
    'admin.reseau.directe': { path: 'reseau', api: network({ direct: true }) },
    'admin.reseau.coupe': { path: 'reseau', api: network({ remote_access: false, state: 'off' }) },
    'admin.reseau.relais': { path: 'reseau', api: network({ state: 'unreachable', server: 'xy' }) },
    'admin.reseau.reveil': { path: 'reseau', api: woken(false), then: wake },
    'admin.reseau.reveil.ok': { path: 'reseau', api: woken(true), then: wake },
    'admin.reseau.reveil.coupe': { path: 'reseau', api: (x) => ({ ...network({})(x), ...waking(x, { others: false }) }) },
    'admin.securite': { path: 'securite', api: quiet },
    'admin.securite.inactif': { path: 'securite', api: (x) => computer(x, { idle: { minutes: 30 } }) },
    'admin.securite.distance': { path: 'securite', api: (x) => ({ ...quiet(x), ...relay(x, { remote_admin: true }) }) },
    'admin.securite.comptes': { path: 'securite', api: (x) => ({ ...quiet(x), '/api/account': { ...x['/api/account'], accept: false } }) },
    'admin.aide': { path: 'depannage', api: quiet },
    'admin.aide.relance': { path: 'depannage', api: (x) => ({ ...quiet(x), '/api/station/restart': { ok: true } }), then: (t) => t.click(/^(Redémarrer|Restart)\s*:/) },
    'admin.aide.relance.fait': { path: 'depannage', api: (x) => ({ ...quiet(x), '/api/station/restart': { ok: true } }), then: async (t) => {
        const { station } = await import('./station.svelte')
        station.done = 'restart'
        await t.settle()
      } },
    'admin.aide.pilote.retirer': { path: 'depannage', api: quiet, then: (t) => t.click(T('Revenir à l’ancien pilote', 'Go back to the previous driver')) },
    'admin.aide.pilote.absent': { path: 'depannage', api: (x) => computer(x, { pads: { driver: 'legacy' } }) },
    'admin.aide.pilote.installe': { path: 'depannage', api: (x) => computer(x, { pads: { driver: 'installing' } }) },
    'admin2.cles.liste': { path: 'securite/cles', api: keys(KEYS) },
    'admin2.cles.liste.retirer': { path: 'securite/cles', api: keys(KEYS), then: (t) => t.click(/^(Retirer|Remove)/), focus: true },
    'admin2.cles.vide': { path: 'securite/cles', api: keys([]) },
    'admin2.cles.ajout': { path: 'securite/cles', api: keys(KEYS, () => addKey), then: askKey },
    'admin2.cles.fait': {
      path: 'securite/cles',
      api: keys([], () => ({ ...addKey, '/api/relay/keys/k1/confirm': (table: Json) => ({ ...table['/api/relay'], remote_keys: [KEYS[0]] }) })),
      then: async (t) => {
        // Ajoutée par le téléphone, puis confirmée ici.
        await askKey(t)
        const { data } = await import('./data.svelte')
        data.relay = { ...data.relay!, screen: { keys: [held('k1', KEYS[0].name, d.gens.owner, '482 916') as never] } }
        await t.settle()
        await heard()
        await t.click(/^(Confirmer|Confirm)/)
        await t.settle()
      },
    },
    // Pas dessinés : la clé qui attend, le mot de passe, la suspension (docs/ouvrir-dans-le-navigateur.md).
    'cles.confirmer': { path: 'securite/cles', api: screen({ keys: [held('k3', 'iPhone', d.gens.friend, '482 916'), held('k4', 'Android', null, '007 310')] }) },
    'cles.motdepasse': { path: 'securite/cles', api: keys(KEYS, () => addKey), then: (t) => t.click(T('Ajouter une clé', 'Add a key')) },
    'cles.ecran': { path: 'securite/cles', api: away },
    'cles.ecran.ajout': { path: 'securite/cles', api: (x) => ({ ...away(x), ...addKey }), then: (t) => t.click(T('Ajouter une clé', 'Add a key')) },
    'cles.ecran.bloquer': { path: 'securite/cles', api: away, then: (t) => t.click(/^(Bloquer|Block)\s*Chrome/), focus: true },
    'cles.suspendue': { path: 'securite/cles', api: screen({ suspended: 'foreign', certificates: ['04a1b2c3d4e5f60718293a4b5c6d7e8f9012', '03ffee0011223344556677889900aabbccdd'] }) },
    'admin2.ami.liste': { path: 'acces/pret', api: friends },
    'admin2.ami.fiche': { path: 'acces/pret/sam', api: friends },
    'admin2.ami.fiche.supprimer': { path: 'acces/pret/sam', api: friends, then: async (t) => (await t.click(new RegExp(`^(Supprimer le compte de|Delete) ${d.gens.friend}`)), await new Promise((r) => setTimeout(r, 700)), place('#de-0', t.tel ? (lang === 'fr' ? 395.5 : 449.5) : 493.2)), focus: true },
    'admin2.ami.lien': { path: 'acces/pret/sam/lien', api: friends },
    'admin2.ami.nouveau': { path: 'acces/pret/nouveau', api: friends },
    'admin2.ami.erreur': { path: 'acces/pret/sam', api: friends, then: async (t) => (await slot(t, '12:00'), t.tel && place('#de-0', 358.5)) },
    'admin2.avance.normal': { path: 'depannage/avance', api: quiet },
    'admin2.avance.change': { path: 'depannage/avance', api: (x) => ({ ...status(x, { pair_requests: [], restart_pending: true }), '/api/config': { values: [{ id: 'video.encoder', value: 'x264', explicit: true }] } }) },
    'admin2.avance.manque': { path: 'depannage/avance', api: (x) => ({ ...quiet(x), '/api/stream/info': { pyrowave: { available: false, reason: 'vulkan' } }, '/api/micro': { state: 'missing', reason: 'VB-CABLE', installable: true } }) },
    'admin2.journaux.normal': { path: 'depannage/journal', api: log },
    'admin2.journaux.detail': { path: 'depannage/journal', api: log, then: async (t) => (await t.click(T('Voir les lignes brutes', 'View the raw lines')), await t.settle(), t.low || document.querySelector('pre.log')?.scrollTo(0, 0)) },
    'admin2.journaux.vide': { path: 'depannage/journal', api: (x) => ({ ...log(x), '/api/events': { events: [] } }) },
    'admin2.evts.aucun': { path: 'evenements', api: events() },
    'admin2.evts.demande': { path: 'evenements', api: events((x) => ({ '/api/status': x['/api/status'] })) },
    'admin2.evts.redem': { path: 'evenements', api: events((x) => status(x, { pair_requests: [], pending_access: [{ device: x._.name.tablet, grant: true }] })) },
    'admin2.evts.maj': { path: 'evenements', api: events((x) => status(x, { pair_requests: [], update_available: '0.91' })) },
    'admin2.evts.loin': { path: 'evenements', api: events((x) => ({ '/api/session': { ...x['/api/session'], remote_admin: true } })) },
    'admin2.evts.muet': { path: 'evenements', api: events((x) => ({ ...quiet(x) })), then: async (t) => {
        ;(await import('./live.svelte')).session.missed = 2
        await t.settle()
      } },
    'admin.accueil': {},
    'admin.accueil.session': { api: (x) => paired(x) },
    'admin.accueil.libre': { api: (x) => paired(x, null) },
    'admin.accueil.refus': { api: quiet },
    'admin.accueil.web': { api: (x) => status(x, { activity: { live: browser(x), last: null } }) },
    'admin.accueil.coupe': { api: (x) => relay(x, { remote_access: false, state: 'off' }) },
    'admin.accueil.alerte': { api: (x) => relay(x, { state: 'unreachable' }) },
    'admin.acces': { path: 'acces', api: quiet },
    'admin.acces.web': { path: 'acces', api: (x) => status(x, { pair_requests: [], activity: { live: browser(x), last: null } }) },
    'admin.acces.confiance': { path: 'acces', api: (x) => paired(x), then: async (t) => (await t.click(new RegExp(`^${d.appareils[1].name}`)), await t.click(/^(Appareil de confiance|Trusted device) :/)) },
    'admin.acces.retirer': { path: 'acces', api: quiet, then: (t) => t.click(T('Retirer l’accès', 'Remove access')) },
    'admin.acces.tablette': { path: 'acces', api: (x) => paired(x), then: async (t) => (await t.click(new RegExp(`^${d.appareils[1].name}`)), await t.click(T('Retirer l’accès', 'Remove access'))) },
    'admin2.entree.connexion': { api: entry('connexion') },
    'admin2.entree.erreur': { api: refused({ left: 7 }), then: wrong },
    'admin2.entree.bloque': { api: refused({ seconds: 540 }), then: wrong },
    'admin2.entree.oubli': { api: entry('connexion'), then: (t) => t.click(/^(Mot de passe oublié|Forgotten your password)/) },
    'admin2.entree.changer': { path: 'securite/mot-de-passe' },
    'admin2.entree.premiere': { api: entry('premiere') },
    'admin2.entree.premiereE': {
      api: () => ({ ...entry('premiere')(), '/api/setup': { __status: 401, error: '', left: 9 } }),
      then: async (t) => {
        await t.type(T('Code affiché sur l’ordinateur', 'Code shown on the computer'), '482 190')
        await t.type(T('Nouveau mot de passe', 'New password'), 'azertyuiop')
        const again = T('Le même, une seconde fois', 'The same one again')
        for (const value of ['azertyuiop', 'azertyui']) {
          await t.type(again, value)
          await t.click(T('Enregistrer et ouvrir Admin', 'Save and open Admin'))
          await t.settle()
        }
      },
    },
    'admin2.ajouter.choix': { path: 'acces/ajouter', api: quiet },
    'admin2.ajouter.code': { path: 'acces/ajouter/code' },
    'admin2.ajouter.role': { path: 'acces/ajouter/code', then: async (t) => (await heard(), t.click(T('Les codes sont identiques', 'The codes match'))) },
    'admin2.ajouter.lien': { path: 'acces/ajouter/lien', api: quiet },
    'admin2.ajouter.invite': { path: 'acces/ajouter/invite', api: quiet, then: (t) => t.type(T('Nom, pour vous y retrouver', 'Name, so you can tell them apart'), W[lang].name) },
    'admin2.ajouter.inviteOk': {
      path: 'acces/ajouter/invite',
      api: invited,
      then: async (t) => (await t.type(T('Nom, pour vous y retrouver', 'Name, so you can tell them apart'), 'x'), await t.click(T('Créer l’invitation', 'Create the invitation')), await t.settle()),
    },
    'admin2.compte.oui': { path: 'acces/compte', api: account({}) },
    'admin2.compte.oui.detacher': { path: 'acces/compte', api: account({}), then: (t) => t.click(T('Détacher', 'Unlink')), focus: true },
    'admin2.compte.non': { path: 'acces/compte', api: account({ attached: false }) },
    'admin2.compte.attente': { path: 'acces/compte', api: (x) => ({ ...account({ attached: false })(x), '/api/account/attach': (table: Json) => ((table['/api/account'].attaching = true), { url: 'https://share.kybernow.app/' }) }), then: (t) => t.click(T('Rattacher à votre compte', 'Link to your account')) },
    'admin2.compte.sansrelais': { path: 'acces/compte', api: account({ attached: false, can_attach: false }) },
    'admin2.users.liste': { path: 'acces/utilisateurs', api: users },
    'admin2.users.ajout': { path: 'acces/utilisateurs/ajout', api: users, then: (t) => t.type(T('Identifiant', 'User name'), 'lea') },
    'admin2.users.exemple': { path: 'acces/utilisateurs', api: (x) => ({ ...users(x), '/api/users': { users: [{ username: 'user', insecure_default: true, device: null }, ...x['/api/users'].users] } }) },
  }
}
