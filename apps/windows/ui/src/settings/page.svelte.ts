// Ce que toutes les pages de réglages partagent : les noms à mettre dans les phrases, et le réglage que la recherche vise.
import { tx } from '$cristal/texts'
import { t } from '../lib/i18n/index.svelte'

class Page {
  /** `{n}` l'ordinateur, `{moi}` et `{lemoi}` ce PC. */
  names = $state.raw<Record<string, string | number>>({})
  /** L'appareil des maquettes, pour les comparer (vitrine) : un Mac, ses touches et ses mots. */
  mock = $state.raw<{ moi: string; lemoi: string; note?: string } | null>(null)
  aim = $state('')
  get here() {
    return this.mock ?? { moi: t('settings.this_pc'), lemoi: t('settings.this_pc_inline') }
  }
  /** Les textes communs nomment les touches du Mac : ici, celles d'un PC. */
  text = (key: string, more: Record<string, string | number> = {}) => {
    // « Sessions inactives » a ses mots dans ceux d'Admin, le même réglage.
    const idle = /^setting\.inactif\.(label|help)$/.exec(key)
    if (idle) return tx('admin', `features.inactif.${idle[1] === 'label' ? 'titre' : 'aide'}`)
    const s = tx('settings', key, { ...this.names, ...more })
    return this.mock ? s : s.replaceAll('⌃⌥⌘', t('shortcuts.mod_pc'))
  }
}
export const page = new Page()
