// KYBERNOW_VITRINE : un Admin d'essai, pour lancer la vraie icône sans Station. Il répond aux routes locales avec les
// situations des maquettes et note ce qu'on lui demande. Rien ne sort de l'ordinateur.
//
//   node faux-admin.mjs <dossier> [port]   écrit <dossier>/kybernow.json et <dossier>/admin/local-token, puis écoute
//   curl -k https://127.0.0.1:<port>/essai/win.station.att?langue=fr   change de situation
//   curl -k https://127.0.0.1:<port>/essai/demandes                    ce que l'icône a demandé
//
// Pour une VM : ECOUTE=<adresse de l'hôte côté VM>, et dans la VM une redirection de 127.0.0.1:<port> vers elle.
// VUES=<fichier> reprend des vues déjà calculées (examples/vitrine.rs).
import { execFileSync } from 'node:child_process'
import { createHash, randomBytes, X509Certificate } from 'node:crypto'
import { createServer } from 'node:https'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { vues } from './serveur.mjs'

const dir = resolve(process.argv[2] ?? '.')
const port = Number(process.argv[3] ?? 19443)
mkdirSync(join(dir, 'admin'), { recursive: true })
const [key, cert] = ['cle.pem', 'cert.pem'].map((f) => join(dir, f))
execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '2', '-subj', '/CN=localhost', '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', key, '-out', cert], { stdio: 'ignore' })
const der = new X509Certificate(readFileSync(cert)).raw
const fingerprint = 'sha256:' + createHash('sha256').update(der).digest('hex').match(/../g).join(':')
const token = randomBytes(16).toString('hex')
writeFileSync(join(dir, 'kybernow.json'), JSON.stringify({ console_port: port, console_fingerprint: fingerprint, version: '0.90.0' }))
writeFileSync(join(dir, 'admin/local-token'), token)

const all = process.env.VUES ? JSON.parse(readFileSync(process.env.VUES)) : vues()
const asked = []
let now
/** L'état de la maquette, ramené à maintenant : ses durées restent les siennes. */
function pose(id, lang = 'fr') {
  const { input } = all[id][lang]
  const shift = Math.floor(Date.now() / 1000) - input.now
  now = JSON.parse(JSON.stringify(input.state), (k, v) => (['ended_at', 'started_at', 'since', 'until', 'at'].includes(k) && typeof v === 'number' ? v + shift : v))
  now.console_port = port
  now.displays = input.displays.map((d, i) => ({ ...d, image: undefined, x: i * 2560, y: 0 }))
}
pose('win.station.repos')

createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (q, r) => {
  const url = new URL(q.url, 'https://x')
  // Longueur annoncée, comme le vrai Admin : l'icône ne lit pas une réponse découpée.
  const answer = (v, code = 200) => {
    const text = Buffer.from(JSON.stringify(v))
    r.writeHead(code, { 'content-type': 'application/json', 'content-length': text.length }).end(text)
  }
  let body = ''
  q.on('data', (b) => (body += b)).on('end', () => {
    if (url.pathname === '/essai/demandes') return answer(asked.splice(0))
    if (url.pathname.startsWith('/essai/')) {
      const id = url.pathname.slice(7)
      if (!all[id]) return answer({ error: 'situation inconnue' }, 404)
      pose(id, url.searchParams.get('langue') ?? 'fr')
      return answer({ ok: id })
    }
    if (url.pathname === '/api/session') return answer({ configured: true })
    if (!url.pathname.startsWith('/api/local/') || q.headers['x-kyber-local'] !== token) return answer({ error: 'jeton local absent' }, 403)
    const path = url.pathname.slice(11)
    if (path === 'state') return answer(now)
    asked.push(`${q.method} ${url.pathname} ${body}`.trim())
    if (path === 'displays') return answer(now.displays)
    if (path === 'share/open') now.share = structuredClone(all['win.station.partager.code'].fr.input.state.share)
    if (path === 'share' && q.method === 'DELETE') return (now.share = null), answer({ ok: true })
    if (path === 'share/code') now.share.code = '418226'
    if (path.startsWith('share')) return answer(now.share ?? { open: false })
    if (path === 'lend/code') now.lend.code = q.method === 'DELETE' ? null : structuredClone(all['win.station.preter.code'].fr.input.state.lend.code)
    if (path.startsWith('lend/requests/')) now.lend.requests = []
    if (path.startsWith('lend')) return answer(now.lend)
    if (path.startsWith('pair/')) now.pair_requests = []
    if (path === 'recording/stop') now.recording = { ...now.recording, active: false, last: { ended_at: Math.floor(Date.now() / 1000), seconds: 134, file: 'KyberNow essai.mp4' } }
    if (path === 'end') now.activity.live = null
    if (path === 'update/check') return answer({ available: false, error: null })
    if (path === 'update/install') return answer({ error: 'Essai : rien à installer.' }, 409)
    if (path === 'update') return answer({ current: '0.90.0', installing: false })
    answer({ ok: true })
  })
}).listen(port, process.env.ECOUTE ?? '127.0.0.1', () => console.log(`Admin d'essai : https://${process.env.ECOUTE ?? '127.0.0.1'}:${port}/, dossier ${dir}`))
