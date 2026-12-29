// Montre un écran précis avec les données des maquettes 0.90, pour le banc (tests/maquettes). Chargé seulement par Vite
// en développement (main.ts) : absent de l'installateur livré.
import { setAppearance } from '$cristal'
import { load, type Lang } from '$cristal/texts'
import { CHECKS as SHOWN } from './simulation'
import { app, type Screen } from './state.svelte'

type Donnees = { version: string; installee: string }

function pret(l: Lang) {
  for (const [id, value] of SHOWN) app.checks[id] = { status: 'ok', value, note: '' }
  const fr = l === 'fr'
  Object.assign(app.checks, {
    windows: { status: 'ok', value: 'Windows 11 Pro', note: '' },
    arch: { status: 'ok', value: fr ? 'Intel ou AMD (x64)' : 'Intel or AMD (x64)', note: '' },
    gpu: { status: 'ok', value: fr ? 'Elle décode l’image' : 'It decodes the picture', note: '' },
    display: { status: 'ok', value: '2560 × 1440 · 120 Hz', note: '' },
    network: { status: 'ok', value: fr ? 'Relié' : 'Connected', note: '' },
    webview: { status: 'ok', value: fr ? 'Déjà présent' : 'Already there', note: '' },
  })
  Object.assign(app, { checked: true, dir: 'C:\\Users\\Camille\\AppData\\Local\\Programs\\KyberNow', free: 80e9, needed: 150e6, version: '0.90' })
  // La maquette est photographiée à une ordonnée impaire, à la densité 1,5 : un demi-pixel d'écran manque.
  document.head.append(Object.assign(document.createElement('style'), { textContent: '.window{transform:translateY(-.3333px)}' }))
}
const page = (screen: Screen, plus: Partial<typeof app> = {}) => () => void Object.assign(app, { screen, existing: '0.13.5', ...plus })
const compte = (percent: number, task: string, phase: 'choose' | 'done' = 'choose') => () => {
  Object.assign(app, { screen: 'account', started: true, percent, task, finished: percent >= 100 })
  Object.assign(app.account, { phase, person: 'Camille' })
}
const ECRANS: Record<string, ((d: Donnees) => void) | undefined> = {
  'win.bienvenue.controle': () => void (app.checked = false),
  'win.bienvenue': () => {},
  'win.bienvenue.detail': () => void (app.detail = true),
  'win.bienvenue.options': () => void (app.options = true),
  'win.options.coupe': () => void Object.assign(app, { options: true, login: false, desktop: true }),
  'win.compte': compte(20, 'files'),
  'win.compte.copie2': compte(70, 'shortcuts'),
  'win.compte.copie3': compte(92, 'register'),
  'win.compte.fini': compte(100, ''),
  'win.compte.ok': compte(48, 'files', 'done'),
  'win.maj': (d) => page('update', { existing: d.installee })(),
  'win.maj.cours': page('progress', { started: true, percent: 38.8 }),
  'win.maj.fini': page('finished', { finished: true, percent: 100 }),
  'win.deja': page('installed'),
  'win.repare': page('finished', { finished: true, percent: 100, repair: true }),
  'win.retirer': page('uninstall'),
  'win.retirer.efface': page('uninstall', { keep: false }),
  'win.retire': page('removed'),
  'win.retire.efface': page('removed', { keep: false }),
  'win.ouverte': page('open'),
  'win.tetue': page('stuck'),
  'win.place': page('space', { free: 64e6 }),
}

/** À appeler avant le montage. Rend la fonction qui annonce que l'écran est prêt. */
export async function prepare(q: URLSearchParams): Promise<() => Promise<void>> {
  const poser = ECRANS[(q.get('vitrine') ?? '').replace(/^linkinstall\./, '')]
  const l: Lang = q.get('langue') === 'en' ? 'en' : 'fr'
  document.documentElement.lang = l
  setAppearance(q.get('theme') === 'clair' ? 'light' : 'dark')
  await load(['system'], l)
  pret(l)
  if (poser) poser((await (await fetch('/_vitrine/donnees.json')).json())[l])
  return async () => {
    await document.fonts.ready
    // Le bloc se dessine en WebGL : deux images après sa première.
    for (let i = 0; i < 3; i++) await new Promise((r) => requestAnimationFrame(r))
    document.documentElement.dataset.vitrine = poser ? 'prete' : 'inconnue'
  }
}
