// Les écrans des parcours pour le banc : bienvenue, ajout, compte, prêt, consoles (KYBERNOW_VITRINE). Les vraies pages de
// l'app, face à des réponses toutes prêtes. Développement seulement.
import { tx } from '$cristal/texts'
import { t } from '../lib/i18n/index.svelte'
import { answerBy } from '../lib/arrivals'
import { look } from './look.svelte'
import { echoue, image, relie, type Decor, type Ecran, type Gestes } from '../lib/vitrine'
import type { PsConsole, PsFound, PsInput } from '../lib/api'

const jamais = () => new Promise<never>(() => {})
const nom = (fr: boolean, k: 'salon' | 'sam') => ({ salon: ['PC du salon', 'Living room PC'], sam: ['PC de Sam', 'Sam’s PC'] })[k][fr ? 0 : 1]
const trouve = (fr: boolean) => ({ id: 'salon', name: nom(fr, 'salon'), host: '192.168.1.60', port: 31544, fingerprint: '7F3A09C2E41B5D60' })
const EMP = '7F3A 09C2 E41B 5D60'

/** Un champ rempli comme à la main. */
async function tape(g: Gestes, sel: string, texte: string) {
  // La page se charge à la première ouverture.
  for (let k = 0; k < 40 && !document.querySelector(sel); k++) await g.attend(17)
  const i = document.querySelector<HTMLInputElement>(sel)!
  i.value = texte
  i.dispatchEvent(new Event('input', { bubbles: true }))
  await g.attend(30)
}
/** Le bouton, la ligne ou le lien qui porte ce texte. */
function appuie(texte: string, dans = document.body) {
  const b = [...dans.querySelectorAll<HTMLElement>('button, summary')].find((x) => (x.querySelector('b')?.textContent ?? x.textContent)?.trim() === texte && !x.closest('.kn-ghost'))
  if (!b) throw new Error(`pas de bouton « ${texte} »`)
  b.click()
}
/** Le même, dès qu'il est là : le relais répond 450 ms après la frappe, davantage sur une machine chargée. */
async function quand(g: Gestes, texte: string) {
  const la = () => [...document.querySelectorAll('button')].some((b) => b.textContent?.trim() === texte)
  for (let k = 0; k < 120 && !la(); k++) await g.attend(17)
  appuie(texte)
}
const S = (k: string, v = {}) => tx('link', `start.${k}`, v)
const L = (k: string, v = {}) => tx('settings', `lend.${k}`, v)
const G = (k: string, v = {}) => tx('games', k, v)
const seul = ({ m, r, fr }: Decor) => {
  m.computers.length = 0
  m.accounts.length = 0
  ;(r.snapshot as { discovered: unknown[] }).discovered = [trouve(fr)]
}
/** La maquette est photographiée pendant la recherche. */
const cherche = ({ r }: Decor) => void ((r.snapshot as { discovered: unknown[] }).discovered = [])
const decouvre = ({ r, fr }: Decor) => void ((r.snapshot as { discovered: unknown[] }).discovered = [trouve(fr)])
/**
 * L'image des maquettes derrière une page où l'app n'en a pas (rien d'ajouté, ordinateur d'un ami) : posée ici pour comparer le
 * reste sur le même fond.
 */
function derriere(nom: string) {
  look.fake = nom === 'rue' ? '/_vitrine/titre-rue.png' : image(nom)
}
const clair = () => (document.activeElement as HTMLElement | null)?.blur()

// ── Bienvenue, mises à jour ─────────────────────────────────────────────────
const accueil = (x: Decor) => void (x.r.welcome_state = { show: true, has_account: false, card: false, card_final: false, relay: 'share.kybernow.app', last_relay: null, last_relay_label: null })
const continuer = async (g: Gestes) => {
  appuie(S('common.continue'))
  await g.attend(50)
}
const offre = (banner: object, plus: object = {}) => (x: Decor) => {
  for (const c of x.m.computers) {
    c.offer = { banner: c.id === 'main' ? banner : { kind: 'none' }, chip: c.online && c.id !== 'main' && c.account === null }
    if (c.id === 'main') Object.assign(c, plus)
  }
}
const bienvenue: Record<string, Ecran> = {
  b1: { prepare: (x) => (seul(x), accueil(x)), gestes: () => derriere('jeu') },
  b2: {
    prepare: (x) => (seul(x), accueil(x)),
    gestes: async (g) => {
      await continuer(g)
      derriere('jeu')
    },
  },
  'b2.creer': {
    prepare: (x) => (seul(x), accueil(x)),
    gestes: async (g) => {
      await continuer(g)
      appuie(S('account.createAnAccount'))
      derriere('jeu')
    },
  },
  b3: {
    prepare: (x) => (seul(x), accueil(x), cherche(x)),
    gestes: async (g) => {
      await continuer(g)
      appuie(S('account.continueWithoutAnAccount'))
      await g.attend(50)
    },
  },
  v1: { prepare: seul },
  s1: { pret: '.hero .line', prepare: ({ m, r }) => ((m.accounts.length = 0), void (r.welcome_state = { show: false, card: true, card_final: true, relay: '' })) },
  s2: { pret: '.hero .line',
    prepare: ({ m, r, fr }) => ((m.accounts.length = 0), (r.welcome_paired_hint = true), (r.pair_start = { state: 'ready', code: '482913' }), (r.pair_poll = 'main'), void ((r.snapshot as { discovered: unknown[] }).discovered = [trouve(fr)])),
    gestes: async (g) => {
      g.clic('.plus button')
      await g.attend(50)
      document.querySelector<HTMLElement>('.plus-menu button')?.click()
      await g.attend(50)
      g.clic('.page .strong')
      await g.attend(140)
      g.dit('discovered', [])
      appuie(S('common.backToHome'))
      await g.attend(50)
    },
  },
  s3: { pret: '.hero .line',
    prepare: ({ m, r }) => {
      m.accounts.length = 0
      r.welcome_away_hint = true
      // L'accueil derrière reste celui de la maquette ; seul le nom de la question change.
      Object.assign(m.computers[0], { online: false, wake: [] })
    },
    gestes: (g) => {
      g.modele.computers[0].name = g.modele.computers[1].name
      g.dit('computers', structuredClone(g.modele.computers))
      return g.attend(50).then(() => g.clic('.hero .kn-bt.primary'))
    },
  },
  m8: {
    pret: '.hero .line',
    prepare: ({ r, fr }) => void (r.app_info = { ...(r.app_info as object), update: { version: '0.91', channel: 'stable', notes: ['addingAComputerTakesA', 'aFailedConnectionSaysWhy', 'theTvConnectsToYour'].map((k) => `- **${S(`update.${k}`)}** …`).join('\n'), page: '', file: '', size: 0 }, lang: fr ? 'fr' : 'en' }),
    gestes: (g) => g.clic('.top .new button'),
  },
  m1: { pret: '.hero .line', prepare: offre({ kind: 'update', version: '0.91' }) },
  m2: { pret: '.hero .line', prepare: offre({ kind: 'installing' }, { station_pending: 'update' }) },
  m3: { pret: '.hero .line',
    prepare: (x) => (offre({ kind: 'update', version: '0.91' })(x), void (x.r.station_update = () => Promise.reject({ kind: 'in_session', device: x.fr ? 'iPhone de Camille' : 'Camille’s iPhone', message: '', seconds: null }))),
    gestes: async (g) => {
      g.clic('.band button')
      await g.attend(50)
    },
  },
  m4: { pret: '.hero .line',
    prepare: offre({ kind: 'update', version: '0.91' }),
    gestes: async (g) => {
      g.dit('station-outcome', { id: 'main', outcome: 'update_failed' })
      await g.attend(100)
    },
  },
  m5: { pret: '.hero .line', prepare: offre({ kind: 'setup', version: '0.91' }) },
  m6: { pret: '.hero .line', prepare: offre({ kind: 'away', version: '0.91' }, { away: true }) },
  m7: { pret: '.hero .line',
    prepare: ({ r, m }) => {
      const s = r.snapshot as { version: string }
      s.version = '0.91'
      r.take_station_notice = { app: '0.91', stations: m.computers.filter((c) => c.online && !c.account).map((c) => ({ id: c.id, name: c.name, version: '0.91' })) }
    },
  },
  h: { pret: '.hero .line' },
}

// ── Ajouter, rejoindre ──────────────────────────────────────────────────────
const candidat = (fr: boolean) => ({ ...trouve(fr), fingerprint_short: EMP })
const ajoute = (suite?: (g: Gestes) => Promise<void> | void, prepare?: (x: Decor) => void): Ecran => ({
  prepare: (x) => {
    decouvre(x)
    // Le même que dans la maquette : un seul ordinateur du réseau, celui de l'accueil déjà ajouté.
    for (const c of x.m.computers) if (c.id !== 'main') c.away = true
    x.r.pair_start = { state: 'ready', code: '482913' }
    x.r.pair_poll = 'pending'
    x.r.probe_address = candidat(x.fr)
    prepare?.(x)
  },
  gestes: async (g) => {
    g.clic('.plus button')
    await g.attend(50)
    document.querySelector<HTMLElement>('.plus-menu button')?.click()
    await g.attend(50)
    await suite?.(g)
    await g.attend(50)
  },
})
const parCode = async (g: Gestes) => {
  g.clic('.page .strong')
  await g.attend(50)
}
const parAdresse = async (g: Gestes) => {
  appuie(S('add.enterAnAddress'))
  await g.attend(50)
  await tape(g, '.page input', '192.168.1.24')
}
const valide = async (g: Gestes) => {
  g.clic('.page .kn-bt.primary')
  await g.attend(50)
}
const rejoint = (suite?: (g: Gestes) => Promise<void> | void, prepare?: (x: Decor) => void): Ecran => ({
  prepare: (x) => {
    x.r.share_defaults = { name: x.d.personne, quality: 'auto' }
    prepare?.(x)
  },
  gestes: async (g) => {
    g.clic('.plus button')
    await g.attend(50)
    document.querySelectorAll<HTMLElement>('.plus-menu button')[1]?.click()
    await g.attend(50)
    await suite?.(g)
    await g.attend(50)
  },
})
const code = async (g: Gestes) => {
  await tape(g, '.page input', '305718')
  g.clic('.page .kn-bt.primary')
  await g.attend(50)
}
const attendu = { kind: 'pending', wait: 1 }
/** Une session d'invité qui finit : `cause`, ce que la Station a dit. */
const invite = (cause: string): Ecran =>
  rejoint(
    async (g) => {
      await tape(g, '.page input', '305718')
      g.clic('.page .kn-bt.primary')
      await g.attend(200)
      g.dit('session-picture', 'guest-1')
      await g.attend(0)
      g.dit('session-shown', 'guest-1')
      await g.attend(60)
      g.dit('session-ended', { id: 'guest-1', summary: { error: '-', cause, median_ms: null, p95_ms: null, seconds: 60 } })
      await g.attend(50)
      derriere('jeu2')
    },
    ({ r, fr }) => {
      r.share_join = { kind: 'joined', id: 'guest-1', title: nom(fr, 'sam'), host: 'Sam', role: 'gamepads', fingerprint: null }
      r.share_connect = { screens: 1, windowed: false }
    },
  )
const connu = (problem: string, plus: object = {}): Ecran => ({ prepare: ({ r, fr }) => void (r.probe_address = { ...candidat(fr), fingerprint_short: EMP }), gestes: echoue('-', { problem, fingerprint_short: 'B21D 6E07 90AF C348', ...plus }).gestes })
const ajouter: Record<string, Ecran> = {
  a1: ajoute(undefined, (x) => {
    cherche(x)
    x.m.computers[0].away = true
  }),
  a2: ajoute(parCode),
  a3: ajoute(async (g) => (await parCode(g), await g.attend(140)), ({ r }) => void (r.pair_poll = 'refused')),
  a4: ajoute(() => appuie(S('add.pasteALink'))),
  'a4.faux': ajoute(
    async (g) => {
      appuie(S('add.pasteALink'))
      await g.attend(50)
      await tape(g, '.page input', 'kybernow://')
      g.clic('.page .kn-bt.primary')
    },
    ({ r }) => void (r.parse_link = () => Promise.reject('-')),
  ),
  a5: ajoute(parAdresse),
  'a5.cherche': ajoute(
    async (g) => {
      await parAdresse(g)
      g.clic('.page .kn-bt.primary')
    },
    ({ r }) => void (r.probe_address = jamais),
  ),
  'a5.rien': ajoute(
    async (g) => {
      await parAdresse(g)
      await tape(g, '.page input', '192.168.1.0')
      await valide(g)
    },
    ({ r }) => void (r.probe_address = () => Promise.reject('-')),
  ),
  a6: ajoute(async (g) => (await parAdresse(g), await valide(g))),
  a7: ajoute(async (g) => {
    await parAdresse(g)
    await valide(g)
    appuie(S('checkComputer.theyreDifferent'))
  }),
  a8: ajoute(async (g) => {
    await parAdresse(g)
    await valide(g)
    await valide(g)
  }),
  a9: {
    ...ajoute(async (g) => {
      await parCode(g)
      await g.attend(140)
    }, ({ r, m, fr, image }) => {
      r.pair_poll = () => {
        m.computers.push({ ...m.computers[0], id: 'salon', name: nom(fr, 'salon'), preview: image('jeu.webp'), account: null })
        ecoute?.()
        return 'salon'
      }
      m.accounts.length = 0
    }),
  },
  p1: connu('password_refused'),
  p2: connu('reinstalled'),
  x4: echoue('-', { problem: 'password_refused', by_code: true }),
  x5: {
    gestes: async (g) => {
      await relie(g)
      g.dit('session-ended', { id: 'main', summary: { error: '-', cause: 'remote_off', median_ms: null, p95_ms: null, seconds: 0 } })
    },
  },
  x6: { ...echoue('-', { online: false }), prepare: ({ r, m }) => ((m.accounts.length = 0), void (r.on_other_network = true)) },
  x7: { ...echoue('-', {}), prepare: () => void Object.defineProperty(navigator, 'onLine', { value: false }) },
  j1: rejoint(),
  'j1.cherche': rejoint(code, ({ r }) => void (r.share_join = jamais)),
  j2: { ...rejoint(code, ({ r }) => ((r.share_join = attendu), void (r.share_wait = jamais))) },
  j3: rejoint(code, ({ r }) => ((r.share_join = attendu), void (r.share_wait = () => Promise.reject({ kind: 'refused', text: '-' })))),
  j4: rejoint(code, ({ r }) => ((r.share_join = attendu), void (r.share_wait = () => Promise.reject({ kind: 'expired', text: '-' })))),
  j5: rejoint(code, ({ r }) => void (r.share_join = () => Promise.reject({ kind: 'no_share', text: '-' }))),
  j6: rejoint(code, ({ r }) => void (r.share_join = () => Promise.reject({ kind: 'full', text: '-' }))),
  f1: invite('share_stopped'),
  f2: invite('share_removed'),
  f4: {
    gestes: async (g) => {
      await relie(g)
      g.dit('session-picture', 'main')
      await g.attend(0)
      g.dit('session-shown', 'main')
      await g.attend(60)
      g.dit('session-ended', { id: 'main', summary: { error: S('sessionStopped.hasntAnsweredFor20Seconds', { n: g.modele.computers[0].name as string }), median_ms: null, p95_ms: null, seconds: 60 } })
    },
  },
}
/** `computers` après un ajout : posé par la vitrine, qui connaît les écoutes. */
let ecoute: (() => void) | null = null
const a9 = ajouter.a9.gestes!
ajouter.a9.gestes = (g) => ((ecoute = () => g.dit('computers', structuredClone(g.modele.computers))), a9(g))

// ── Compte ──────────────────────────────────────────────────────────────────
const relais = (r: object) => (x: Decor) => ((x.m.accounts.length = 0), (x.r.account_sign_in = null), void (x.r.account_probe = r))
const connecte = async (g: Gestes) => {
  appuie(tx('link', 'home.connectAccount'))
  await g.attend(50)
}
const autre = (adresse: string) => async (g: Gestes) => {
  await connecte(g)
  appuie(S('relay.anotherRelay'))
  await g.attend(50)
  if (!adresse) return
  await tape(g, '.page input', adresse)
  await g.attend(480)
}
const ok = (relay: string, accounts: boolean, approval = false) => ({ relay, version: '', accounts, approval, sso: [], status: '', help: null })
const ferme = 'relais.studio-meridien.org'
const demande = (status: string): Ecran => ({
  prepare: (x) => (relais(ok(ferme, false, true))(x), void (x.r.account_request_access = { relay: ferme, code: '7KD2-M9QX', status, text: '' })),
  gestes: async (g) => {
    await autre(ferme)(g)
    await quand(g, S('relay.requestAccess'))
    await g.attend(50)
    g.clic('.page .kn-bt.primary')
    await g.attend(50)
  },
})
const compte: Record<string, Ecran> = {
  k1: { prepare: relais({}), gestes: connecte },
  k3: {
    prepare: relais({}),
    gestes: async (g) => {
      await connecte(g)
      g.dit('account-sign-in', { kind: 'signed_in', account: 'Camille' })
      await g.attend(50)
    },
  },
  r1: { prepare: relais(ok('relais.exemple.org:9443', true)), gestes: autre('relais.exemple.org:9443') },
  r2: { prepare: relais(ok('relais-du-salon.exemple.org', false)), gestes: autre('relais-du-salon.exemple.org') },
  r3: { prepare: relais(() => Promise.reject('-')), gestes: autre('ancien-relais.exemple.org') },
  'r1.verif': { prepare: relais(jamais), gestes: autre('relais.exemple.net') },
  'r1.muet': { prepare: relais(() => Promise.reject('-')), gestes: autre('relais-muet.exemple.org') },
  d1: {
    prepare: relais(ok(ferme, false, true)),
    gestes: async (g) => {
      await autre(ferme)(g)
      await quand(g, S('relay.requestAccess'))
      await g.attend(50)
    },
  },
  d2: demande('pending'),
  d3: demande('accepted'),
  d4: demande('denied'),
}

// ── Prêt ────────────────────────────────────────────────────────────────────
const maintenant = () => Date.now() / 1000
/** Il est 16 h 40, comme dans la maquette : le prêt finit à 18 h. */
function heure() {
  const zero = new Date().setHours(16, 40, 0, 0)
  const depuis = performance.now()
  Date.now = () => zero + performance.now() - depuis
}
const prete = (plus: object, gestes?: Ecran['gestes']): Ecran => ({
  pret: '.loan, .hero .line',
  prepare: ({ m }) => {
    heure()
    const n = maintenant()
    m.computers[0].lend = { state: 'lent', name: 'Sam', since: n - 4800 * (0.34 / 0.66), until: n + 4800, connected: true, notice_at: null, notice: null, ...plus }
  },
  gestes: async (g) => {
    await gestes?.(g)
    clair()
  },
})
const ami = (state: string, gestes?: Ecran['gestes'], prepare?: (x: Decor) => void): Ecran => ({
  choisi: 'ami',
  pret: '.loan, .surface',
  prepare: (x) => {
    x.r.lend_friends = [{ id: 'ami', owner: 'Camille', computer: '', login: 'sam', remember: true, state, slot: { now: false, next: { start: samedi(14), end: samedi(18) } }, relay: false }]
    x.r.share_defaults = { name: 'Sam', quality: 'auto' }
    prepare?.(x)
  },
  gestes: async (g) => {
    derriere('jeu')
    await gestes?.(g)
    clair()
  },
})
function samedi(h: number) {
  const d = new Date()
  d.setDate(d.getDate() + ((6 - d.getDay() + 7) % 7 || 7))
  d.setHours(h, 0, 0, 0)
  return d.getTime() / 1000
}
const emprunte = async (g: Gestes) => {
  g.clic('.loan .kn-bt.primary')
  await g.attend(50)
}
const motDePasse = async (g: Gestes) => {
  await emprunte(g)
  await tape(g, '.borrow input[type=password]', 'meridien')
}
let refuse: (() => void) | null = null
const attente = { kind: 'pending', wait: 1, host: 'Camille' }
const finit = (lend: object) => ({
  gestes: async (g: Gestes) => {
    g.dit('session-ended', { id: 'loan', summary: { error: null, median_ms: null, p95_ms: null, seconds: 60 }, lend: { host: 'Camille', text: null, come_back: false, left: false, ...lend } })
    await g.attend(50)
  },
})
const pose = (ask: object): Ecran => ({
  prepare: ({ m }) => void (m.computers[0].lend_ask = { id: 'r', name: 'Sam', slot: false, app: 'mac', away: true, steam: 'friend', ends: maintenant() + 120, ...ask }),
})
const pret: Record<string, Ecran> = {
  'hote.app.demande': pose({}),
  // Vue il y a deux secondes : il en reste 118.
  'hote.app.creneau': { ...pose({ slot: true }), prepare: (x) => (pose({ slot: true }).prepare!(x), void answerBy('main r', maintenant() - 2)) },
  'hote.app.arrivee': prete({ state: 'preparing' }),
  'hote.app.lanceur': prete({}),
  'hote.app.jeu': prete({}),
  'hote.app.preavis': prete({ notice_at: 0, notice: 'taken_back' }),
  'hote.app.fin': prete({}, async (g) => {
    g.dit('computers', g.modele.computers.map((c, i) => (i ? c : { ...c, lend: { ...(c.lend as object), notice_at: maintenant() + 1 } })))
    await g.attend(60)
    g.dit('computers', g.modele.computers.map((c, i) => (i ? c : { ...c, lend: null })))
  }),
  'hote.app.coupure': prete({}, async (g) => {
    g.dit('computers', g.modele.computers.map((c, i) => (i ? c : { ...c, lend: { ...(c.lend as object), connected: false } })))
  }),
  'ami.ordi.libre': ami('free'),
  'ami.ordi.occupe': ami('busy'),
  'ami.ordi.ailleurs': ami('lent'),
  'ami.ordi.verrou': ami('locked'),
  'ami.ordi.off': ami('off'),
  'ami.ordi.hors': ami('offline'),
  'ami.ordi.motdepasse': ami('password', motDePasse),
  'ami.ordi.motdepasse.faux': ami('password', async (g) => {
    await motDePasse(g)
    g.clic('.borrow .kn-bt.primary')
    await g.attend(50)
  }, ({ r }) => void (r.lend_borrow = () => Promise.reject(t('lend.refused_credentials')))),
  'ami.ordi.demande': ami('busy', emprunte, ({ r }) => ((r.lend_borrow = attente), void (r.lend_wait = jamais))),
  'ami.ordi.muet': ami('busy', async (g) => {
    await emprunte(g)
    refuse?.()
    await g.attend(1160)
  }, ({ r }) => {
    r.lend_borrow = attente
    r.lend_wait = () => new Promise((_, non) => (refuse = () => {
      // Deux minutes plus tard.
      const t = Date.now() + 121_000
      Date.now = () => t
      setTimeout(() => non(L('didntAnswer', { h: 'Camille' })), 1100)
    }))
  }),
  'ami.ordi.creneau': ami('free', emprunte, ({ r }) => ((r.lend_borrow = jamais), void ((r.snapshot as { sessions: string[] }).sessions = ['studio']))),
  'ami.ordi.invitation': { ...rejoint(async (g) => (await code(g), await g.attend(50), derriere('jeu2')), ({ r, d }) => void (r.share_join = { kind: 'invite', ticket: 1, computer: d.ordinateurs[0].nom })) },
  'ami.ordi.refus': ami('busy', emprunte, ({ r }) => ((r.lend_borrow = attente), void (r.lend_wait = () => Promise.reject(L('declined', { h: 'Camille' }))))),
  'ami.ordi.fin': ami('free', finit({}).gestes),
  'ami.ordi.rendu': ami('free', finit({ left: true }).gestes),
  'ami.ordi.coupure': ami('free', finit({ come_back: true }).gestes),
  'ami.ordi.lien': { ...ami('free'), prepare: ({ r, fr }) => ((r.take_action = { kind: 'borrow', link: 'kybernow://lend' }), void (r.lend_invite = { login: 'sam', host: fr ? 'Camille' : 'Camille', relay: false })) },
}
/** La fenêtre du code, ouverte depuis les réglages : la même, posée sur l'accueil. */
const fenetre = (avec: boolean): Ecran => ({
  gestes: async (g) => {
    const [{ mount }, { default: LendCode }, { matrix }] = await Promise.all([import('svelte'), import('../settings/LendCode.svelte'), import('./vitrine-qr')])
    const target = document.createElement('div')
    target.className = 'kn over'
    Object.assign(target.dataset, { theme: document.querySelector<HTMLElement>('.kn')!.dataset.theme, tint: 'spectre' })
    document.getElementById('app')!.append(target)
    const code = { code: '724 056', link: '', web: '', duration: 7200, steam: 'friend' as const, expires: 0, relay: null, qr: matrix }
    mount(LendCode, { target, props: { open: true, name: g.modele.computers[0].name as string, code: avec ? code : null, apps: [{ name: 'Steam', kind: 'steam' }, ...'12345'.split('').map((x) => ({ name: x, kind: 'exe' }))], duration: 7200, steam: 'friend' as const, onclose() {}, oncreate() {}, oncancel() {}, oncopy: async () => true } })
    await g.attend(50)
    clair()
  },
})
Object.assign(pret, { 'hote.app.code': fenetre(true), 'hote.app.code.creation': fenetre(false) })
const preavis = pret['hote.app.preavis'].prepare!
pret['hote.app.preavis'].prepare = (x) => (preavis(x), void ((x.m.computers[0].lend as { notice_at: number }).notice_at = maintenant() + 118))

// ── Consoles ────────────────────────────────────────────────────────────────
const NOMS = { ps5: ['PS5 du salon', 'Living room PS5'], ps4: ['PS4 de la chambre', 'Bedroom PS4'] }
const ps4 = (fr: boolean): PsFound => ({ host_id: '4', name: NOMS.ps4[fr ? 0 : 1], model: 'PS4', address: '192.168.1.71', state: 'ready', target: '', running_app: null })
const ps5 = (fr: boolean, plus: Partial<PsConsole> = {}): PsConsole => ({
  id: 'ps-1',
  host_id: '1',
  name: NOMS.ps5[fr ? 0 : 1],
  model: 'PS5',
  address: '192.168.1.70',
  status: 'on',
  running_app: fr ? 'Nuit boréale' : 'Northern Night',
  accounts: [
    { id: 'c1', name: 'Camille_K' },
    { id: 'c2', name: 'Leo-du-salon' },
  ],
  chosen: 'c1',
  free_accounts: 0,
  custom: false,
  hdr: true,
  waking: false,
  reaching: false,
  in_session: false,
  found: null,
  ...plus,
})
const COMPTES = [
  { id: 'c1', name: 'Camille_K', consoles: 2 },
  { id: 'c2', name: 'Leo-du-salon', consoles: 1 },
]
let ps4Seule = false
const joue = (plus: Partial<PsConsole> = {}, gestes?: Ecran['gestes'], prepare?: (x: Decor) => void): Ecran => ({
  choisi: 'ps-1',
  pret: '.hero h1',
  prepare: (x) => {
    x.r.ps_state = { accounts: COMPTES, consoles: [ps5(x.fr, plus)], found: [ps4(x.fr)], searched: true }
    x.r.home_hdr = true
    ;(x.r.snapshot as { this_pc: { hdr: boolean } }).this_pc.hdr = true
    // La maquette ne montre que les deux premiers ordinateurs.
    x.m.computers.splice(2)
    prepare?.(x)
  },
  gestes: async (g) => {
    derriere(localStorage.getItem('kybernow.selected') === 'ps-4' || ps4Seule ? 'rue' : 'jeu2')
    await gestes?.(g)
  },
})
/** Une PS4 du réseau, choisie. */
const neuve = (gestes?: Ecran['gestes'], prepare?: (x: Decor) => void): Ecran =>
  joue({}, gestes, (x) => {
    const f = ps4(x.fr)
    x.r.ps_state = { accounts: COMPTES, consoles: [ps5(x.fr), ps5(x.fr, { id: 'ps-4', host_id: '4', name: f.name, model: 'PS4', status: 'on', running_app: null, accounts: [], chosen: null, free_accounts: 2, found: f })], found: [f], searched: true }
    localStorage.setItem('kybernow.selected', 'ps-4')
    prepare?.(x)
  })
const associe = (suite?: (g: Gestes) => Promise<void> | void, refus?: string) =>
  neuve(
    async (g) => {
      g.clic('.hero .kn-bt.primary')
      await g.attend(50)
      await suite?.(g)
      await g.attend(50)
      clair()
    },
    ({ r }) => void (r.ps_pair = refus ? () => Promise.reject(G(refus)) : 'ps-4'),
  )
const avecCode = (chiffres?: string) => async (g: Gestes) => {
  document.querySelector<HTMLElement>('.ps-pair .row')?.click()
  await g.attend(50)
  if (!chiffres) return
  await tape(g, '.ps-pair input', chiffres)
  g.clic('.ps-pair .kn-bt.primary')
}
const etagere = (suite?: (g: Gestes) => Promise<void> | void, prepare?: (x: Decor) => void) =>
  joue(
    {},
    async (g) => {
      appuie(G('common.accountsAndConsoles'))
      await g.attend(50)
      await suite?.(g)
      await g.attend(50)
      clair()
    },
    prepare,
  )
const touche = (key: number): PsInput => ({ key })
function disposition(fr: boolean) {
  const b: [PsInput, string][] = [
    [touche(26), 'left_stick_up'],
    [touche(22), 'left_stick_down'],
    [touche(4), 'left_stick_left'],
    [touche(7), 'left_stick_right'],
    [touche(44), 'cross'],
    [touche(40), 'cross'],
    [touche(6), 'circle'],
    [touche(42), 'circle'],
    [touche(21), 'square'],
    [touche(9), 'triangle'],
    [touche(20), 'l1'],
    [touche(8), 'r1'],
    [{ mouse: 1 }, 'l2'],
    [{ mouse: 0 }, 'r2'],
    [touche(225), 'l3'],
    [touche(25), 'r3'],
    [{ mouse: 2 }, 'r3'],
    [touche(82), 'dpad_up'],
    [touche(81), 'dpad_down'],
    [touche(80), 'dpad_left'],
    [touche(79), 'dpad_right'],
    [touche(41), 'options'],
    [touche(50), 'create'],
    [touche(53), 'ps'],
    [touche(43), 'touchpad'],
  ]
  const n = (a: string, c: string) => (fr ? a : c)
  return {
    id: 'ps-1',
    name: '',
    model: 'PS5',
    settings: { resolution: 'auto', fps: 60, bitrate_kbps: null, codec: 'auto', hdr: true, fullscreen: true, upscale: true, sharpness: 40, rumble: 100, triggers: 100 },
    layout: { bindings: b, mouse_stick: true, sensitivity: 1, curve: 0.8, deadzone: 0.2, invert_y: false },
    key_names: {
      26: n('Z', 'W'), 22: 'S', 4: n('Q', 'A'), 7: 'D', 44: n('Espace', 'Space'), 40: n('Entrée', 'Return'), 6: 'C', 42: n('Effacement', 'Backspace'), 21: 'R', 9: 'F', 20: n('A', 'Q'), 8: 'E', 225: n('Maj gauche', 'Left Shift'), 25: 'V',
      82: '↑', 81: '↓', 80: '←', 79: '→', 41: n('Échap', 'Esc'), 50: n('*', '\\'), 53: n('²', '`'), 43: 'Tab',
    },
  }
}
const regle = (rubrique: number) =>
  joue(
    {},
    async (g) => {
      appuie(G('common.consoleSettings'))
      await g.attend(50)
      if (rubrique) document.querySelectorAll<HTMLElement>('.ps-settings .rubric')[rubrique]?.click()
      await g.attend(50)
      clair()
    },
    ({ r, fr }) => void (r.ps_settings = disposition(fr)),
  )
const part = (plus: Partial<PsConsole>): Ecran =>
  joue(
    plus,
    async (g) => {
      g.clic('.hero .kn-bt.primary')
      await g.attend(50)
      g.dit('session-status', { id: 'ps-1', phase: plus.status ? 'preparing' : 'first_images', detail: null })
      await g.attend(50)
    },
    ({ r }) => void (r.ps_play = { windowed: false }),
  )
const consoles: Record<string, Ecran> = {
  accueil: joue(),
  ps4: joue({ name: '', model: 'PS4', running_app: null }, undefined, (x) => {
    const c = (x.r.ps_state as { consoles: PsConsole[] }).consoles[0]
    ps4Seule = true
    c.name = NOMS.ps4[x.fr ? 0 : 1]
    c.running_app = x.fr ? 'Nuit boréale' : 'Northern Night'
    // La PS5 est associée, elle aussi.
    const etat = x.r.ps_state as { consoles: PsConsole[]; found: PsFound[] }
    etat.found = []
    etat.consoles = [c, { ...c, id: 'ps-5', host_id: '5', name: NOMS.ps5[x.fr ? 0 : 1], model: 'PS5', running_app: null }]
  }),
  veille: joue({ status: 'standby', running_app: null }),
  hors: joue({ status: 'offline', running_app: null }),
  relais: joue({ status: 'away', running_app: null }, undefined, ({ m }) => void (m.computers[1].away = true)),
  reseau: neuve(),
  comptes: associe(),
  sony: associe((g) => (void g, document.querySelectorAll<HTMLElement>('.ps-pair .row')[2]?.click())),
  main: associe(async (g) => {
    document.querySelectorAll<HTMLElement>('.ps-pair .row')[2]?.click()
    await g.attend(50)
    appuie(G('pairing.enterTheIdByHand'))
  }),
  code: associe(avecCode()),
  refus: associe(avecCode('40961872'), 'pairing.codeRefusedItChangesEvery'),
  muet: associe(avecCode('40961873'), 'pairing.theConsoleIsntAnsweringKeep'),
  crefus: associe(avecCode('22222222'), 'pairing.theConsoleRefusesThisAccount'),
  pret: associe(avecCode('40961873')),
  liste: etagere(),
  envoyer: etagere(
    () => appuie(G('accounts.sendToADevice')),
    ({ r, d }) => void (r.ps_handoff_discover = [d.appareils[0], d.appareils[3]].map((a, i) => ({ name: a.name, platform: i ? 'macos' : 'tvos', address: String(i) }))),
  ),
  recevoir: etagere(
    () => {
      // Le temps s'arrête : la maquette est photographiée à 5:00.
      const t = Date.now()
      Date.now = () => t
      appuie(G('accounts.receiveFromAnotherDevice'))
    },
    ({ r }) => void (r.ps_handoff_receive = '482 913'),
  ),
  image: regle(0),
  touches: regle(1),
  'touches.2': regle(1),
  'touches.bas': regle(1),
  manette: regle(2),
  connexion: part({}),
  'connexion.veille': part({ status: 'standby', running_app: null }),
}

const sous = (p: string, l: Record<string, Ecran>) => Object.fromEntries(Object.entries(l).map(([k, e]) => [`${p}.${k}`, e]))
export const ECRANS: Record<string, Ecran | undefined> = { ...sous('bienvenue.ordi', bienvenue), ...sous('ajouter.ordi', ajouter), ...sous('compte.ordi', compte), ...sous('pret', pret), ...sous('console', consoles) }
