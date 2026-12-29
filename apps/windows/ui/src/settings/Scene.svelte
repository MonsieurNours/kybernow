<!-- Le grand schéma d'une rubrique : l'ordinateur à gauche de la coupe, vous à droite. Décoratif : tout est aussi écrit dans les lignes. -->
<script lang="ts">
  import { lang } from '$cristal/texts'
  import { page } from './page.svelte'
  import { SCENES } from './scenes'

  /** `v` : les valeurs, par rang, comme dans les maquettes ; `x` : les mots et ce qui dépend de l'ordinateur. */
  let { kind, name, here = '', v = {}, x = {} }: { kind: string; name: string; here?: string; v?: Record<string, number>; x?: Record<string, unknown> } = $props()
  const T = page.text
  const list = (key: string, n: number) => Array.from({ length: n }, (_, i) => T(`${key}.${i}`))
  const words = $derived.by(() => {
    void lang()
    const nb = (n: number) => String(n).replace('.', lang() === 'en' ? '.' : ',')
    const s = Object.fromEntries(['muet', 'son', 'micro', 'micOff', 'camera', 'camEt', 'mediane', 'eteints', 'cree', 'rien', 'veille', 'reveil', 'jours'].map((k) => [k, k === 'jours' ? '' : T(`scene.${k}`)]))
    return {
      s: { ...s, etapes: list('scene.etapes', 6), vous: { souris: T('scene.vous.souris'), stylet: T('scene.vous.stylet'), immersif: T('scene.vous.immersif'), manette: T('scene.vous.manette') } },
      t: { v: { voies: list('value.voies', 5), camera: list('value.camera', 2) } },
      nb,
    }
  })
  const drawing = $derived(SCENES[kind](v, { ...words, ...x, s: { ...words.s, ...((x.s as object) ?? {}) }, t: { ...words.t, ...((x.t as object) ?? {}) } }))
</script>

<div class="rg-scene" data-sc={kind}>
  <i class="rg-pl"></i><i class="rg-cr"></i>
  <svg viewBox="0 0 922 176" aria-hidden="true"><path class="c-tr" d="M553 0L377 176" />{@html drawing}</svg>
  <span class="rg-g">{name}</span><span class="rg-d">{here}</span>
</div>
