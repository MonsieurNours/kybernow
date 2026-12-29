// Ce qui se passe en ce moment, et comment y mettre fin.
import { adminLend, api } from '../lib/api'
import { capital } from '../lib/format'
import { t } from '../lib/i18n/index.svelte'
import { app, errorText, notify, refreshStatus, setLend, setShare } from '../lib/store.svelte'

export const session = $state({ ending: false, /** L'heure, en secondes, avancée par le cadre. */ now: Date.now() / 1000, /** Relevés de l'état ratés de suite : à deux, la Station est dite muette. */ missed: 0 })

async function run(call: () => Promise<unknown>) {
  session.ending = true
  try {
    await call()
  } catch (e) {
    notify('error', errorText(e))
  } finally {
    session.ending = false
    refreshStatus()
  }
}

/** L'appareil revient à son accueil ; une app qui ne sait pas finir seule est coupée par un redémarrage de la Station. */
export const endSession = () =>
  run(async () => {
    const who = app.status?.activity?.live?.name ?? t('overview.connectedDevice')
    const r = await api.endSession()
    notify('ok', r.method === 'app' ? t('overview.willDisconnect', { who: capital(who) }) : r.method === 'restart' ? t('overview.cut') : t('overview.noSession'))
  })

export const takeBack = (now: boolean) => run(async () => setLend(await adminLend.takeBack(now)))

export const stopShare = () =>
  run(async () => {
    await api.shareStop()
    setShare(null)
    notify('ok', t('share.stopped'))
  })
