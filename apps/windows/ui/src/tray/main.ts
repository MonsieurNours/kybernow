// Le panneau de l'icône près de l'horloge : la page est celle de la Station (`server/tray/panel`), la même matière et
// les mêmes gestes. Ici, seulement le pont avec l'app (`src/ui/tray_panel.rs`). Chargée au premier clic sur l'icône,
// rendue deux minutes après sa fermeture.
import '../../../../../brand/v3/produits/web/kybernow.css'
import '../../../../../brand/v3/produits/web/polices.css'
import '$panel/panel.css'
import { invoke, listen } from '../lib/api'

type Panel = { boot(b: object): void; state(s: object): void; open(o: object): void; show(p: string): void; close(): void }
const page = () => (window as unknown as { kn: Panel }).kn
;(window as unknown as { knSend: (text: string) => void }).knSend = (text) => void invoke('tray_page', { message: JSON.parse(text) }).catch(console.error)

const seen = (): string | null => {
  const a = localStorage.getItem('kybernow.appearance')
  return a === 'light' || a === 'dark' ? a : null
}
await listen<{ boot?: object; state?: object; open?: object; show?: string; close?: boolean }>('tray', (m) => {
  if (m.boot) page().boot({ ...m.boot, os: 'windows', theme: seen() })
  if (m.state) page().state(m.state)
  if (m.open) page().open(m.open)
  if (m.show) page().show(m.show)
  if (m.close) page().close()
})
// En dernier : la page s'annonce dès qu'elle est lue.
await import('$panel/panel.js')
