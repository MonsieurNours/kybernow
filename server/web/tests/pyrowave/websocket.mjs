// Le chemin WebSocket, sans réseau ni vrai Kyber : un faux Kyber (TLS) envoie des images de la taille de celles de
// PyroWave, un Admin d'essai les relaie en HTTPS, Chrome les reçoit. Admin ne touche à rien d'autre sur cet ordinateur :
// données dans un dossier jetable, ni relais, ni annonce, ni service de Kyber.
//   node server/web/tests/pyrowave/websocket.mjs <kyber-admin> [Mbit/s à images par seconde, ex. 331x60 746x60]
// Dire avec les chiffres : la machine, sa charge, et si Admin est compilé avec optimisation (--release).
import { spawn, spawnSync } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import https from 'node:https'
import { cpus, loadavg, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { ouvreChrome } from '../../../../tests/maquettes/moteur/chrome.mjs'

const [admin, ...asked] = process.argv.slice(2)
if (!admin || !existsSync(admin)) {
  console.error('usage : node websocket.mjs <chemin de kyber-admin> [331x60 746x60 …]')
  process.exit(64)
}
// Débits de la règle (docs/pyrowave.md) : 1080p, 1440p, 4K, 4K en 4:4:4.
const runs = (asked.length ? asked : ['80x60', '186x60', '331x60', '600x60', '746x60', '1119x60']).map((r) => r.split('x').map(Number))
const SECONDS = 6
const dir = mkdtempSync(join(tmpdir(), 'kn-ws-'))
const kyber = join(dir, 'kyber')
mkdirSync(kyber)
writeFileSync(join(dir, 'kyber-admin.toml'), '[relay]\nserver = ""\n')
writeFileSync(join(kyber, 'kyber_config.toml'), '\n')
const key = join(dir, 'k.pem')
const crt = join(dir, 'c.pem')
spawnSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '2', '-subj', '/CN=essai', '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', key, '-out', crt])
const der = spawnSync('openssl', ['x509', '-in', crt, '-outform', 'der']).stdout
const fingerprint = 'sha256:' + createHash('sha256').update(der).digest('hex')

/** Une trame binaire WebSocket de `n` octets, longueur sur 64 bits. */
function head(n) {
  const h = Buffer.alloc(10)
  h[0] = 0x82
  h[1] = 127
  h.writeBigUInt64BE(BigInt(n), 2)
  return h
}
const fake = https.createServer({ key: readFileSync(key), cert: readFileSync(crt) }, (_, r) => r.end('ok'))
fake.on('upgrade', (q, s) => {
  const [, mbps, fps] = /video_(\d+)_(\d+)/.exec(q.url).map(Number)
  const accept = createHash('sha1').update(q.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64')
  s.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`)
  s.setNoDelay(true)
  const size = Math.round((mbps * 1e6) / 8 / fps)
  const t0 = performance.now()
  let i = 0
  let over = false
  const send = () => {
    if (over) return
    while (performance.now() - t0 >= (i * 1000) / fps) {
      const image = Buffer.alloc(size, 7)
      image.writeDoubleLE(performance.timeOrigin + performance.now(), 0)
      image.writeUInt32LE(i++, 8)
      s.write(head(size))
      s.write(image)
      if (s.writableLength > 5e8) return void ((over = true), s.destroy())
    }
    setTimeout(send, 1)
  }
  s.on('close', () => (over = true)).on('error', () => (over = true))
  send()
})
const port = await new Promise((ok) => fake.listen(0, '127.0.0.1', () => ok(fake.address().port)))
const free = await new Promise((ok) => {
  const s = https.createServer().listen(0, '127.0.0.1', () => {
    const p = s.address().port
    s.close(() => ok(p))
  })
})
const station = spawn(resolve(admin), ['--listen', `127.0.0.1:${free}`, '--data-dir', dir, '--kyber-dir', kyber, '--no-announce'], {
  stdio: 'ignore',
  env: { ...process.env, KYBERNOW_KYBER_PLIST: '/dev/null', KYBERNOW_NO_ANNOUNCE: '1', KYBERNOW_KYBER_ADDR: `127.0.0.1:${port}`, KYBERNOW_KYBER_FINGERPRINT: fingerprint },
})
let chrome
try {
  const code = join(dir, 'setup-code.txt')
  for (let i = 0; !existsSync(code); i++) {
    if (i > 100 || station.exitCode !== null) throw Error('Admin ne démarre pas')
    await new Promise((ok) => setTimeout(ok, 100))
  }
  chrome = await ouvreChrome()
  const page = await chrome.page()
  await page.d('Security.enable')
  await page.d('Security.setIgnoreCertificateErrors', { ignore: true })
  for (let i = 0; ; i++) {
    const failed = await page.va(`https://127.0.0.1:${free}/link/`).then(() => null, (e) => e)
    if (!failed) break
    if (i > 50) throw failed
    await new Promise((ok) => setTimeout(ok, 200))
  }
  const text = readFileSync(code, 'utf8')
  const body = { code: /[A-Z0-9][A-Z0-9-]{5,}/i.exec(text)?.[0] ?? text.trim(), password: randomBytes(12).toString('base64url') }
  const status = await page.js(`fetch('/api/setup',{method:'POST',headers:{'content-type':'application/json','x-kyber-admin':'1'},body:${JSON.stringify(JSON.stringify(body))}}).then(r=>r.status)`)
  if (status !== 200 && status !== 204) throw Error(`première entrée refusée (${status})`)
  console.log(`${cpus()[0].model}, charge ${loadavg()[0].toFixed(0)}, ${chrome.version}`)
  console.log('| Demandé | Reçu | Images | Retard médian | 95 % | Trous |\n|---|---|---|---|---|---|')
  // La première seconde de chaque connexion ne compte pas : la page et le WebSocket se mettent en route.
  for (const [mbps, fps] of runs) {
    const r = await page.js(`new Promise((ok) => {
      const w = new WebSocket('wss://127.0.0.1:${free}/websocket/video_${mbps}_${fps}'); w.binaryType = 'arraybuffer'
      const late = []; const open = performance.timeOrigin + performance.now()
      let bytes = 0, first = 0, last = -1, holes = 0
      const done = () => { late.sort((a, b) => a - b); const at = (x) => late.length ? late[Math.floor(late.length * x)] : NaN
        ok({ mbps: bytes * 8 / (performance.timeOrigin + performance.now() - first) / 1e3, images: late.length, median: at(.5), p95: at(.95), holes }) }
      w.onmessage = (e) => { const now = performance.timeOrigin + performance.now(), v = new DataView(e.data)
        late.push(now - v.getFloat64(0, true)); const i = v.getUint32(8, true); if (i !== last + 1) holes++; last = i
        if (now - open < 1000) { late.length = 0; holes = 0; return }
        first ||= now; bytes += e.data.byteLength; if (now - first > ${SECONDS * 1000}) { w.onclose = null; w.close(); done() } }
      w.onclose = done })`)
    console.log(`| ${mbps} Mbit/s, ${fps} i/s | ${r.mbps.toFixed(0)} Mbit/s | ${r.images} | ${r.median?.toFixed(1)} ms | ${r.p95?.toFixed(1)} ms | ${r.holes} |`)
  }
} catch (e) {
  console.error(e.message)
  process.exitCode = 1
} finally {
  await chrome?.ferme()
  station.kill()
  fake.close()
  fake.closeAllConnections?.()
  rmSync(dir, { recursive: true, force: true, maxRetries: 5 })
}
