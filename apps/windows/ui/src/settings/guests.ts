// D'où vient un invité ou un ami : « iPhone ou iPad · hors de chez vous · depuis 12 min ».
import { sinceText } from '../lib/api'
import { t } from '../lib/i18n/index.svelte'

const APPS = ['mac', 'windows', 'linux', 'ios', 'tvos', 'android', 'webos', 'web']
export const from = (g: { app?: string; away?: boolean; via?: string; since?: number }, since = false) =>
  [APPS.includes(g.app ?? '') ? t(`share.app_${g.app}`) : '', g.away || g.via === 'relay' ? t('share.away') : '', since && g.since && Date.now() / 1000 - g.since >= 60 ? t('share.since', { duration: sinceText(g.since) }) : ''].filter(Boolean).join(' · ')
