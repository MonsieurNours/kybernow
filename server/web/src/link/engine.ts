// Le moteur web de Kyber (kyclient_wasm), servi par la console à côté de la
// page (/link/kyclient_wasm.js, relayé depuis le /webclient/ de Kyber).
// On n'en garde que l'essentiel : se connecter avec le jeton de la console,
// démarrer l'image dans une toile, mesurer, s'arrêter.

import { parseField, type Said } from './autokeyboard'
import { LatencyWindow } from './latency'

export interface CodecSupport {
  codec: string
  yuv444: boolean
  hardware: boolean
}

export interface StreamSettings {
  /** kymux : WebTransport (QUIC) ; websocket : par la console, quand WebTransport ne marche pas. */
  protocol: 'kymux' | 'websocket'
  /** `av1` : jamais demandé (le moteur ne le lit pas) ; un invité demande celui de l'hôte s'il le lit, sinon H.264 (`share.ts`).
   * `pyrowave` : décodé par la page en WebGPU (pyrowave/live.ts), moteur corrigé (0025-kyctlweb) seulement. */
  codec: 'h264' | 'hevc' | 'av1' | 'pyrowave'
  /** Avec PyroWave : le format que prend l'ordinateur s'il ne le propose plus. */
  fallbackCodec?: 'h264' | 'hevc'
  yuv444: boolean
  bitrate: number
  reliable: boolean
  audio: boolean
  clipboard: boolean
  /** Demander le type du champ de texte de l'ordinateur (docs/clavier-automatique.md) ; un moteur ou une
   * Station d'avant n'en fait rien. */
  textField?: boolean
}

/** Un écran de l'ordinateur, tel que Kyber le décrit. */
export interface DisplayInfo {
  id: number
  name: string
  width: number
  height: number
}

function displayList(raw: any): DisplayInfo[] | null {
  const list = Array.isArray(raw) ? raw : Array.isArray(raw?.displays) ? raw.displays : null
  if (!list) return null
  return list
    .filter((d: any) => d && typeof d.id === 'number')
    .map((d: any) => ({ id: d.id, name: String(d.name ?? ''), width: Number(d.width) || 0, height: Number(d.height) || 0 }))
}

export type EngineEvent =
  | { type: 'connecting' }
  /** Plan de contrôle connecté : Kyber a accepté la session, l'image n'a pas encore commencé. */
  | { type: 'connected' }
  | { type: 'reconnecting'; attempt: number; max: number }
  | { type: 'auth-required' }
  /** Reconnecté sans avoir à relancer l'image. */
  | { type: 'reconnected' }
  /** Kyber a démarré l'image (`streaming_started`) : les données doivent arriver. */
  | { type: 'streaming' }
  | { type: 'first-image' }
  | { type: 'resized'; width: number; height: number }
  /** L'image s'est arrêtée pour une relance : la page pose une toile neuve. */
  | { type: 'video-stopped' }
  /** Liste des écrans de l'ordinateur (au départ, puis à chaque changement). */
  | { type: 'displays'; displays: DisplayInfo[] }
  /** Étape de la chaîne de l'ordinateur (capture, encodage) arrêtée ou en erreur. */
  | { type: 'pipeline'; kind: string; stage: string; event: string }
  /** Le champ qui a le clavier sur l'ordinateur (docs/clavier-automatique.md). */
  | { type: 'text-field'; said: Said }
  | { type: 'gamepad'; plugged: boolean; index: number; name: string }
  | { type: 'stopped'; reason: string }
  /** `detail` : le message du moteur, avec la raison qu'il a écrite en console quand l'événement ne la porte pas. */
  | { type: 'error'; message: string; detail?: string }

type Wasm = any

/** Dernières lignes écrites en console (avertissements, erreurs). Le moteur écrit la raison d'un échec
 * au démarrage (« Streaming start failed: … ») sans la mettre dans son événement
 * `streaming_start_failed` : la page la relit ici pour la dire (docs/link-ui.md, « Image qui ne démarre pas »). */
const consoleLines: { at: number; text: string }[] = []
let consoleHooked = false

function hookConsole() {
  if (consoleHooked) return
  consoleHooked = true
  for (const level of ['warn', 'error'] as const) {
    const original = console[level]
    console[level] = function (...args: unknown[]) {
      try {
        if (typeof args[0] === 'string' && !args[0].startsWith('KyberNow')) {
          consoleLines.push({ at: performance.now(), text: args[0] })
          if (consoleLines.length > 40) consoleLines.shift()
        }
      } catch {
        // Rien ne doit empêcher la ligne de s'écrire.
      }
      return original.apply(console, args)
    }
  }
}

/** La raison que le moteur a écrite pour un échec au démarrage, dans les 5 dernières secondes. */
export function startFailureNote(lines = consoleLines, now = performance.now()): string | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const l = lines[i]
    if (now - l.at > 5000) break
    const m = /Streaming start failed:\s*([\s\S]*?)(?:\.\s*Stop client\.?)?\s*$/i.exec(l.text)
    if (m) return m[1].trim() || null
  }
  return null
}

/** Le message d'un échec au démarrage, avec la raison du moteur quand il l'a écrite. */
export function startFailureDetail(message: string, note: string | null = startFailureNote()): string {
  return note && message === 'streaming_start_failed' ? `${message}: ${note}` : message
}

/** L'image n'a pas démarré dans ce navigateur (et non : Kyber ne répond pas, jeton refusé). */
export function isStartFailure(message: string): boolean {
  return message === 'streaming_start_failed' || message.startsWith('start_streaming')
}

let modulePromise: Promise<Wasm> | null = null
let fixed = false

/** Moteur corrigé par la surcouche KyberNow (correctifs 0013 à 0015) : il lit
 * le texte du champ marqué `data-kynput-text` et garde la position absolue
 * hors capture. Il n'exporte rien de neuf ; on le reconnaît aux fonctions
 * qu'il importe du navigateur : `InputEvent.inputType` et
 * `Element.hasAttribute`, lues par son écouteur `beforeinput` (absentes du
 * moteur d'origine). Moteur pas encore chargé, ou illisible : d'origine. */
export function detectFixed(mod: WebAssembly.Module | null): boolean {
  if (!mod) return false
  try {
    const names = WebAssembly.Module.imports(mod).map((i) => i.name)
    const has = (prefix: string) => names.some((n) => n.startsWith(prefix))
    return has('__wbg_inputType_') && has('__wbg_hasAttribute_')
  } catch {
    return false
  }
}

/** Le moteur chargé est-il le moteur corrigé ? `false` tant qu'il n'est pas chargé. */
export function isFixedEngine(): boolean {
  return fixed
}

let pyrowaveEngine = false
let loaded = false

/** Le moteur est-il chargé ? Avant, on ne sait pas encore ce qu'il connaît. */
export function engineLoaded(): boolean {
  return loaded
}

/** Le moteur chargé passe-t-il les paquets PyroWave à la page (correctif 0025-kyctlweb) ? On le
 * reconnaît au réglage `fallback_codec` de sa configuration. `false` tant qu'il n'est pas chargé. */
export function engineKnowsPyroWave(): boolean {
  return pyrowaveEngine
}

/** Le moteur sait-il envoyer le micro de l'appareil (docs/micro.md) ? Pas encore : le moteur web
 * n'a pas le flux montant. Tant que c'est faux, la page ne montre ni la puce « Micro » ni ses
 * réglages, et `sendMicrophone` ne part nulle part. */
export function engineSendsMicrophone(): boolean {
  return false
}

/** Ce que l'ordinateur dit du micro : `waiting` (proposé, pas encore de réponse), `open` (il le
 * prend), `refused` et sa raison. */
export type EngineMicState = { state: 'idle' | 'waiting' | 'open' } | { state: 'refused'; reason: 'not_allowed' | 'no_device' | 'unsupported' | 'old_station' }

/** Le module WebAssembly du moteur, compilé par la page : depuis Kyber 0.30, le fichier JS du moteur
 * ne le donne plus (`__wbindgen_wasm_module` n'existe plus), et `detectFixed` a besoin de ses
 * importations. `null` s'il ne se charge pas ici : le moteur le charge alors lui-même. */
async function compileEngine(url: string): Promise<WebAssembly.Module | null> {
  try {
    const res = await fetch(url)
    if (!res.ok) return null
    return await WebAssembly.compile(await res.arrayBuffer())
  } catch {
    return null
  }
}

/** Safari sur iPhone et iPad n'a pas la capture du pointeur (Pointer Lock). Le moteur appelle
 * pourtant `document.exitPointerLock()` à chaque clic, à chaque touche et à chaque changement du
 * curseur ; l'exception traverse son WebAssembly pendant qu'il tient le verrou de ses entrées, et
 * plus aucune ne part (ticket 15). Sans capture possible, il n'y a rien à rendre : une fonction
 * vide suffit, posée avant de charger le moteur. */
export function ensureExitPointerLock(doc: { exitPointerLock?: unknown }) {
  if (typeof doc.exitPointerLock !== 'function') doc.exitPointerLock = () => {}
}

/** Charge le moteur une fois (fichier JS + WebAssembly). */
function loadEngine(): Promise<Wasm> {
  // KYBERNOW_VITRINE : le moteur ne vient jamais (vitrine.ts) ; absent des livraisons.
  if (import.meta.env.DEV && 'vitrineCodecs' in globalThis) return new Promise(() => {})
  if (!modulePromise) {
    hookConsole()
    ensureExitPointerLock(document)
    const base = new URL('/link/', location.origin)
    const url = new URL('kyclient_wasm.js', base).href
    const compiled = compileEngine(new URL('kyclient_wasm_bg.wasm', base).href)
    modulePromise = import(/* @vite-ignore */ url).then(async (m) => {
      const mod = await compiled
      await (mod ? m.default({ module_or_path: mod }) : m.default())
      fixed = detectFixed(mod)
      try {
        pyrowaveEngine = !!Object.getOwnPropertyDescriptor(m.StreamingConfigBuilder?.prototype ?? {}, 'fallback_codec')?.set
      } catch {
        pyrowaveEngine = false
      }
      loaded = true
      return m
    })
    modulePromise.catch(() => (modulePromise = null))
  }
  return modulePromise
}

/** Formats que ce navigateur décode (et s'il le fait par la carte graphique). */
export async function supportedCodecs(): Promise<CodecSupport[]> {
  // KYBERNOW_VITRINE : pas de moteur dans la vitrine (vitrine.ts) ; absent des livraisons.
  if (import.meta.env.DEV && 'vitrineCodecs' in globalThis) return (globalThis as any).vitrineCodecs()
  const m = await loadEngine()
  const list = await m.supportedVideoCodecs()
  return (list as any[]).map((c) => ({
    codec: String(c.codec).toLowerCase(),
    yuv444: !!c.yuv444,
    hardware: String(c.hardware_acceleration ?? '').toLowerCase().includes('hardware'),
  }))
}

/** Moteurs en cours d'arrêt, toutes sessions confondues, et ce qui doit
 * suivre leur arrêt (rendre l'écran à la console). */
let retiring: Promise<unknown> = Promise.resolve()

/** Arrête un moteur, puis lance `after`. Le prochain moteur, ou la prochaine
 * préparation d'écran, attend `allStopped()` : jamais deux moteurs à la fois
 * (chacun écoute souris et clavier sur la page), jamais une fin de session
 * qui arrive après la préparation de la suivante. */
export function retire(e: Engine | null, after?: () => Promise<unknown>): Promise<unknown> {
  const stop = e ? e.stop() : Promise.resolve()
  retiring = Promise.all([retiring, stop])
    .then(() => after?.())
    .catch(() => {})
  return retiring
}

export function allStopped(): Promise<unknown> {
  return retiring
}

export class Engine {
  private m: Wasm = null
  private client: any = null
  private config: any = null
  private settings: StreamSettings | null = null
  /** Écran à recevoir (invité du partage) : sinon le premier de la liste de Kyber. */
  private displayId: number | undefined
  /** Rang de cet écran dans la liste de Kyber (configuration en cours). */
  private displayIndex = 0
  private stopping = false
  /** Fin de l'arrêt : l'événement `stopped` du moteur. */
  private stoppedNow: (() => void) | null = null
  private stopped = new Promise<void>((r) => (this.stoppedNow = r))
  private gotImage = false
  /** Relance de l'image demandée (`stop_streaming`), en attente de `streaming_stopped`. */
  private restartWatch: ReturnType<typeof setTimeout> | null = null
  readonly latency = new LatencyWindow()

  constructor(
    private canvasId: string,
    private onEvent: (e: EngineEvent) => void,
  ) {}

  /** La configuration de l'image pour l'écran de rang `index` dans la liste de Kyber. */
  private buildConfig(index: number) {
    const s = this.settings!
    this.displayIndex = index
    const b = new this.m.StreamingConfigBuilder()
    b.protocol = s.protocol
    if (s.protocol === 'kymux') {
      b.kymux_video = s.reliable ? 'reliable' : 'unreliable_fec'
      b.kymux_audio = 'reliable'
    }
    b.bitrate = s.bitrate
    b.codec = s.codec
    if (s.codec === 'pyrowave') b.fallback_codec = s.fallbackCodec ?? 'h264'
    b.yuv444 = s.yuv444
    b.audio = s.audio
    // Les entrées s'ouvrent toujours : la page filtre selon le rôle d'un
    // invité (`guard.ts`, `inputs.ts`) et Kyber refuse ce que son rôle ne
    // permet pas ; donner un droit n'a ainsi pas à relancer l'image.
    b.inputs = true
    b.clipboard = s.clipboard
    b.text_field = !!s.textField
    b.intra_refresh = true
    b.display_index = index
    b.video_buffer = 0
    return b.build()
  }

  /** `displayId` : l'écran du partage, pour un invité (son rang dans la liste de Kyber). */
  async connect(host: string, port: string, token: string, s: StreamSettings, displayId?: number) {
    const m = await loadEngine()
    this.m = m
    this.settings = s
    this.displayId = displayId
    this.config = this.buildConfig(0)

    const credentials = m.AuthCredentials.jwt(token)
    this.onEvent({ type: 'connecting' })
    let client: any
    try {
      client = await m.Client.new(
        host,
        port,
        credentials,
        (name: string, event: any) => this.handle(name, event),
        true,
        'live',
        (frame: any) => {
          this.latency.push(frame)
        },
        true,
      )
    } catch (e) {
      this.stoppedNow?.()
      throw e
    }
    // Arrêté pendant sa création : il ne doit pas démarrer.
    if (this.stopping) {
      client.stop().catch(() => {})
      this.stoppedNow?.()
      return
    }
    this.client = client
    client.connect()
  }

  private async handle(name: string, event: any) {
    if (name === 'stopped') this.stoppedNow?.()
    // Un moteur qu'on arrête ne parle plus (bascule de transport, fin).
    if (this.stopping) return
    switch (name) {
      case 'controlplane_connected': {
        this.onEvent({ type: 'connected' })
        const displays = displayList(event?.displays)
        if (displays) {
          this.onEvent({ type: 'displays', displays })
          this.pickDisplay(displays)
        }
        try {
          await this.client.start_streaming(this.canvasId, this.config.clone())
          // `streaming_started` le dit aussi ; la page n'en tient compte qu'une fois.
          if (!this.stopping) this.onEvent({ type: 'streaming' })
        } catch (e) {
          if (!this.stopping) this.onEvent({ type: 'error', message: `start_streaming: ${e}` })
        }
        break
      }
      case 'streaming_started':
        this.onEvent({ type: 'streaming' })
        break
      case 'streaming_start_failed':
        this.onEvent({ type: 'error', message: 'streaming_start_failed', detail: startFailureDetail('streaming_start_failed') })
        break
      case 'controlplane_connect_failed':
        this.onEvent({ type: 'error', message: String(event) })
        break
      case 'reconnecting':
        this.onEvent({ type: 'reconnecting', attempt: event.attempt, max: event.maxAttempts })
        break
      case 'authentication_required':
        // Jeton refusé : le moteur attend un nouveau jeton puis `connect()`.
        this.onEvent({ type: 'auth-required' })
        break
      case 'reconnected':
        if (event?.shouldRestartStreaming) this.onEvent({ type: 'stopped', reason: 'restart' })
        else this.onEvent({ type: 'reconnected' })
        break
      case 'canvas_resized':
        this.onEvent({ type: 'resized', width: event.width, height: event.height })
        if (!this.gotImage) {
          this.gotImage = true
          this.onEvent({ type: 'first-image' })
        }
        break
      case 'image_decoded':
        if (!this.gotImage) {
          this.gotImage = true
          this.onEvent({ type: 'first-image' })
        }
        break
      case 'streaming_stopped':
        // Kyber ne l'émet qu'à la demande du client (`stop_streaming`) : c'est
        // une relance de l'image, jamais une fin décidée par l'ordinateur.
        if (this.restartWatch) clearTimeout(this.restartWatch)
        this.restartWatch = null
        this.gotImage = false
        this.onEvent({ type: 'video-stopped' })
        try {
          await this.client.start_streaming(this.canvasId, this.config.clone())
        } catch (e) {
          if (!this.stopping) this.onEvent({ type: 'error', message: `start_streaming: ${e}` })
        }
        break
      case 'display_list_updated': {
        const displays = displayList(event?.displays)
        if (displays) this.onEvent({ type: 'displays', displays })
        break
      }
      case 'streamer_pipeline_event':
        this.onEvent({
          type: 'pipeline',
          kind: String(event?.type ?? event?.type_ ?? '').toLowerCase(),
          stage: String(event?.stage ?? '').toLowerCase(),
          event: String(event?.event ?? '').toLowerCase(),
        })
        break
      case 'text_field':
        this.onEvent({
          type: 'text-field',
          said: { field: parseField(event?.kind), locked: event?.locked === true, clicks: event?.clicks === true, clicked: event?.clicked === true },
        })
        break
      case 'gamepad_plugged':
      case 'gamepad_unplugged':
        this.onEvent({ type: 'gamepad', plugged: name === 'gamepad_plugged', index: Number(event?.index ?? 0), name: String(event?.name ?? '') })
        break
      case 'stopped': {
        const reason = typeof event?.reason === 'function' ? event.reason() : String(event ?? '')
        this.client = null
        if (!this.stopping) this.onEvent({ type: 'stopped', reason })
        break
      }
    }
  }

  /** L'écran à recevoir est-il ailleurs que le premier de la liste ? (Kyber ne montre
   * à un invité que celui de son jeton : le premier, sauf liste plus longue.) */
  private pickDisplay(list: DisplayInfo[]) {
    if (this.displayId === undefined) return
    const index = list.findIndex((d) => d.id === this.displayId)
    if (index > 0) this.config = this.buildConfig(index)
    else if (index < 0) console.warn('KyberNow : écran du partage absent de la liste de Kyber', this.displayId)
  }

  /** Médiane de bout en bout des dernières secondes (signal de vie), en ms. */
  sample(): number | null {
    return this.latency.median()
  }

  /** Change le débit demandé à l'ordinateur en cours de session (bit/s), sans relancer l'image :
   * `set_bitrate` du moteur (route `/set_bitrate` de Kyber). Faux si ce moteur ne l'a pas. */
  setBitrate(bps: number): boolean {
    const c = this.client
    if (typeof c?.set_bitrate !== 'function') return false
    try {
      Promise.resolve(c.set_bitrate(Math.round(bps))).catch((e: unknown) => console.warn('KyberNow : débit non changé', e))
      return true
    } catch (e) {
      console.warn('KyberNow : débit non changé', e)
      return false
    }
  }

  /** Relance l'image sans se déconnecter (écran changé, erreur de capture) :
   * `stop_streaming`, puis à `streaming_stopped` une toile neuve et
   * `start_streaming`. Kyber relance aussi les entrées (1 à 2 s). Sans
   * réponse en 5 s, la page recommence la session entière. */
  restartVideo() {
    const c = this.client
    if (!c || this.restartWatch) return
    this.restartWatch = setTimeout(() => {
      this.restartWatch = null
      if (!this.stopping) this.onEvent({ type: 'stopped', reason: 'restart' })
    }, 5000)
    c.stop_streaming().catch(() => {
      if (this.restartWatch) clearTimeout(this.restartWatch)
      this.restartWatch = null
      if (!this.stopping) this.onEvent({ type: 'stopped', reason: 'restart' })
    })
  }

  /** D'autres réglages de l'image (format, 4:4:4 d'un invité qui change de qualité) : ils valent à la
   * prochaine relance (`restartVideo`), sur le même écran. */
  updateSettings(s: StreamSettings) {
    if (!this.m) return
    this.settings = s
    this.config = this.buildConfig(this.displayIndex)
  }

  /** Nouveau jeton (la console en signe pour 12 h) : servira aux reconnexions.
   * `resume` : le moteur attendait ce jeton pour retenter la connexion. */
  updateCredentials(token: string, resume = false) {
    if (!this.client || !this.m) return
    try {
      this.client.update_credentials(this.m.AuthCredentials.jwt(token))
      if (resume) this.client.connect()
    } catch (e) {
      console.warn('KyberNow : jeton non transmis au moteur', e)
    }
  }

  ctrlAltDel() {
    this.client?.send_ctrl_alt_del()
  }

  /** Un paquet Opus du micro (vide : micro coupé) ; `false` tant que l'ordinateur ne le prend pas.
   * À brancher sur le flux montant du moteur (`engineSendsMicrophone`). */
  sendMicrophone(_packet: Uint8Array, _ptsUs: number): boolean {
    return false
  }

  /** Ce que l'ordinateur dit du micro, lu par la page (à brancher avec `sendMicrophone`). */
  microphoneState(): EngineMicState {
    return { state: 'idle' }
  }

  setMute(mute: boolean) {
    this.client?.audio_set_mute(mute)
  }

  /** Remet le son en marche si le navigateur le permet (appelé dans un geste,
   * il y parvient), et dit où il en est : `absent` tant que le moteur n'a pas
   * reçu de son (il crée son lecteur au premier paquet), `suspended` si le
   * navigateur attend un geste (Safari, iPhone, page ouverte sans clic). */
  async audioState(): Promise<'absent' | 'running' | 'suspended'> {
    const c = this.client
    if (!c) return 'absent'
    try {
      const state = await c.audio_try_resume()
      return state === 1 ? 'running' : state === 2 ? 'suspended' : 'absent'
    } catch {
      return 'absent'
    }
  }

  /** Reprend le son : à appeler dans le geste même (clic, toucher). */
  async audioResume() {
    try {
      await this.client?.audio_resume()
    } catch (e) {
      console.warn('KyberNow : son non repris', e)
    }
  }

  /** Arrête le moteur et attend son événement `stopped` (ses écouteurs de
   * souris et de clavier sont alors retirés) : un nouveau moteur créé avant
   * doublerait les entrées. Un moteur bloqué (connexion qui n'aboutit pas)
   * peut ne jamais répondre : `timeout` borne l'attente. */
  stop(timeout = 3000): Promise<void> {
    if (!this.stopping) {
      this.stopping = true
      if (this.restartWatch) clearTimeout(this.restartWatch)
      this.restartWatch = null
      const c = this.client
      this.client = null
      if (c) {
        // `disconnect_and_stop` consomme le client : en cas d'échec, il n'y a
        // plus rien à arrêter.
        try {
          c.disconnect_and_stop(true).catch(() => this.stoppedNow?.())
        } catch {
          this.stoppedNow?.()
        }
      } else if (!this.m) {
        // Jamais créé : rien à attendre.
        this.stoppedNow?.()
      }
    }
    return Promise.race([this.stopped, new Promise<void>((r) => setTimeout(r, timeout))])
  }
}
