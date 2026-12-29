// KYBERNOW_VITRINE : les réponses d'Admin qui donnent les écrans des maquettes, et ce qu'on y fait. Développement seulement.
type Json = Record<string, any>
type Tools = { click: (text: string | RegExp, scope?: string) => Promise<void>; type: (label: string, value: string) => Promise<void>; settle: () => Promise<void> }
type Scene = { path?: string; api?: (d: Json) => Json; then?: (tools: Tools) => Promise<void>; /** L'anneau du focus est dans la maquette. */ focus?: boolean }

/** Le mercredi 30 décembre 2026, 21 h 06 : « hier », « dimanche » et « samedi » tombent comme dans les maquettes. */
export const NOW = new Date(2026, 11, 30, 21, 6).getTime()
const at = (d: number, h: number, m = 0) => new Date(2026, 11, d, h, m).getTime() / 1000
const now = NOW / 1000

const W = {
  fr: { events: ['{tv} s’est connectée', '{friend} a rendu l’ordinateur', 'Ordinateur prêté à {friend}', 'Enregistrement terminé, 42 min', 'Accès hors de chez vous bloqué 10 min après trop d’essais', '{tablet} a reçu son accès'], laptop: 'Portable', name: 'Portable de Léo' },
  en: { events: ['{tv} connected', '{friend} gave back the computer', 'Computer lent to {friend}', 'Recording saved, 42 min', 'Access away from home blocked for 10 min after too many tries', '{tablet} was given access'], laptop: 'Laptop', name: 'Léo’s laptop' },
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
    '/api/update': { checked_seconds_ago: 120 },
    '/api/users': { users: [{ username: 'camille', insecure_default: false, device: null }, { username: 'lea', insecure_default: false, device: null }] },
    '/api/pairing': { link: 'kybernow://add?host=pc-du-bureau.local&port=31847', hostname: 'pc-du-bureau.local', address: '', port: 31847, fingerprint: 'sha256:924F0C7A1EB358D0' + '0'.repeat(48) },
    '/api/schema': { groups: [], fields: [] },
    '/api/config': { values: [] },
    '/api/computer': { awake: { session: true }, startup: { with_computer: true }, waking: null },
    _: { live, relay, devices, say, access, w, name },
  }
}

export function scenes(d: Json, lang: 'fr' | 'en'): Record<string, Scene> {
  const T = (fr: string, en: string) => (lang === 'fr' ? fr : en)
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

  return {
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
    'admin2.ajouter.role': { path: 'acces/ajouter/code', then: (t) => t.click(T('Les codes sont identiques', 'The codes match')) },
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
