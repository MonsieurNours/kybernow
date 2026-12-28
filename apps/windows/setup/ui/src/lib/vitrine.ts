// KYBERNOW_VITRINE : montre un écran précis avec les données des maquettes 0.90, pour le banc
// de comparaison (tests/maquettes). Chargé seulement par Vite en développement (main.ts) : absent des livraisons.

import { app, CHECK_ORDER, type Screen } from './state.svelte'
import { setLang, t } from './i18n/index.svelte'

type Donnees = { version: string; installee: string }

/** Un écran du catalogue, posé sur le vrai état de l'installateur. */
const ECRANS: Record<string, ((d: Donnees) => void) | undefined> = {
  'win.bienvenue.controle': () => controles(2),
  'win.bienvenue': () => controles(CHECK_ORDER.length),
  'win.compte': () => ecran('account'),
  'win.maj': (d) => {
    controles(CHECK_ORDER.length)
    app.existing = d.installee
  },
  'win.maj.cours': (d) => {
    ecran('install')
    app.existing = d.installee
    app.installing = true
    app.percent = 32
    app.tasks.files = 'running'
  },
  'win.maj.fini': (d) => {
    ecran('done')
    app.existing = d.installee
    app.finished = true
    app.percent = 100
  },
}

function ecran(nom: Screen) {
  controles(CHECK_ORDER.length)
  app.screen = nom
}

/** Les n premiers contrôles sont passés. */
function controles(n: number) {
  app.checks = CHECK_ORDER.map((id, i) => ({
    id,
    status: i < n ? 'ok' : i === n ? 'running' : 'pending',
    title: t(`checks.${id}`),
    detail: '',
  }))
  app.checksDone = n >= CHECK_ORDER.length
  app.dir = 'C:\\Users\\Camille\\AppData\\Local\\Programs\\KyberNow'
}

/** À appeler avant le montage. Rend la fonction qui annonce que l'écran est prêt. */
export async function prepare(q: URLSearchParams): Promise<() => Promise<void>> {
  const id = (q.get('vitrine') ?? '').replace(/^linkinstall\./, '')
  const poser = ECRANS[id]
  setLang(q.get('langue') === 'en' ? 'en' : 'fr')
  document.documentElement.dataset.theme = q.get('theme') === 'clair' ? 'light' : 'dark'
  app.checksStarted = true // l'analyse simulée changerait l'écran sous nos yeux
  if (poser) {
    const donnees = await (await fetch('/_vitrine/donnees.json')).json()
    poser(donnees[q.get('langue') === 'en' ? 'en' : 'fr'])
  }
  return async () => {
    await document.fonts.ready
    document.documentElement.dataset.vitrine = poser ? 'prete' : 'inconnue'
  }
}
