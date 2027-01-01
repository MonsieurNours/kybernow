// Les sons de l'accueil (docs/sons.md) : la page les lit au lancement et les joue seule, sans passer par l'app. Pendant
// une session, c'est l'app qui joue (src/ui/sounds.rs) ; la page se tait. Rien n'attend un son, et un son manqué ne se
// rejoue pas.
import back from '../../../../../brand/v3/produits/sons/back.flac?url'
import key from '../../../../../brand/v3/produits/sons/key.flac?url'
import knock from '../../../../../brand/v3/produits/sons/knock.flac?url'
import lamp from '../../../../../brand/v3/produits/sons/lamp.flac?url'
import pass from '../../../../../brand/v3/produits/sons/pass.flac?url'
import snag from '../../../../../brand/v3/produits/sons/snag.flac?url'

const FILES = { pass, back, knock, key, lamp, snag }
export type Sound = keyof typeof FILES
/** Un son coupe le précédent par ce fondu, en secondes. */
const FADE = 0.008
/** Deux demandes rapprochées : un seul Toc toc. */
const APART = 3000
/** La sortie de Windows se rend après ce silence. */
const REST = 5000
/** Au-delà, le son ne tomberait plus avec son image. */
const LATE = 120

export class Sounds {
  private allowed = false
  private context: AudioContext | null = null
  private read = new Map<Sound, AudioBuffer>()
  private last: { source: AudioBufferSourceNode; gain: GainNode } | null = null
  private knocked = -Infinity
  private rest = 0

  /** « Sons de l'interface » : tant qu'il est coupé, rien n'est lu ni ouvert. */
  set on(yes: boolean) {
    if (yes === this.allowed) return
    this.allowed = yes
    if (yes) void this.load()
    else this.cut()
  }
  get on() {
    return this.allowed
  }

  private async load() {
    try {
      this.context ??= new AudioContext({ latencyHint: 'interactive' })
      const c = this.context
      this.sleep()
      await Promise.all(
        (Object.keys(FILES) as Sound[]).filter((s) => !this.read.has(s)).map(async (s) => this.read.set(s, await c.decodeAudioData(await (await fetch(FILES[s])).arrayBuffer()))),
      )
    } catch (e) {
      console.warn('sons :', e)
    }
  }
  private sleep() {
    clearTimeout(this.rest)
    this.rest = window.setTimeout(() => void this.context?.suspend().catch(() => {}), REST)
  }
  /** Ce qui se joue s'arrête, en 8 ms : le micro s'allume. */
  cut() {
    const l = this.last
    this.last = null
    if (!l || !this.context) return
    const t = this.context.currentTime
    l.gain.gain.setValueAtTime(l.gain.gain.value, t)
    l.gain.gain.linearRampToValueAtTime(0, t + FADE)
    l.source.stop(t + FADE)
  }

  /** Une connexion ou un retour se prépare : la sortie s'ouvre d'avance. */
  ready() {
    if (!this.allowed || !this.context) return
    void this.context.resume().catch(() => {})
    this.sleep()
  }

  /** Dit par l'accueil : aucune session ouverte, sauf celle qu'on ouvre ou qu'on quitte (`session`). */
  free: (session?: string) => boolean = () => true

  async play(sound: Sound, session?: string) {
    if (!this.free(session)) return
    const c = this.context
    const buffer = this.read.get(sound)
    if (!this.allowed || !c || !buffer || document.visibilityState !== 'visible') return
    const asked = performance.now()
    if (sound === 'knock') {
      if (asked - this.knocked < APART) return
      this.knocked = asked
    }
    if (c.state !== 'running') await Promise.race([c.resume().catch(() => {}), new Promise((r) => setTimeout(r, LATE))])
    if (!this.allowed || c.state !== 'running' || performance.now() - asked > LATE) return
    this.cut()
    const source = c.createBufferSource()
    const gain = c.createGain()
    source.buffer = buffer
    source.connect(gain).connect(c.destination)
    source.start()
    const mine = (this.last = { source, gain })
    source.onended = () => {
      gain.disconnect()
      if (this.last === mine) this.last = null
    }
    this.sleep()
  }
}

export const sounds = new Sounds()
